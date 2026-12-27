$ErrorActionPreference = 'Stop'
$project = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$target = Join-Path $project 'target\item06-installer-store-tests'
New-Item -ItemType Directory -Force -Path $target | Out-Null
$compiler = Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'

$testExe = Join-Path $target 'NativeHostRegistrationTests.exe'
$fixture = Join-Path $target 'fixture'
& $compiler /nologo /codepage:65001 /target:exe /reference:System.Web.Extensions.dll "/out:$testExe" (Join-Path $project 'packaging\NativeHostRegistration.cs') (Join-Path $project 'packaging\tests\NativeHostRegistrationTests.cs')
if ($LASTEXITCODE -ne 0) { throw "Native host registration test compilation failed: $LASTEXITCODE" }
& $testExe $fixture
if ($LASTEXITCODE -ne 0) { throw "Native host registration tests failed: $LASTEXITCODE" }

$helperExe = Join-Path $target 'FluxoDM-Browser.exe'
& $compiler /nologo /codepage:65001 /target:winexe /reference:System.Web.Extensions.dll /reference:System.Windows.Forms.dll /reference:System.Drawing.dll "/out:$helperExe" (Join-Path $project 'packaging\BrowserSetup.cs') (Join-Path $project 'packaging\NativeHostRegistration.cs')
if ($LASTEXITCODE -ne 0) { throw "Browser setup helper compilation failed: $LASTEXITCODE" }

$installer = Get-Content -LiteralPath (Join-Path $project 'packaging\FlowDM-v019.iss') -Raw
$expected = @(
  '#define AppVersion "0.1.9"',
  '#define ChromeStoreExtensionId "cjiphijefhdnifffnohppmlphmahecff"',
  '#define EdgeStoreExtensionId "ekcndpjplneiebpfchciobpfkhiegfpn"',
  'ShowLanguageDialog=yes',
  'Name: "startup"; Description: "{cm:StartupPreference}"; GroupDescription: "{cm:StartupGroup}"; Flags: checkedonce',
  'Name: "desktopicon"; Description: "Criar um atalho na área de trabalho"; GroupDescription: "Atalhos:"',
  'StartupCommand :=',
  'Software\Microsoft\Windows\CurrentVersion\Run',
  'RegWriteStringValue(HKCU,',
  'RegDeleteValue(HKCU,',
  'Parameters: "{code:BrowserArgs}"; Flags: runhidden waituntilterminated',
  'Parameters: "--uninstall"',
  'function CloseFlowDMForFileChange(var ErrorMessage: String): Boolean;',
  'function FindWindowExW(Parent, ChildAfter: HWND; ClassName: String; WindowName: HWND): HWND;',
  'function GetWindow(Window: HWND; Command: LongWord): HWND;',
  'function FindFlowDMMainWindow(): HWND;',
  'Candidate := FindWindowExW(0, Candidate, ''FluxoDM.Native'', 0);',
  'if GetWindow(Candidate, 4) = 0 then begin',
  'Window := FindFlowDMMainWindow();',
  'ID_FLOWDM_TRAY_EXIT = 199',
  'SendMessageTimeoutW(Window, WM_COMMAND, ID_FLOWDM_TRAY_EXIT',
  'WaitForSingleObject(ProcessHandle, 120000)',
  'function InitializeUninstall(): Boolean;',
  'if not CloseFlowDMForFileChange(ErrorMessage) then begin',
  'Name: "BraveChrome"',
  'Name: "Edge"'
)
foreach ($value in $expected) {
  if (-not $installer.Contains($value)) { throw "0.1.9 installer is missing store integration entry: $value" }
}
if ($installer.Contains('[Registry]') -or $installer.Contains('Flags: uninsdeletekey')) {
  throw 'Installer must not delete shared extension registry keys unconditionally'
}
if ([regex]::Matches($installer, [regex]::Escape('CloseFlowDMForFileChange(ErrorMessage)')).Count -lt 2) {
  throw 'FlowDM shutdown must run before install and uninstall operations'
}
if ($installer.Contains('TerminateProcess') -or $installer.Contains('taskkill')) {
  throw 'FlowDM shutdown must use the application exit command and never force-kill it'
}
$installerV020 = Get-Content -LiteralPath (Join-Path $project 'packaging\FlowDM-v020.iss') -Raw
foreach ($value in @(
  '#define AppVersion "0.2.0"',
  'Name: "startup"; Description: "{cm:StartupPreference}"; GroupDescription: "{cm:StartupGroup}"; Flags: checkedonce',
  'procedure CurPageChanged(CurPageID: Integer);',
  'for I := 0 to WizardForm.TasksList.Items.Count - 1 do begin',
  'WizardForm.TasksList.Checked[I] := True;',
  'function CloseFlowDMForFileChange(var ErrorMessage: String): Boolean;',
  'function FindFlowDMMainWindow(): HWND;',
  'SendMessageTimeoutW(Window, WM_COMMAND, ID_FLOWDM_TRAY_EXIT',
  'function InitializeUninstall(): Boolean;',
  'Name: "BraveChrome"; Description: "Brave e Chrome (integração compartilhada)"; GroupDescription: "Preparar integração e abrir a loja se a extensão faltar"; Flags: checkedonce',
  'Name: "Edge"; Description: "Edge"; GroupDescription: "Preparar integração e abrir a loja se a extensão faltar"; Flags: checkedonce'
)) {
  if (-not $installerV020.Contains($value)) { throw "0.2.0 installer is missing item 01 behavior: $value" }
}
if ([regex]::Matches($installerV020, [regex]::Escape('CloseFlowDMForFileChange(ErrorMessage)')).Count -lt 2) {
  throw '0.2.0 installer must close FlowDM before install and uninstall operations'
}
$browserSetup = Get-Content -LiteralPath (Join-Path $project 'packaging\BrowserSetup.cs') -Raw
foreach ($value in @('StoreExtensionRegistered(target)', 'NativeHostRegistration.StorePageUrl(target)', 'ApplyInstallerSetupCommand(Store, Root, args)', 'UninstallOwnedRegistrations(Store, Root)', 'OfferStorePages(BrowserTarget.BraveChrome)', 'OfferStorePages(BrowserTarget.Edge)', 'NativeHostRegistration.StoreExtensionInstalled(userDataRoot, target)', 'Process.Start(executable, NativeHostRegistration.StorePageUrl(target))')) {
  if (-not $browserSetup.Contains($value)) { throw "Browser setup helper is missing the store offer route: $value" }
}
$registration = Get-Content -LiteralPath (Join-Path $project 'packaging\NativeHostRegistration.cs') -Raw
if ($registration.Contains('RegisterStoreExtension(') -or $registration.Contains('store.WriteValue(')) {
  throw 'The 0.2.0 installer helper must not register store offers in the browser Registry'
}
if ($installerV020.Contains('[Registry]')) {
  throw 'The 0.2.0 installer must not create browser extension offer registry keys'
}
Write-Output 'PASS: store-page-if-missing routing, Native Messaging registration, legacy owned-key cleanup, helper tests, and installer checks.'

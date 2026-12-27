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
  'Name: "BraveChrome"',
  'Name: "Edge"'
)
foreach ($value in $expected) {
  if (-not $installer.Contains($value)) { throw "0.1.9 installer is missing store integration entry: $value" }
}
if ($installer.Contains('[Registry]') -or $installer.Contains('Flags: uninsdeletekey')) {
  throw 'Installer must not delete shared extension registry keys unconditionally'
}
$browserSetup = Get-Content -LiteralPath (Join-Path $project 'packaging\BrowserSetup.cs') -Raw
foreach ($value in @('StoreExtensionRegistered(target)', 'NativeHostRegistration.StorePageUrl(target)', 'ApplyInstallerSetupCommand(Store, Root, args)', 'UninstallOwnedRegistrations(Store, Root)', 'OpenExtensionPage(BrowserTarget.BraveChrome)', 'OpenExtensionPage(BrowserTarget.Edge)')) {
  if (-not $browserSetup.Contains($value)) { throw "Browser setup helper is missing the store offer route: $value" }
}
Write-Output 'PASS: store IDs/update URLs, per-browser store offer routing, Native Messaging allowlist, installer helper compilation, and owned-registration uninstall safety.'

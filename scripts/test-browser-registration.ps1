$ErrorActionPreference = 'Stop'
$project = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$outDir = Join-Path $project 'target\item02-registration-tests'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$compiler = Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$exe = Join-Path $outDir 'NativeHostRegistrationTests.exe'
$fixture = Join-Path $outDir 'fixture'
& $compiler /nologo /codepage:65001 /target:exe /reference:System.Web.Extensions.dll "/out:$exe" (Join-Path $project 'packaging\NativeHostRegistration.cs') (Join-Path $project 'packaging\tests\NativeHostRegistrationTests.cs')
if ($LASTEXITCODE -ne 0) { throw "Registration test compilation failed: $LASTEXITCODE" }
& $exe $fixture
if ($LASTEXITCODE -ne 0) { throw "Registration tests failed: $LASTEXITCODE" }
$installer = Get-Content -LiteralPath (Join-Path $project 'packaging\FlowDM-v015.iss') -Raw
foreach ($expected in @(
  'Brave e Chrome (integração compartilhada)',
  'Name: "BraveChrome"; Description: "Brave e Chrome (integração compartilhada)"',
  'Name: "Edge"; Description: "Edge"',
  'Flags: unchecked',
  'Parameters: "{code:BrowserArgs}"',
  'WizardIsTaskSelected(''BraveChrome'')',
  'WizardIsTaskSelected(''Edge'')',
  '--BraveChrome',
  '--Edge',
  'Parameters: "--uninstall"'
)) {
  if (-not $installer.Contains($expected)) { throw "Installer browser task mismatch: $expected" }
}
$legacyScript = Get-Content -LiteralPath (Join-Path $project 'scripts\Register-NativeHost-v011.ps1') -Raw
if ($legacyScript.Contains('Software\BraveSoftware\Brave-Browser\NativeMessagingHosts')) { throw 'Legacy registrar still maps Brave to the BraveSoftware key' }
if (-not $legacyScript.Contains('BraveChrome=') -or -not $legacyScript.Contains('Software\Google\Chrome\NativeMessagingHosts')) { throw 'Legacy registrar is missing the shared Brave/Chrome mapping' }
$packageScript = Get-Content -LiteralPath (Join-Path $project 'scripts\package-v015.ps1') -Raw
foreach ($expected in @('build-help-v015.cjs', 'packaging\FlowDM-v015.iss', 'browser-extension', 'LEIA-ME.txt', 'FlowDM-Portable-0.1.5-x64.zip', '--target-dir $cargoTarget', 'if($packageVersion -ne ''0.1.5'')')) {
  if (-not $packageScript.Contains($expected)) { throw "0.1.5 package flow is missing: $expected" }
}
if (-not (Test-Path (Join-Path $project 'scripts\build-help-v015.cjs'))) { throw '0.1.5 help builder is missing' }
Write-Output 'PASS: installer optional tasks, helper update/uninstall safety, legacy registrar mapping, and 0.1.5 package wiring checks.'

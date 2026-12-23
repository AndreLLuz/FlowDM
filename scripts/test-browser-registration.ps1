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
foreach ($expected in @('Brave e Chrome (integração compartilhada)', 'Name: "Edge"', 'Parameters: "{code:BrowserArgs}"', '--BraveChrome', '--Edge', 'Parameters: "--uninstall"')) {
  if (-not $installer.Contains($expected)) { throw "Installer browser task mismatch: $expected" }
}
$legacyScript = Get-Content -LiteralPath (Join-Path $project 'scripts\Register-NativeHost-v011.ps1') -Raw
if ($legacyScript.Contains('Software\BraveSoftware\Brave-Browser\NativeMessagingHosts')) { throw 'Legacy registrar still maps Brave to the BraveSoftware key' }
if (-not $legacyScript.Contains('BraveChrome=') -or -not $legacyScript.Contains('Software\Google\Chrome\NativeMessagingHosts')) { throw 'Legacy registrar is missing the shared Brave/Chrome mapping' }
Write-Output 'PASS: installer task wiring and legacy registrar mapping checks.'

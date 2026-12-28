param([string]$InnoCompiler, [switch]$Installer)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$release = Join-Path $root 'target\release'
$compiler = Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
& $compiler /nologo /codepage:65001 /target:winexe /reference:System.Web.Extensions.dll /reference:System.Windows.Forms.dll /reference:System.Drawing.dll "/out:$release\FluxoDM-Browser.exe" "$root\packaging\BrowserSetup.cs" "$root\packaging\NativeHostRegistration.cs"
if ($LASTEXITCODE -ne 0) { throw 'Browser setup compilation failed' }
Copy-Item -LiteralPath (Join-Path $root 'browser-extension') -Destination $release -Recurse -Force
node "$root\scripts\build-firefox-extension.cjs" "$release\browser-extension-firefox"
if ($LASTEXITCODE -ne 0) { throw 'Firefox extension generation failed' }
if (-not $Installer) { return }

# Produce a test installer in a directory separate from the published 0.2.1 package.
$dist = Join-Path $root 'target\flowdm-item09\package'
$stage = Join-Path $dist ('stage-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage -Force | Out-Null
foreach ($file in @('fluxodm.exe', 'fluxodm-native-host.exe', 'FluxoDM-Browser.exe')) {
    Copy-Item -LiteralPath (Join-Path $release $file) -Destination $stage
}
Copy-Item -LiteralPath (Join-Path $root 'browser-extension') -Destination $stage -Recurse
Copy-Item -LiteralPath (Join-Path $release 'browser-extension-firefox') -Destination $stage -Recurse
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $stage
New-Item -ItemType Directory -Path (Join-Path $stage 'assets') | Out-Null
Copy-Item -LiteralPath (Join-Path $root 'assets\fluxodm.ico'),(Join-Path $root 'assets\fluxodm-classic.ico') -Destination (Join-Path $stage 'assets')
if (Test-Path (Join-Path $release 'help')) { Copy-Item -LiteralPath (Join-Path $release 'help') -Destination $stage -Recurse }
@('FlowDM — gerenciador de downloads', 'Firefox: about:debugging, Este Firefox, carregar extensão temporária em browser-extension-firefox.', 'Opera: use opera://extensions e carregue browser-extension sem compactação.') | Set-Content -LiteralPath (Join-Path $stage 'LEIA-ME.txt') -Encoding UTF8
$runtime = Join-Path $dist 'vc_redist.x64.exe'
if (-not (Test-Path $runtime)) { Copy-Item -LiteralPath (Join-Path $root 'target\flowdm-v021\package\vc_redist.x64.exe') -Destination $runtime }
$signature = Get-AuthenticodeSignature -LiteralPath $runtime
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'CN=Microsoft Corporation(?:,|$)') { throw 'Invalid Microsoft runtime signature' }
if (-not $InnoCompiler) {
    $command = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($command) { $InnoCompiler = $command.Source }
    else { $InnoCompiler = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe' }
}
if (-not (Test-Path -LiteralPath $InnoCompiler)) { throw 'Inno Setup compiler not found. Use -InnoCompiler with its path.' }
& $InnoCompiler "/DStageDir=$stage" "$root\packaging\FlowDM-v022.iss"
if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }

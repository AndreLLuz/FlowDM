param([switch]$SkipBuild, [switch]$PortableOnly, [switch]$Offline, [string]$InnoCompiler, [string]$TargetDirectory='flowdm-v023')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
if($TargetDirectory -notmatch '^flowdm-v023(?:-[a-z0-9-]+)?$'){throw 'TargetDirectory must be flowdm-v023 or a flowdm-v023-* directory name'}
$targetDir=Join-Path (Join-Path $root 'target') $TargetDirectory
$cargoTarget=Join-Path $targetDir 'build-target'
$release=Join-Path $cargoTarget 'release'
$dist=Join-Path $targetDir 'package'
$packageDirWasPresent=Test-Path $dist
if($packageDirWasPresent -and @(Get-ChildItem -LiteralPath $dist -Force).Count -gt 0){throw "Refusing to overwrite existing 0.2.3 package output: $dist"}
$portable=Join-Path $dist ("stage-v023-" + [Guid]::NewGuid().ToString("N"))
$issc=Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'
if(-not(Test-Path $issc)){$cmd=Get-Command ISCC.exe -ErrorAction SilentlyContinue; if($cmd){$issc=$cmd.Source}else{$issc=Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'}}
if($InnoCompiler){$issc=$InnoCompiler}
. (Join-Path $PSScriptRoot 'package-v022\build.ps1')
. (Join-Path $PSScriptRoot 'package-v022\validate-release.ps1')
. (Join-Path $PSScriptRoot 'package-v022\stage-portable.ps1')
. (Join-Path $PSScriptRoot 'package-v022\portable-zip.ps1')
. (Join-Path $PSScriptRoot 'package-v022\chromium-extensions.ps1')

. (Join-Path $PSScriptRoot 'package-v022\firefox-extension.ps1')

if($PortableOnly){Get-FileHash $zip,$chromeStoreZip,$edgeStoreZip,$operaStoreZip,$firefoxZip -Algorithm SHA256; return}
. (Join-Path $PSScriptRoot 'package-v022\installer-and-checksums.ps1')

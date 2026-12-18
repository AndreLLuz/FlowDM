# Isolated Inno installation: unique uninstall identity; production payload is byte-compared.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$box=Join-Path $root ('target\v012-install-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $box | Out-Null
$source=Join-Path $root 'packaging\FluxoDM-v012.iss'
$testSource=Join-Path $root 'packaging\FluxoDM-v012-test.iss'
$s=[IO.File]::ReadAllText($source)
$s=$s.Replace('B8F5E58A-64C2-47C8-9E17-417119C1A711','8A393599-98EA-4DCC-9BA6-28D38CA709F2')
$s=$s.Replace('DefaultGroupName=FluxoDM','DefaultGroupName=FluxoDM-v012-test')
$s=$s.Replace('OutputDir=..\target\dpi-fix-v012\package','OutputDir='+$box)
$s=$s.Replace('{autoprograms}\FluxoDM','{group}\FluxoDM')
$compiler=Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'
[IO.File]::WriteAllText($testSource,$s,[Text.UTF8Encoding]::new($true))
try {
 & $compiler $testSource | Out-Null
 if($LASTEXITCODE -ne 0){throw 'Test installer compile failed'}
} finally {Remove-Item -LiteralPath $testSource}
$dest=Join-Path $box 'installed'
$setup=Join-Path $box 'FluxoDM-Setup-0.1.2-x64.exe'
$p=Start-Process $setup -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOICONS','/TASKS=""',('/DIR="'+$dest+'"'),('/LOG="'+$box+'\install.log"')) -PassThru -Wait
if($p.ExitCode -ne 0){throw "Install failed: $($p.ExitCode)"}
try {
 $stage=Join-Path $root 'target\dpi-fix-v012\package\stage-final-20261218'
 $count=0
 foreach($f in Get-ChildItem $stage -Recurse -File){
  $rel=$f.FullName.Substring($stage.Length+1)
  $installed=Join-Path $dest $rel
  if(!(Test-Path $installed) -or (Get-FileHash $f.FullName).Hash -ne (Get-FileHash $installed).Hash){throw "Payload mismatch: $rel"}
  $count++
 }
 if(Test-Path (Join-Path $dest 'portable.flag')){throw 'Installed app has portable flag'}
 Write-Output "INSTALL_PAYLOAD_IDENTICAL=PASS files=$count"
} finally {
 $uninstall=Join-Path $dest 'unins000.exe'
 if(Test-Path $uninstall){
  $u=Start-Process $uninstall -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -PassThru -Wait
  if($u.ExitCode -ne 0){throw 'Uninstall failed'}
 }
}
if(Test-Path (Join-Path $dest 'fluxodm.exe')){throw 'App remained after uninstall'}
if(Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8A393599-98EA-4DCC-9BA6-28D38CA709F2}_is1'){throw 'Test uninstall entry remained'}
Write-Output "INSTALL_UNINSTALL=PASS sandbox=$box"

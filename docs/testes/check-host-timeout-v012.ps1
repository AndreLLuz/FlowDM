# Teste isolado: quando o app nao abre a janela a tempo, o host NAO responde ok.
# Usa um fluxodm.exe falso (processo sem janela) dentro de target\; nada e instalado.
$ErrorActionPreference='Stop'
$project=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$release=Join-Path $project 'target\release-v012\release'
$sandbox=Join-Path $project ('target\v012-timeout-'+[Guid]::NewGuid().ToString('N'))
$id='hoijmklneijgogldgnhekipgponlhpph'
$origin="chrome-extension://$id/"
$hostExe=Join-Path $sandbox 'fluxodm-native-host.exe'
$fakeExe=Join-Path $sandbox 'fluxodm.exe'
$csc=Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
New-Item -ItemType Directory -Force -Path $sandbox | Out-Null
Copy-Item (Join-Path $release 'fluxodm-native-host.exe') $hostExe -Force
$cs=Join-Path $sandbox 'sleep.cs'
[IO.File]::WriteAllText($cs,'class P{static void Main(){System.Threading.Thread.Sleep(60000);}}')
& $csc /nologo /target:winexe "/out:$fakeExe" $cs | Out-Null
if($LASTEXITCODE -ne 0 -or -not (Test-Path $fakeExe)){throw 'Falha ao compilar fluxodm falso'}
foreach($f in 'fluxodm-native-host.exe','fluxodm.exe'){if(-not(Test-Path (Join-Path $release $f))){throw "Compilar release antes: $f"}}
& (Join-Path $project 'scripts\Prepare-NativeHost-v010.ps1') -ExtensionIds $id -TargetDir $sandbox -Force | Out-Null
if($LASTEXITCODE -and $LASTEXITCODE -ne 0){throw 'Manifesto nao criado'}
function Invoke-Host($request) {
 $psi=New-Object Diagnostics.ProcessStartInfo
 $psi.FileName=$hostExe
 $psi.Arguments=$origin
 $psi.WorkingDirectory=$sandbox
 $psi.UseShellExecute=$false
 $psi.CreateNoWindow=$true
 $psi.RedirectStandardInput=$true
 $psi.RedirectStandardOutput=$true
 $psi.RedirectStandardError=$true
 $p=[Diagnostics.Process]::Start($psi)
 try {
  $json=$request|ConvertTo-Json -Compress -Depth 4
  $bytes=[Text.Encoding]::UTF8.GetBytes($json)
  $p.StandardInput.BaseStream.Write([BitConverter]::GetBytes([uint32]$bytes.Length),0,4)
  $p.StandardInput.BaseStream.Write($bytes,0,$bytes.Length)
  $p.StandardInput.BaseStream.Flush()
  $head=New-Object byte[] 4;$offset=0
  while($offset -lt 4){$n=$p.StandardOutput.BaseStream.Read($head,$offset,4-$offset);if($n -le 0){throw 'Host fechou stdout'};$offset+=$n}
  $size=[BitConverter]::ToUInt32($head,0)
  $answer=New-Object byte[] ([int]$size);$offset=0
  while($offset -lt $size){$n=$p.StandardOutput.BaseStream.Read($answer,$offset,$size-$offset);if($n -le 0){throw 'Resposta truncada'};$offset+=$n}
  $p.StandardInput.Close()
  if(-not $p.WaitForExit(15000)){throw 'Host nao encerrou'}
  return ([Text.Encoding]::UTF8.GetString($answer)|ConvertFrom-Json)
 } finally { if(-not $p.HasExited){$p.Kill()}; $p.Dispose() }
}
try {
 $sw=[Diagnostics.Stopwatch]::StartNew()
 $result=Invoke-Host @{version=1;type='download';url='https://example.org/timeout-check.zip'}
 $elapsed=$sw.ElapsedMilliseconds
 if($result.ok){throw 'Host respondeu ok sem o aplicativo abrir a confirmacao'}
 if($elapsed -lt 10000){throw "Timeout curto demais: $elapsed ms"}
 if($elapsed -gt 20000){throw "Timeout longo demais: $elapsed ms"}
 Write-Output "HOST_TIMEOUT_NO_OK=PASS (elapsed=${elapsed}ms error=$($result.error))"
} finally {
 Get-Process -Name fluxodm -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $fakeExe } | ForEach-Object { if(-not $_.HasExited){$_.Kill()} }
}

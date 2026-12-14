$ErrorActionPreference = "Stop"
$root = "C:\Users\AndreLL\Documents\FluxoDM-Chat"
$exe = Join-Path $root "target\release-v006\release\fluxodm.exe"
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes de executar o teste isolado.'}
$fake = Join-Path $env:TEMP ("FluxoDM-v006-folders-test-" + [Guid]::NewGuid().ToString("N"))
$previousProfile = $env:USERPROFILE
$previousLocal = $env:LOCALAPPDATA
$proc = $null
[IO.Directory]::CreateDirectory((Join-Path $fake "Downloads")) | Out-Null
[IO.Directory]::CreateDirectory((Join-Path $fake "LocalAppData")) | Out-Null
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class FluxTest {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
}
'@
try {
  $env:USERPROFILE = $fake
  $env:LOCALAPPDATA = Join-Path $fake "LocalAppData"
  $proc = Start-Process -FilePath $exe -PassThru
  $env:USERPROFILE = $previousProfile
  $env:LOCALAPPDATA = $previousLocal
  $h = [IntPtr]::Zero
  $end = [DateTime]::UtcNow.AddSeconds(10)
  do {
    Start-Sleep -Milliseconds 120
    $h = [FluxTest]::FindWindow("FluxoDM.Native","FluxoDM v0.0.6 - Filas e agendamento")
  } while ($h -eq [IntPtr]::Zero -and [DateTime]::UtcNow -lt $end)
  if ($h -eq [IntPtr]::Zero) { throw "FluxoDM não iniciou a janela para teste." }
  foreach($name in @("Compactados","Documentos","Música","Programas","Vídeos","Torrents")) {
    $path = Join-Path (Join-Path $fake "Downloads") $name
    if(-not [IO.Directory]::Exists($path)){throw ("Subpasta ausente: "+$path)}
    Write-Output ("PASTA_OK "+$name)
  }
  $queue = Join-Path $fake "LocalAppData\FluxoDM-Chat\queues-v1.dat"
  if(-not [FluxTest]::PostMessage($h,0x10,[IntPtr]::Zero,[IntPtr]::Zero)){throw "Falha ao fechar GUI"}
  if(-not $proc.WaitForExit(12000)){throw "GUI não fechou normalmente"}
  if(-not [IO.File]::Exists($queue)){throw "Configuração das filas não foi salva"}
  Write-Output "FOLDERS_AND_PERSISTENCE_SMOKE=PASS"
} finally {
  $env:USERPROFILE = $previousProfile
  $env:LOCALAPPDATA = $previousLocal
  if($proc -and -not $proc.HasExited) { $null = $proc.CloseMainWindow(); if(-not $proc.WaitForExit(5000)){ Write-Warning "Aplicação de teste ainda aberta; pasta temporária preservada." } }
  if(-not $proc -or $proc.HasExited){ if(Test-Path $fake){Remove-Item -LiteralPath $fake -Force -Recurse} }
}

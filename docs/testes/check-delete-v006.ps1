$ErrorActionPreference="Stop"
$root="C:\Users\AndreLL\Documents\FluxoDM-Chat"
$exe=Join-Path $root "target\release-v006\release\fluxodm.exe"
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes de executar o teste isolado.'}
$fake=Join-Path $env:TEMP ("FluxoDM-v006-delete-test-"+[Guid]::NewGuid().ToString("N"))
$oldProfile=$env:USERPROFILE
$oldLocal=$env:LOCALAPPDATA
$proc=$null
[IO.Directory]::CreateDirectory((Join-Path $fake "Downloads"))|Out-Null
[IO.Directory]::CreateDirectory((Join-Path $fake "LocalAppData"))|Out-Null
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class TestDeleteWin {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,uint msg,IntPtr wp,IntPtr lp);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr wp,IntPtr lp);
}
'@
function WaitWindow($cls,$title,[int]$seconds=10) {
  $end=[DateTime]::UtcNow.AddSeconds($seconds)
  do {
    $h=[TestDeleteWin]::FindWindow($cls,$title)
    if($h -ne [IntPtr]::Zero){return $h}
    Start-Sleep -Milliseconds 100
  } while ([DateTime]::UtcNow -lt $end)
  throw "Janela não encontrada: $title"
}
function Count($main) {
  $h=[TestDeleteWin]::GetDlgItem($main,12)
  return [TestDeleteWin]::SendMessage($h,0x1004,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32()
}
try {
  $env:USERPROFILE=$fake
  $env:LOCALAPPDATA=Join-Path $fake "LocalAppData"
  $destination=Join-Path $fake "Downloads\arquivo-teste.bin"
  $args=@("--url", "https://example.org/arquivo-teste.bin", "--output", $destination)
  $proc=Start-Process -FilePath $exe -ArgumentList $args -PassThru
  $env:USERPROFILE=$oldProfile
  $env:LOCALAPPDATA=$oldLocal
  $main=WaitWindow "FluxoDM.Native" "FluxoDM v0.0.6 - Filas e agendamento"
  $add=WaitWindow "FluxoDM.Native" "Informação do arquivo de download"
  Start-Sleep -Milliseconds 250
  if(-not [TestDeleteWin]::PostMessage($add,0x111,[IntPtr]311,[IntPtr]::Zero)){throw "Falha ao adicionar arquivo"}
  $end=[DateTime]::UtcNow.AddSeconds(5)
  do {Start-Sleep -Milliseconds 120; $count=Count $main}while($count -ne 1 -and [DateTime]::UtcNow -lt $end)
  if($count -ne 1){throw ("Esperava download enfileirado, encontrei "+$count)}
  Write-Output "QUEUED_ONE=PASS"
  $null=[TestDeleteWin]::PostMessage($main,0x111,[IntPtr]104,[IntPtr]::Zero)
  $warning=WaitWindow "#32770" "Confirmar exclusão — FluxoDM"
  if((Count $main)-ne 1){throw "Download excluído antes de confirmar!"}
  $null=[TestDeleteWin]::PostMessage($warning,0x111,[IntPtr]7,[IntPtr]::Zero)
  Start-Sleep -Milliseconds 260
  if((Count $main)-ne 1){throw "Clique Não deveria preservar arquivo na lista"}
  Write-Output "DELETE_NO_PRESERVES_LIST=PASS"
  $null=[TestDeleteWin]::PostMessage($main,0x111,[IntPtr]104,[IntPtr]::Zero)
  $warning=WaitWindow "#32770" "Confirmar exclusão — FluxoDM"
  $null=[TestDeleteWin]::PostMessage($warning,0x111,[IntPtr]6,[IntPtr]::Zero)
  $end=[DateTime]::UtcNow.AddSeconds(5)
  do {Start-Sleep -Milliseconds 130; $count=Count $main}while($count -ne 0 -and [DateTime]::UtcNow -lt $end)
  if($count -ne 0){throw "Clique Sim não removeu arquivo da lista"}
  Write-Output "DELETE_YES_REMOVES_LIST=PASS"
  if(Test-Path $destination){throw "A aplicação criou um download inexistente; teste não deveria baixar"}
  $null=[TestDeleteWin]::PostMessage($main,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
  if(-not $proc.WaitForExit(12000)){throw "Programa não fechou normalmente"}
  Write-Output "DELETE_CONFIRM_GUI_SMOKE=PASS"
} finally {
  $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
  if($proc -and -not $proc.HasExited){$null=$proc.CloseMainWindow();if(-not $proc.WaitForExit(4000)){Write-Warning "GUI ainda aberta; preservado diretório temporário"}}
  if(-not $proc -or $proc.HasExited) {if(Test-Path $fake){Remove-Item -LiteralPath $fake -Recurse -Force}}
}
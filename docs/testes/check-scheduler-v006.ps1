$ErrorActionPreference='Stop'
$root='C:\Users\AndreLL\Documents\FluxoDM-Chat'
$exe=Join-Path $root 'target\release-v006\release\fluxodm.exe'
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes de executar o teste isolado.'}
$fixture=Join-Path $root 'docs\testes\http-range-v006.cjs'
$testRoot=Join-Path $env:TEMP ('FluxoDM-v006-schedule-'+[Guid]::NewGuid().ToString('N'))
$local=Join-Path $testRoot 'LocalAppData'
$downloads=Join-Path $testRoot 'Downloads'
[IO.Directory]::CreateDirectory($local)|Out-Null
[IO.Directory]::CreateDirectory($downloads)|Out-Null
$oldProfile=$env:USERPROFILE
$oldLocal=$env:LOCALAPPDATA
$oldDelay=$env:FLUXODM_TEST_DELAY_MS
$node=$null;$app=$null
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class FluxScheduleTest {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll", EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr SendText(IntPtr h,uint m,IntPtr w,string text);
 [DllImport("user32.dll", EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr ReadText(IntPtr h,uint m,IntPtr w,StringBuilder text);
 [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
}
'@
function Window($title){
 $until=[DateTime]::UtcNow.AddSeconds(10)
 do {
  $h=[FluxScheduleTest]::FindWindow('FluxoDM.Native',$title)
  if($h -ne [IntPtr]::Zero){return $h}
  Start-Sleep -Milliseconds 100
 }while([DateTime]::UtcNow -lt $until)
 throw ('Janela ausente: '+$title)
}
function Cmd($h,[int]$id){
 if(-not [FluxScheduleTest]::PostMessage($h,0x111,[IntPtr]$id,[IntPtr]::Zero)){
  throw ('WM_COMMAND falhou: '+$id)
 }
}
function GetValue($h,[int]$id){
 $s=[Text.StringBuilder]::new(2048)
 $null=[FluxScheduleTest]::ReadText([FluxScheduleTest]::GetDlgItem($h,$id),0xD,[IntPtr]$s.Capacity,$s)
 return $s.ToString()
}
function SetValue($h,[int]$id,$value){
 $r=[FluxScheduleTest]::SendText([FluxScheduleTest]::GetDlgItem($h,$id),0xC,[IntPtr]::Zero,[string]$value)
 if($r -eq [IntPtr]::Zero){throw ('WM_SETTEXT falhou para '+$id)}
}
function SetCheck($h,[int]$id,[bool]$on){
 $null=[FluxScheduleTest]::SendMessage([FluxScheduleTest]::GetDlgItem($h,$id),0xF1,[IntPtr]([int]$on),[IntPtr]::Zero)
}
try{
 $serverOut=Join-Path $testRoot 'node.log'
 $serverErr=Join-Path $testRoot 'node-errors.log'
 $env:FLUXODM_TEST_DELAY_MS='1200'
 $node=Start-Process node.exe -ArgumentList ('"'+$fixture+'"') -PassThru -RedirectStandardOutput $serverOut -RedirectStandardError $serverErr
 $info=$null
 for($i=0;$i -lt 80 -and !$info;$i++){
  Start-Sleep -Milliseconds 100
  if(Test-Path $serverOut){
   $line=Get-Content $serverOut -TotalCount 1 -ErrorAction SilentlyContinue
   if($line){try{$info=$line|ConvertFrom-Json}catch{}}
  }
 }
 if(!$info){throw 'Servidor HTTP local nao iniciou'}
 $url='http://127.0.0.1:'+$info.port+'/file-3.pdf'
 $env:USERPROFILE=$testRoot
 $env:LOCALAPPDATA=$local
 $app=Start-Process -FilePath $exe -ArgumentList @('--url',$url) -PassThru
 $env:USERPROFILE=$oldProfile
 $env:LOCALAPPDATA=$oldLocal
 $main=Window 'FluxoDM v0.0.6 - Filas e agendamento'
 $confirm=Window 'Informação do arquivo de download'
 Start-Sleep -Milliseconds 200
 $expect=Join-Path $downloads 'Documentos\file-3.pdf'
 $actual=GetValue $confirm 306
 $cat=[FluxScheduleTest]::SendMessage([FluxScheduleTest]::GetDlgItem($confirm,303),0x147,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32()
 if($actual -ne $expect -or $cat -ne 2){
  throw ('Auto-nome/categoria incorretos. Esperado='+$expect+' recebido='+$actual+' categoria='+$cat)
 }
 Write-Output 'AUTO_FILENAME_CATEGORY_AND_FOLDER=PASS'
 Cmd $confirm 311
 Start-Sleep -Milliseconds 300
 Cmd $main 107
 $scheduler=Window 'FluxoDM 0.0.6 — Filas, categorias e agendamento'
 Start-Sleep -Milliseconds 300
 $now=[DateTime]::Now
 $start=$now.AddMinutes(1)
 $stop=$start.AddMinutes(1)
 $startTime=$start.ToString('HH:mm')
 $stopTime=$stop.ToString('HH:mm')
 SetCheck $scheduler 611 $true
 SetValue $scheduler 612 $startTime
 SetCheck $scheduler 613 $true
 SetValue $scheduler 614 $stopTime
 Cmd $scheduler 606
 Start-Sleep -Milliseconds 250
 $queuestate=Join-Path $local 'FluxoDM-Chat\queues-v1.dat'
 if(-not(Test-Path $queuestate)){throw 'Agendamento nao salvo'}
 Write-Output ('SCHEDULE_CONFIGURED START='+$startTime+' STOP='+$stopTime+' NOW='+$now.ToString('HH:mm:ss'))
 $partial=Join-Path $downloads 'Documentos\file-3.pdf.part'
 $until=[DateTime]::Now.AddSeconds(85)
 $started=$false
 do{
  Start-Sleep -Milliseconds 550
  $infoText=GetValue $scheduler 630
  if((Test-Path $partial) -and $infoText.Contains('INICIADA')){
   $started=$true;break
  }
  $app.Refresh()
  if($app.HasExited){throw ('FluxoDM terminou inesperadamente: '+$app.ExitCode)}
 }while([DateTime]::Now -lt $until)
 if(!$started){throw ('Agendamento nao iniciou no horario. Status: '+$infoText)}
 Write-Output ('SCHEDULED_START_ACTIVATED=PASS AT='+[DateTime]::Now.ToString('HH:mm:ss'))
 $until=[DateTime]::Now.AddSeconds(85)
 $stopped=$false
 do{
  Start-Sleep -Milliseconds 650
  $infoText=GetValue $scheduler 630
  if($infoText.Contains('PARADA')){
    $stopped=$true;break
  }
  $app.Refresh()
  if($app.HasExited){throw ('FluxoDM terminou inesperadamente: '+$app.ExitCode)}
 }while([DateTime]::Now -lt $until)
 if(!$stopped){throw ('Agendamento nao parou no horario. Status: '+$infoText)}
 Write-Output ('SCHEDULED_STOP_ACTIVATED=PASS AT='+[DateTime]::Now.ToString('HH:mm:ss'))
 Cmd $scheduler 607
 Start-Sleep -Milliseconds 200
 $null=[FluxScheduleTest]::PostMessage($main,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
 if(-not $app.WaitForExit(20000)){throw 'Encerramento normal do FluxoDM excedeu limite'}
 Write-Output 'SCHEDULER_GUI_END_TO_END=PASS'
}finally{
 $env:USERPROFILE=$oldProfile
 $env:LOCALAPPDATA=$oldLocal
 $env:FLUXODM_TEST_DELAY_MS=$oldDelay
 if($app){try{$app.Refresh();if(-not $app.HasExited){
  $null=$app.CloseMainWindow()
  if(-not $app.WaitForExit(4500)){Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue}
 }}catch{}}
 if($node){try{$node.Refresh();if(-not $node.HasExited){Stop-Process -Id $node.Id -Force -ErrorAction SilentlyContinue}}catch{}}
 if(Test-Path $testRoot){
  try{Remove-Item -LiteralPath $testRoot -Force -Recurse -ErrorAction Stop}
  catch{Write-Output ('CLEANUP_WARNING='+$_.Exception.Message)}
 }
}

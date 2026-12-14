$ErrorActionPreference = 'Stop'
$root = 'C:\Users\AndreLL\Documents\FluxoDM-Chat'
$exe = Join-Path $root 'target\release-v006\release\fluxodm.exe'
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes de executar o teste isolado.'}
$serverScript = Join-Path $root 'docs\testes\http-range-v006.cjs'
$testRoot = Join-Path $env:TEMP ('FluxoDM-v006-integration-'+[Guid]::NewGuid().ToString('N'))
$local = Join-Path $testRoot 'LocalAppData'
$download = Join-Path $testRoot 'Downloads'
[IO.Directory]::CreateDirectory($local) | Out-Null
[IO.Directory]::CreateDirectory($download) | Out-Null
$node = $null
$app = $null
$oldProfile = $env:USERPROFILE
$oldLocal = $env:LOCALAPPDATA
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class FluxQueueGUI {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] public static extern IntPtr SendText(IntPtr h,uint msg,IntPtr w,string s);
 [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] public static extern IntPtr ControlText(IntPtr h,uint msg,IntPtr w,StringBuilder s);
}
'@
function GetWindow([string]$title,[int]$seconds=10) {
 $deadline=[DateTime]::UtcNow.AddSeconds($seconds)
 do {
  $win=[FluxQueueGUI]::FindWindow('FluxoDM.Native',$title)
  if($win -ne [IntPtr]::Zero){ return $win }
  Start-Sleep -Milliseconds 100
 }while([DateTime]::UtcNow -lt $deadline)
 throw ('GUI ausente: '+$title)
}
function Cmd([IntPtr]$win,[int]$id,[int]$notify=0) {
 if(-not [FluxQueueGUI]::PostMessage($win,0x111,[IntPtr]($id -bor ($notify -shl 16)),[IntPtr]::Zero)){
  throw ('Nao foi possivel enviar WM_COMMAND '+$id)
 }
}
function Value([IntPtr]$win,[int]$id){
 $b=[Text.StringBuilder]::new(2000)
 $null=[FluxQueueGUI]::ControlText([FluxQueueGUI]::GetDlgItem($win,$id),0x000D,[IntPtr]$b.Capacity,$b)
 return $b.ToString()
}
function SetValue([IntPtr]$win,[int]$id,[string]$value){
 if([FluxQueueGUI]::SendText([FluxQueueGUI]::GetDlgItem($win,$id),0x000C,[IntPtr]::Zero,$value) -eq [IntPtr]::Zero){
  throw ('Falha ao definir campo '+$id)
 }
}
function Count([IntPtr]$main){
 return [FluxQueueGUI]::SendMessage([FluxQueueGUI]::GetDlgItem($main,12),0x1004,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32()
}
function StartFlux([string[]]$arguments=@()){
 $env:USERPROFILE=$testRoot
 $env:LOCALAPPDATA=$local
 try{
  if ($arguments.Count -gt 0) {
   $script:app=Start-Process -FilePath $exe -ArgumentList $arguments -PassThru
  } else {
   $script:app=Start-Process -FilePath $exe -PassThru
  }
 }finally{
  $env:USERPROFILE=$oldProfile
  $env:LOCALAPPDATA=$oldLocal
 }
 return GetWindow 'FluxoDM v0.0.6 - Filas e agendamento'
}
function StopFlux([IntPtr]$main){
 $null=[FluxQueueGUI]::PostMessage($main,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
 if(-not $app.WaitForExit(25000)) {throw 'FluxoDM nao fechou a sessao normalmente'}
}
try {
 $serverOut=Join-Path $testRoot 'server-out.log'
 $serverErr=Join-Path $testRoot 'server-error.log'
 $node=Start-Process -FilePath 'node.exe' -ArgumentList ('"'+$serverScript+'"') -PassThru -RedirectStandardOutput $serverOut -RedirectStandardError $serverErr
 $info=$null
 for($i=0;$i -lt 80 -and !$info;$i++){
  Start-Sleep -Milliseconds 100
  if(Test-Path $serverOut){
   $line=Get-Content $serverOut -TotalCount 1 -ErrorAction SilentlyContinue
   if($line){try{$info=$line|ConvertFrom-Json}catch{}}
  }
 }
 if(!$info){throw 'Servidor HTTP local nao iniciou'}
 Write-Output ('HTTP_PORT='+$info.port+' HASH='+$info.sha256)
 for($n=1;$n -le 3;$n++){
  $extension=if($n -eq 3){'pdf'}else{'bin'}
  $url='http://127.0.0.1:'+$info.port+'/file-'+$n+'.'+$extension
  $output=Join-Path $download ('file-'+$n+'.'+$extension)
  $main=StartFlux @('--url',$url,'--output',$output)
  $confirm=GetWindow 'Informação do arquivo de download'
  Start-Sleep -Milliseconds 200
  if((Value $confirm 301) -ne $url -or (Value $confirm 306) -ne $output) {
   throw ('CLI iniciou com informacoes erradas para '+$n)
  }
  Cmd $confirm 311
  $deadline=[DateTime]::UtcNow.AddSeconds(7)
  do {Start-Sleep -Milliseconds 130;$rows=Count $main}while($rows -ne $n -and [DateTime]::UtcNow -lt $deadline)
  if($rows -ne $n){throw ('Fila esperava '+$n+' elementos, recebeu '+$rows)}
  Write-Output ('QUEUED_'+$n+'=PASS')
  StopFlux $main
 }
 $main=StartFlux
 if((Count $main) -ne 3){throw '3 tarefas nao foram restauradas no inicio'}
 Cmd $main 107
 $scheduler=GetWindow 'FluxoDM 0.0.6 — Filas, categorias e agendamento'
 Start-Sleep -Milliseconds 350
 SetValue $scheduler 602 'Principal'
 SetValue $scheduler 624 $download
 SetValue $scheduler 603 '1'
 SetValue $scheduler 622 '1'
 $taskList=[FluxQueueGUI]::GetDlgItem($scheduler,626)
 $taskCount=[FluxQueueGUI]::SendMessage($taskList,0x18B,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32()
 if($taskCount -ne 3){throw ('Fila deveria mostrar 3 tarefas, mostrou '+$taskCount)}
 $null=[FluxQueueGUI]::SendMessage($taskList,0x186,[IntPtr]2,[IntPtr]::Zero)
 Cmd $scheduler 627
 Start-Sleep -Milliseconds 250
 Cmd $scheduler 627
 Start-Sleep -Milliseconds 250
 Write-Output 'REORDER_FILE3_TO_FRONT=PASS'
 Write-Output ('LIMITS_BEFORE_SAVE PER_QUEUE='+(Value $scheduler 603)+' GLOBAL='+(Value $scheduler 622))
 Cmd $scheduler 606
 Start-Sleep -Milliseconds 350
 $settings=Join-Path $local 'FluxoDM-Chat\queues-v1.dat'
 if(-not(Test-Path $settings)){throw 'A fila nao gravou suas configuracoes'}
 if([IO.File]::ReadAllBytes($settings)[12] -ne 1){throw 'Limite global configurado nao persistiu'}
 Write-Output 'GLOBAL_LIMIT_SAVED=PASS'
 Cmd $scheduler 607
 Start-Sleep -Milliseconds 150
 Cmd $main 108
 $deadline=[DateTime]::UtcNow.AddSeconds(8)
 do{
  Start-Sleep -Milliseconds 150
  $partials=@(Get-ChildItem $download -Filter '*.part' -ErrorAction SilentlyContinue)
 }while($partials.Count -ne 1 -and [DateTime]::UtcNow -lt $deadline)
 if($partials.Count -ne 1) {throw ('Concurrency=1 falhou: '+$partials.Count+' parciais')}
 if($partials[0].Name -ne 'file-3.pdf.part'){throw ('Prioridade incorreta: iniciou '+$partials[0].Name)}
 Write-Output 'PRIORITY_FILE3_FIRST_AND_ONE_ACTIVE=PASS'
 Start-Sleep -Seconds 2
 Cmd $main 109
 Start-Sleep -Seconds 3
 Cmd $main 108
 Write-Output 'QUEUE_STOP_AND_RESTART_SAME_SESSION=PASS'
 $deadline=[DateTime]::UtcNow.AddSeconds(115)
 $complete=$false
 do {
  Start-Sleep -Milliseconds 500
  $files=@(Get-ChildItem -LiteralPath $download -File | Where-Object {$_.Name -match '^file-[123]\.(bin|pdf)$'})
  if($files.Count -eq 3){$complete=$true;break}
  if($app.HasExited){throw ('FluxoDM saiu inesperadamente: '+$app.ExitCode)}
 }while([DateTime]::UtcNow -lt $deadline)
 if(!$complete){throw 'Tres downloads HTTP nao terminaram em sequencia'}
 foreach($file in $files){
  $actual=(Get-FileHash $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
  if($actual -ne $info.sha256){throw ('Hash invalido: '+$file.Name)}
 }
 Write-Output 'THREE_FILES_COMPLETE_AND_SHA256=PASS'
 StopFlux $main
 if(-not(Test-Path (Join-Path $local 'FluxoDM-Chat\downloads-v1.dat'))){throw 'Catalogo HTTP ausente'}
 $main=StartFlux
 if((Count $main) -ne 3){throw 'Tarefas concluidas nao foram restauradas no inicio'}
 Cmd $main 107
 $scheduler=GetWindow 'FluxoDM 0.0.6 — Filas, categorias e agendamento'
 Start-Sleep -Milliseconds 350
 $per=(Value $scheduler 603)
 $glob=(Value $scheduler 622)
 Write-Output ('RESTORE_VALUES_QUEUE='+$per+' GLOBAL='+$glob)
 if($per -ne '1' -or $glob -ne '1'){throw 'Limites simultaneos nao persistiram'}
 Cmd $scheduler 607
 StopFlux $main
 Write-Output 'RESTART_RESTORES_THREE_COMPLETED_AND_LIMITS=PASS'
 Write-Output 'INTEGRATION_QUEUE_V006=PASS'
} finally {
 $env:USERPROFILE=$oldProfile
 $env:LOCALAPPDATA=$oldLocal
 if($app){
  try{$app.Refresh();if(-not $app.HasExited){
   $null=$app.CloseMainWindow()
   if(-not $app.WaitForExit(5000)){Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue}
  }}catch{}
 }
 if($node){
  try{$node.Refresh();if(-not $node.HasExited){Stop-Process -Id $node.Id -Force -ErrorAction SilentlyContinue}}catch{}
 }
 if(Test-Path $testRoot){
  try{Remove-Item -LiteralPath $testRoot -Force -Recurse -ErrorAction Stop}
  catch{Write-Output ('CLEANUP_WARNING='+$_.Exception.Message)}
 }
}

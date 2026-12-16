# v0.0.9 - Win32 UI E2E: parallel .torrent+magnet, pause/shutdown/restore/resume.
$ErrorActionPreference='Stop'
$root='C:\Users\AndreLL\Documents\FluxoDM-Chat'
$exe=Join-Path $root 'target\release-v012\release\fluxodm.exe'
$fixture=Join-Path $root 'target\torrent-fixture-v012-final'
$source=Join-Path $fixture 'fixture.torrent'
$magnet=(Get-Content (Join-Path $fixture 'magnet.txt') -Raw -Encoding UTF8).Trim()
if(-not(Test-Path $exe)){throw 'Build 0.0.9 ausente'}
if(-not(Test-Path $source)){throw 'Fixture .torrent ausente'}
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'FluxoDM aberto; teste nao deve tocar instancia pessoal.'}
$box=Join-Path $root ('target\torrent-gui-v012-'+[Guid]::NewGuid().ToString('N'))
$profile=Join-Path $box 'profile'
$local=Join-Path $box 'local'
$downloads=Join-Path $profile 'Downloads'
[IO.Directory]::CreateDirectory($downloads)|Out-Null
[IO.Directory]::CreateDirectory($local)|Out-Null
$outA=Join-Path $downloads 'Torrents\torrent-alpha'
$outB=Join-Path $downloads 'Torrents\torrent-beta'
$oldProfile=$env:USERPROFILE
$oldLocal=$env:LOCALAPPDATA
$oldLoop=$env:FLUXODM_LOOPBACK_ONLY
$app=$null
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class FluxTorrentUiTest {
 [StructLayout(LayoutKind.Sequential)]
 public struct RECT {public int left,top,right,bottom;}
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr h);
 [DllImport("user32.dll",EntryPoint="SendMessageW")] public static extern IntPtr Msg(IntPtr h,uint m,IntPtr wp,IntPtr lp);
 [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr SetText(IntPtr h,uint m,IntPtr wp,string text);
 [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr ReadText(IntPtr h,uint m,IntPtr wp,StringBuilder text);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr wp,IntPtr lp);
}
'@
function WaitWindow([string]$name,[int]$seconds=15){
 $deadline=[DateTime]::UtcNow.AddSeconds($seconds)
 do {
  $win=[FluxTorrentUiTest]::FindWindowW('FluxoDM.Native',$name)
  if($win -ne [IntPtr]::Zero){return $win}
  Start-Sleep -Milliseconds 125
 }while([DateTime]::UtcNow -lt $deadline)
 throw "Janela nao encontrada: $name"
}
function WaitConfirm(){
 $title='Confirmar exclus'+[char]0x00e3+'o '+[char]0x2014+' FluxoDM'
 $deadline=[DateTime]::UtcNow.AddSeconds(10)
 do{
  $dialog=[FluxTorrentUiTest]::FindWindowW('#32770',$title)
  if($dialog -ne [IntPtr]::Zero){return $dialog}
  Start-Sleep -Milliseconds 100
 }while([DateTime]::UtcNow -lt $deadline)
 throw 'Janela de confirmacao de exclusao torrent ausente'
}
function TextOf([IntPtr]$h){
 $buf=New-Object Text.StringBuilder 8192
 [void][FluxTorrentUiTest]::ReadText($h,0xD,[IntPtr]8192,$buf)
 return $buf.ToString()
}
function SetField([IntPtr]$win,[int]$id,[string]$value){
 $ctl=[FluxTorrentUiTest]::GetDlgItem($win,$id)
 if($ctl -eq [IntPtr]::Zero){throw "Campo $id ausente"}
 [void][FluxTorrentUiTest]::SetText($ctl,0xC,[IntPtr]::Zero,$value)
 if((TextOf $ctl) -ne $value){throw "Falha ao escrever campo $id"}
}
function Cmd([IntPtr]$win,[int]$id){
 if(-not[FluxTorrentUiTest]::PostMessage($win,0x111,[IntPtr]$id,[IntPtr]::Zero)){throw "Falha no comando $id"}
}
function ListCount([IntPtr]$main){
 $list=[FluxTorrentUiTest]::GetDlgItem($main,12)
 return [FluxTorrentUiTest]::Msg($list,0x1004,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32()
}
function WaitCount([IntPtr]$main,[int]$count){
 $end=[DateTime]::UtcNow.AddSeconds(15)
 do{
  if((ListCount $main) -eq $count){return}
  Start-Sleep -Milliseconds 140
 }while([DateTime]::UtcNow -lt $end)
 throw "Esperava $count tarefas na lista; atual: $(ListCount $main)"
}
function SelectRow([IntPtr]$main,[int]$row){
 $list=[FluxTorrentUiTest]::GetDlgItem($main,12)
 # Avoid cross-process memory pointers. Hit-test ListView by simulated mouse events only.
 foreach($height in @(20,22,24,25,27,30,32)){
  foreach($header in @(0,8,16,23,27,31,38)){
   $y=[int]($header+$row*$height+$height/2)
   $x=38
   $xy=[IntPtr](($x -band 0xffff) -bor (($y -band 0xffff) -shl 16))
   [void][FluxTorrentUiTest]::PostMessage($list,0x201,[IntPtr]1,$xy)
   [void][FluxTorrentUiTest]::PostMessage($list,0x202,[IntPtr]0,$xy)
   Start-Sleep -Milliseconds 30
   $selected=[FluxTorrentUiTest]::Msg($list,0x100c,[IntPtr](-1),[IntPtr]2).ToInt32()
   if($selected -eq $row){Start-Sleep -Milliseconds 200;return}
  }
 }
 throw "Falha ao selecionar linha ${row} por clique simulado"
}
function WaitPrepared([IntPtr]$dlg){
 $end=[DateTime]::UtcNow.AddSeconds(80)
 do {
  $ctl=[FluxTorrentUiTest]::GetDlgItem($dlg,714)
  if([FluxTorrentUiTest]::IsWindowEnabled($ctl)){return}
  $text=TextOf ([FluxTorrentUiTest]::GetDlgItem($dlg,718))
  if($text -match 'falha|erro|invalid|impossivel|tempo esgotado'){throw "Erro na preparacao: $text"}
  Start-Sleep -Milliseconds 180
 }while([DateTime]::UtcNow -lt $end)
 throw "Torrent nao foi preparado: $(TextOf ([FluxTorrentUiTest]::GetDlgItem($dlg,718)))"
}
function StartTask([IntPtr]$dlg,[string]$origin,[string]$output){
 SetField $dlg 701 $origin
 SetField $dlg 703 $output
 Cmd $dlg 704
 WaitPrepared $dlg
 SetField $dlg 710 '128'
 SetField $dlg 712 '256'
 Cmd $dlg 714
 Start-Sleep -Milliseconds 280
}
function OpenApp(){
 $env:USERPROFILE=$profile
 $env:LOCALAPPDATA=$local
 $env:FLUXODM_LOOPBACK_ONLY='1'
 try{$script:app=Start-Process -FilePath $exe -PassThru}
 finally{$env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal;$env:FLUXODM_LOOPBACK_ONLY=$oldLoop}
 return (WaitWindow 'Flux Download Manager v0.1.2')
}
function CloseApp([IntPtr]$main){
 Cmd $main 199
 if(-not $script:app.WaitForExit(24000)){throw 'FluxoDM nao encerrou; nao forcar encerramento do teste'}
}
function CompleteOutputs([int]$seconds=100){
 # librqbit holds open handles while seeding/paused; Windows refuses external Get-FileHash until app closes.
 # Check each torrent's independently committed state; verify SHA-256 only after normal shutdown.
 $end=[DateTime]::UtcNow.AddSeconds($seconds)
 do{
  if(Test-Path $catalog){
   try {
    $bytes=[IO.File]::ReadAllBytes($catalog)
    if($bytes.Length -gt 44){
     $text=[Text.Encoding]::UTF8.GetString($bytes,44,$bytes.Length-44)
     $entries=$text | ConvertFrom-Json
     if($entries.Count -eq 2 -and @($entries|Where-Object { $_.status -eq 'complete' -and $_.progress -eq 2097152 }).Count -eq 2){return}
    }
   } catch {}
  }
  Start-Sleep -Milliseconds 900
 }while([DateTime]::UtcNow -lt $end)
 throw 'Torrents nao atingiram estado completo no historico persistido'
}
function VerifyHashes(){
 foreach($directory in @($outA,$outB)){
  foreach($item in @(@{name='primeiro.bin';offset=0},@{name='segundo.bin';offset=7})){
   $dest=Join-Path $directory $item.name
   if(-not(Test-Path $dest)){throw "Arquivo ausente: $dest"}
   $expected=New-Object byte[] 1048576
   for($i=0;$i -lt $expected.Length;$i++){$expected[$i]=[byte](($i+$item.offset)%251)}
   $hasher=[Security.Cryptography.SHA256]::Create()
   try{$expectedHash=[Convert]::ToBase64String($hasher.ComputeHash($expected))}
   finally{$hasher.Dispose()}
   $actualBytes=[IO.File]::ReadAllBytes($dest)
   $hasher=[Security.Cryptography.SHA256]::Create()
   try{$actualHash=[Convert]::ToBase64String($hasher.ComputeHash($actualBytes))}
   finally{$hasher.Dispose()}
   if($actualHash -ne $expectedHash){throw "SHA256 incorreto: $dest"}
  }
 }
}
try{
 $main=OpenApp
 Cmd $main 150
 $dialog=WaitWindow 'FluxoDM 0.1.2 - Torrent / Magnet'
 StartTask $dialog $source $outA
 WaitCount $main 1
 Write-Output 'TORRENT_GUI_FIRST_LISTED=PASS'
 Cmd $dialog 705
 Start-Sleep -Milliseconds 100
 StartTask $dialog $magnet $outB
 WaitCount $main 2
 Write-Output 'TORRENT_GUI_TWO_PARALLEL_LISTED=PASS'
 Start-Sleep -Seconds 3
 if(-not(Test-Path (Join-Path $outA '.fluxodm-torrent-v009')) -or -not(Test-Path (Join-Path $outB '.fluxodm-torrent-v009'))){throw 'Nao foram criados dois marcadores de sessao'}
 Write-Output 'TWO_INDEPENDENT_TORRENT_FOLDERS=PASS'
 SelectRow $main 0
 Cmd $main 102
 Start-Sleep -Milliseconds 500
 CloseApp $main
 $catalog=Join-Path (Join-Path $local 'FluxoDM-Chat') 'torrents-v1.dat'
 if(-not(Test-Path $catalog)){throw 'Historico torrents-v1.dat nao foi salvo'}
 Write-Output 'TORRENT_GUI_SHUTDOWN_SAVES_HISTORY=PASS'
 $main=OpenApp
 WaitCount $main 2
 Write-Output 'TORRENT_GUI_RESTART_RESTORES_TWO=PASS'
 SelectRow $main 0
 Cmd $main 101
 Start-Sleep -Milliseconds 450
 $dialog=WaitWindow 'FluxoDM 0.1.2 - Torrent / Magnet'
 if((TextOf ([FluxTorrentUiTest]::GetDlgItem($dialog,701))) -ne $source){throw 'Primeiro torrent nao foi selecionado no restore'}
 SelectRow $main 1
 Cmd $main 101
 Start-Sleep -Milliseconds 500
 if((TextOf ([FluxTorrentUiTest]::GetDlgItem($dialog,701))) -ne $magnet){throw 'Magnet nao foi selecionado no restore'}
 Write-Output 'TWO_TORRENTS_RESTARTED_INDEPENDENTLY=PASS'
 CompleteOutputs 100
 Write-Output 'TORRENT_GUI_TWO_REPORTED_COMPLETE=PASS'
 CloseApp $main
 VerifyHashes
 Write-Output 'TORRENT_GUI_TWO_COMPLETED_SHA256=PASS'
 $main=OpenApp
 WaitCount $main 2
 Write-Output 'TORRENT_GUI_COMPLETED_HISTORY_PERSISTS=PASS'
 SelectRow $main 0
 Cmd $main 104
 $confirmation=WaitConfirm
 Cmd $confirmation 7
 Start-Sleep -Milliseconds 230
 if((ListCount $main) -ne 2){throw 'Cancelamento da exclusao removeu torrent inesperadamente'}
 Write-Output 'TORRENT_DELETE_NO_PRESERVES_ENTRY=PASS'
 Cmd $main 104
 $confirmation=WaitConfirm
 Cmd $confirmation 6
 WaitCount $main 1
 foreach($name in @('primeiro.bin','segundo.bin')){
  if(-not(Test-Path (Join-Path $outA $name))){throw 'Excluir registro apagou arquivo real de torrent'}
 }
 Write-Output 'TORRENT_DELETE_YES_REMOVES_ONLY_ENTRY=PASS'
 CloseApp $main
 $main=OpenApp
 WaitCount $main 1
 Write-Output 'TORRENT_DELETE_PERSISTS_AFTER_RESTART=PASS'
 CloseApp $main
 Write-Output "TORRENT_GUI_END_TO_END_V010=PASS sandbox=$box"
}finally{
 $env:USERPROFILE=$oldProfile
 $env:LOCALAPPDATA=$oldLocal
 $env:FLUXODM_LOOPBACK_ONLY=$oldLoop
 if($app -and -not $app.HasExited){[void]$app.CloseMainWindow();if(-not $app.WaitForExit(20000)){Write-Warning 'Instancia de teste ainda ativa; sandbox preservado.'}}
}

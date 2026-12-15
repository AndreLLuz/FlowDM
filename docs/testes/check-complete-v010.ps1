$ErrorActionPreference='Stop'
$root='C:\Users\AndreLL\Documents\FluxoDM-Chat'
$exe=Join-Path $root 'target\release-v010\release\fluxodm.exe'
$serverScript=Join-Path $root 'docs\testes\http-range-v006.cjs'
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'FluxoDM aberto; teste isolado nao interfere'}
$box=Join-Path $root ('target\complete-v010-'+[guid]::NewGuid().ToString('N'))
$local=Join-Path $box 'Local'
$profile=Join-Path $box 'Profile'
$down=Join-Path $profile 'Downloads'
[void][IO.Directory]::CreateDirectory($local)
[void][IO.Directory]::CreateDirectory($down)
$out=Join-Path $down 'file-3.pdf'
$oldP=$env:USERPROFILE
$oldL=$env:LOCALAPPDATA
$server=$null;$app=$null
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class FdmComplete010 {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls,string name);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr hwnd,int id);
 [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr hwnd);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp);
 [DllImport("user32.dll",EntryPoint="SendMessageW")] public static extern IntPtr SendMessage(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp);
 [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr Text(IntPtr hwnd,uint msg,IntPtr wp,StringBuilder buf);
}
'@
function Win([string]$name,[int]$max=10){
 $until=[DateTime]::UtcNow.AddSeconds($max)
 do{
  $h=[FdmComplete010]::FindWindowW('FluxoDM.Native',$name)
  if($h -ne [IntPtr]::Zero){return $h}
  Start-Sleep -Milliseconds 120
 }while([DateTime]::UtcNow -lt $until)
 throw "Janela nao encontrada: $name"
}
function GetText([IntPtr]$win,[int]$id){
 $buf=New-Object Text.StringBuilder 8192
 [void][FdmComplete010]::Text([FdmComplete010]::GetDlgItem($win,$id),0xd,[IntPtr]8192,$buf)
 return $buf.ToString()
}
function Cmd([IntPtr]$h,[int]$id){
 if(-not[FdmComplete010]::PostMessage($h,0x111,[IntPtr]$id,[IntPtr]::Zero)){throw "Falha ao solicitar comando $id"}
}
function Launch([string[]]$extra=@()){
 $env:USERPROFILE=$profile;$env:LOCALAPPDATA=$local
 try{
  if($extra.Count){$script:app=Start-Process -FilePath $exe -ArgumentList $extra -PassThru}
  else{$script:app=Start-Process -FilePath $exe -PassThru}
 }finally{$env:USERPROFILE=$oldP;$env:LOCALAPPDATA=$oldL}
 return Win 'FluxoDM v0.1.0 - Downloads'
}
function StopApp([IntPtr]$h){
 Cmd $h 199
 if(-not $app.WaitForExit(30000)){throw 'FluxoDM de teste nao fechou normalmente'}
}
try{
 $log=Join-Path $box 'http.log'
 $errorLog=Join-Path $box 'http-err.log'
 $env:FLUXODM_TEST_DELAY_MS='3'
 try{$server=Start-Process -FilePath 'node.exe' -ArgumentList ('"'+$serverScript+'"') -PassThru -RedirectStandardOutput $log -RedirectStandardError $errorLog}
 finally{Remove-Item Env:\FLUXODM_TEST_DELAY_MS -ErrorAction SilentlyContinue}
 $info=$null
 for($i=0;$i -lt 100 -and -not $info;$i++){
  Start-Sleep -Milliseconds 110
  if(Test-Path $log){$line=Get-Content $log -TotalCount 1 -ErrorAction SilentlyContinue;if($line){try{$info=$line|ConvertFrom-Json}catch{}}}
 }
 if(-not $info){throw 'Servidor de download localhost nao iniciou'}
 $url='http://127.0.0.1:'+$info.port+'/file-3.pdf'
 $main=Launch @('--url',$url,'--output',$out)
 $confirm=Win ('Informa'+[char]0x00e7+[char]0x00e3+'o do arquivo de download')
 if((GetText $confirm 301) -ne $url -or (GetText $confirm 306) -ne $out){throw 'Origem ou destino nao correspondem'}
 $combo=[FdmComplete010]::GetDlgItem($confirm,316)
 if($combo -eq [IntPtr]::Zero){throw 'Campo de conexoes HTTP ausente'}
 [void][FdmComplete010]::SendMessage($combo,0x14e,[IntPtr]2,[IntPtr]::Zero)
 if([FdmComplete010]::SendMessage($combo,0x147,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32() -ne 2){throw '4 conexoes nao foram selecionadas'}
 Cmd $confirm 312
 $complete=Win 'Download completo' 75
 if(-not(Test-Path $out)){throw 'Download concluido nao existe'}
 $hash=(Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash.ToLowerInvariant()
 if($hash -ne $info.sha256.ToLowerInvariant()){throw "SHA256 incorreto: $hash"}
 Write-Output 'HTTP_REAL_DOWNLOAD_4_CONNECTIONS_SHA256=PASS'
 for($id=410;$id -le 412;$id++){
  $ctl=[FdmComplete010]::GetDlgItem($complete,$id)
  if($ctl -eq [IntPtr]::Zero -or -not[FdmComplete010]::IsWindowEnabled($ctl)){throw "Botao do download completo ID $id desabilitado"}
 }
 if((GetText $complete 404) -ne $out){throw 'Destino do download na janela incorreto'}
 Write-Output 'COMPLETE_OPEN_OPENAS_FOLDER_ENABLED=PASS'
 Cmd $complete 413
 StopApp $main
 $main=Launch
 $list=[FdmComplete010]::GetDlgItem($main,12)
 $count=[FdmComplete010]::SendMessage($list,0x1004,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32()
 if($count -ne 1){throw "Historico nao restaurou arquivo concluido: $count"}
 Cmd $main 120
 $complete=Win 'Download completo'
 for($id=410;$id -le 412;$id++){
  if(-not[FdmComplete010]::IsWindowEnabled([FdmComplete010]::GetDlgItem($complete,$id))){throw "Botao $id desabilitado apos restauracao"}
 }
 Write-Output 'COMPLETION_BUTTONS_ENABLED_AFTER_RESTART=PASS'
 Cmd $complete 413
 StopApp $main
 [IO.File]::Delete($out)
 $main=Launch
 $list=[FdmComplete010]::GetDlgItem($main,12)
 if([FdmComplete010]::SendMessage($list,0x1004,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32() -ne 1){
  throw 'Historico do arquivo ausente foi perdido'
 }
 if(-not(Test-Path $out)){
  Write-Output 'MISSING_DOWNLOADED_FILE_RESTORED_AS_ERROR=PASS'
 }
 # An absent completed file is downgraded to Error on restoration.
 # The success dialog must never claim completion for an absent file.
 if([FdmComplete010]::FindWindowW('FluxoDM.Native','Download completo') -ne [IntPtr]::Zero){
  throw 'Arquivo ausente ainda exibiu janela de sucesso'
 }
 StopApp $main
 Write-Output ('COMPLETE_DIALOG_V010_END_TO_END=PASS sandbox='+$box)
}finally{
 $env:USERPROFILE=$oldP;$env:LOCALAPPDATA=$oldL
 if($app -and -not $app.HasExited){[void]$app.CloseMainWindow();if(-not $app.WaitForExit(15000)){Write-Warning 'App de teste ficou aberto'}}
 if($server -and -not $server.HasExited){Stop-Process -Id $server.Id -ErrorAction SilentlyContinue}
}

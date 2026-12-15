$ErrorActionPreference='Stop'
$root='C:\Users\AndreLL\Documents\FluxoDM-Chat'
$exe=Join-Path $root 'target\release-v010\release\fluxodm.exe'
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'FluxoDM em execucao; teste nao interfere com usuario'}
$box=Join-Path $root ('target\options-v010-'+[guid]::NewGuid().ToString('N'))
$local=Join-Path $box 'LocalAppData'
$profile=Join-Path $box 'Profile'
$downloads=Join-Path $profile 'Downloads'
[void][IO.Directory]::CreateDirectory($local)
[void][IO.Directory]::CreateDirectory($downloads)
$settings=Join-Path $local 'FluxoDM-Chat\options-v1.dat'
$oldProfile=$env:USERPROFILE
$oldLocal=$env:LOCALAPPDATA
$app=$null
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class Fdm010 {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll",EntryPoint="SendMessageW")] public static extern IntPtr Msg(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr Text(IntPtr h,uint m,IntPtr w,StringBuilder s);
 [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr h);
}
'@
function WaitWindow([string]$title,[int]$seconds=14){
 $limit=[DateTime]::UtcNow.AddSeconds($seconds)
 do{
  $h=[Fdm010]::FindWindowW('FluxoDM.Native',$title)
  if($h -ne [IntPtr]::Zero){return $h}
  Start-Sleep -Milliseconds 120
 }while([DateTime]::UtcNow -lt $limit)
 throw "Janela ausente: $title"
}
function SendCmd([IntPtr]$win,[int]$id){
 if(-not[Fdm010]::PostMessage($win,0x111,[IntPtr]$id,[IntPtr]::Zero)){throw "WM_COMMAND falhou: $id"}
}
function Selection([IntPtr]$win,[int]$id){
 return [Fdm010]::Msg([Fdm010]::GetDlgItem($win,$id),0x147,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32()
}
function SetSelection([IntPtr]$win,[int]$id,[int]$n){
 [void][Fdm010]::Msg([Fdm010]::GetDlgItem($win,$id),0x14e,[IntPtr]$n,[IntPtr]::Zero)
 if((Selection $win $id) -ne $n){throw "Combo $id nao selecionou $n"}
}
function ReadSettings(){
 if(-not(Test-Path $settings)){throw 'Arquivo de configuracoes ausente'}
 $data=[IO.File]::ReadAllBytes($settings)
 if($data.Length -le 44){throw 'Configuracoes truncadas'}
 return ([Text.Encoding]::UTF8.GetString($data,44,$data.Length-44)|ConvertFrom-Json)
}
function OpenApp([string[]]$extra=@()){
 $env:USERPROFILE=$profile
 $env:LOCALAPPDATA=$local
 try{
  if($extra.Count){$script:app=Start-Process -FilePath $exe -ArgumentList $extra -PassThru}
  else{$script:app=Start-Process -FilePath $exe -PassThru}
 }finally{$env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal}
 return WaitWindow 'FluxoDM v0.1.0 - Downloads'
}
function CloseApp([IntPtr]$win){
 SendCmd $win 199
 if(-not $app.WaitForExit(22000)){throw 'FluxoDM nao encerrou normalmente'}
}
try{
 $main=OpenApp
 SendCmd $main 106
 $options=WaitWindow 'Configuracoes do FluxoDM - Avancado'
 if((Selection $options 531) -ne 3){throw 'Padrao deve ser 8 conexoes'}
 Write-Output 'DEFAULT_EIGHT_CONNECTIONS=PASS'
 SetSelection $options 531 0
 SendCmd $options 536
 Start-Sleep -Milliseconds 180
 if(Test-Path $settings){throw 'Cancelar opcoes escreveu configuracoes'}
 Write-Output 'OPTIONS_CANCEL_NO_SIDE_EFFECT=PASS'
 SendCmd $main 106
 $options=WaitWindow 'Configuracoes do FluxoDM - Avancado'
 SetSelection $options 531 1
 SendCmd $options 535
 Start-Sleep -Milliseconds 240
 $config=ReadSettings
 if($config.connections -ne 2 -or -not $config.show_complete -or -not $config.dark -or -not $config.remember_path){throw 'Preferencias gravadas incorretamente'}
 Write-Output 'OPTIONS_SAVE_ATOMIC=PASS'
 CloseApp $main
 $main=OpenApp
 SendCmd $main 106
 $options=WaitWindow 'Configuracoes do FluxoDM - Avancado'
 if((Selection $options 531) -ne 1){throw 'Numero de conexoes nao foi restaurado'}
 Write-Output 'OPTIONS_PERSIST_ACROSS_RESTART=PASS'
 SendCmd $options 536
 CloseApp $main
 Write-Output ('OPTIONS_V010_END_TO_END=PASS sandbox='+$box)
}finally{
 $env:USERPROFILE=$oldProfile
 $env:LOCALAPPDATA=$oldLocal
 if($app -and -not $app.HasExited){[void]$app.CloseMainWindow(); if(-not $app.WaitForExit(15000)){Write-Warning 'Instancia de teste ainda aberta no sandbox'}}
}

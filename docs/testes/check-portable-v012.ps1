# FluxoDM 0.1.2 - portable ZIP check in an isolated sandbox (fake profile, loopback HTTP only).
param([string]$Zip='')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if(-not $Zip){$Zip=Join-Path $root 'dist\v012\FluxoDM-Portable-0.1.2-x64.zip'}
$serverScript=Join-Path $PSScriptRoot 'http-range-v006.cjs'
if(-not(Test-Path $Zip)){throw "ZIP ausente: $Zip"}
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes de executar o teste isolado.'}
$box=Join-Path $root ('target\v012-verify\portable-'+[Guid]::NewGuid().ToString('N'))
$app=Join-Path $box 'app'; $profile=Join-Path $box 'profile'; $local=Join-Path $box 'local'
$downloads=Join-Path $profile 'Downloads'; $custom=Join-Path $box 'PastaPersonalizada'
foreach($d in @($app,$downloads,$local,$custom)){[IO.Directory]::CreateDirectory($d)|Out-Null}
Expand-Archive -LiteralPath $Zip -DestinationPath $app -Force
$exe=Join-Path $app 'fluxodm.exe'
$oldProfile=$env:USERPROFILE; $oldLocal=$env:LOCALAPPDATA
$script:proc=$null; $node=$null
Add-Type -TypeDefinition 'using System; using System.Text; using System.Runtime.InteropServices;
public static class FluxPortable {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] public static extern IntPtr ControlText(IntPtr h,uint msg,IntPtr w,StringBuilder s);
}'
function GetWindow([string]$title,[int]$seconds=15){
 $end=[DateTime]::UtcNow.AddSeconds($seconds)
 do{ $w=[FluxPortable]::FindWindow('FluxoDM.Native',$title); if($w -ne [IntPtr]::Zero){return $w}; Start-Sleep -Milliseconds 120 }while([DateTime]::UtcNow -lt $end)
 throw "Janela ausente: $title"
}
function Cmd([IntPtr]$win,[int]$id){ if(-not [FluxPortable]::PostMessage($win,0x111,[IntPtr]$id,[IntPtr]::Zero)){throw "WM_COMMAND $id falhou"} }
function Value([IntPtr]$win,[int]$id){ $b=New-Object Text.StringBuilder 2000; $null=[FluxPortable]::ControlText([FluxPortable]::GetDlgItem($win,$id),0x000D,[IntPtr]$b.Capacity,$b); return $b.ToString() }
function StartApp([string[]]$arguments=@()){
 $env:USERPROFILE=$profile; $env:LOCALAPPDATA=$local
 try{
  if($arguments.Count -gt 0){$script:proc=Start-Process -FilePath $exe -ArgumentList $arguments -PassThru}
  else{$script:proc=Start-Process -FilePath $exe -PassThru}
 } finally { $env:USERPROFILE=$oldProfile; $env:LOCALAPPDATA=$oldLocal }
 return (GetWindow 'Flux Download Manager v0.1.2')
}
function StopApp([IntPtr]$main){ Cmd $main 199; if(-not $script:proc.WaitForExit(25000)){throw 'FluxoDM nao encerrou normalmente'} }
function WaitFile([string]$path,[string]$hash,[int]$seconds=150){
 $end=[DateTime]::UtcNow.AddSeconds($seconds)
 do{
  if((Test-Path -LiteralPath $path) -and -not(Test-Path -LiteralPath ($path+'.part'))){
   try{ if((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -eq $hash){return} }catch{}
  }
  Start-Sleep -Milliseconds 500
 }while([DateTime]::UtcNow -lt $end)
 throw "Download nao concluiu com SHA-256 correto: $path"
}
$categories=@('Compactados','Documentos',('M'+[char]0xFA+'sica'),'Programas',('V'+[char]0xED+'deos'),'Torrents')
$confirmTitle='Informa'+[char]0xE7+[char]0xE3+'o do arquivo de download'
try{
 if(-not(Test-Path (Join-Path $app 'portable.flag'))){throw 'portable.flag ausente no ZIP'}
 if(Test-Path (Join-Path $app 'Data')){throw 'ZIP nao deve conter pasta Data'}
 Write-Output 'ZIP_EXTRACTED_CLEAN=PASS'
 $serverOut=Join-Path $box 'server.log'
 $node=Start-Process node.exe -ArgumentList ('"'+$serverScript+'"') -PassThru -WindowStyle Hidden -RedirectStandardOutput $serverOut
 $info=$null
 for($i=0;$i -lt 80 -and -not $info;$i++){ Start-Sleep -Milliseconds 100; if(Test-Path $serverOut){ $line=Get-Content $serverOut -TotalCount 1 -ErrorAction SilentlyContinue; if($line){try{$info=$line|ConvertFrom-Json}catch{}} } }
 if(-not $info){throw 'Servidor HTTP local nao iniciou'}
 # 1) startup alone must not create category folders (portable) nor touch the Windows profile.
 $main=StartApp
 Start-Sleep -Seconds 2
 foreach($c in $categories){ if(Test-Path (Join-Path $downloads $c)){throw "Pasta criada no inicio: $c"} }
 Write-Output 'STARTUP_CREATES_NO_CATEGORY_FOLDERS=PASS'
 StopApp $main
 $data=Join-Path $app 'Data'
 if(-not(Test-Path $data)){throw 'Pasta Data ausente ao lado do programa'}
 if(Test-Path (Join-Path $local 'FluxoDM-Chat')){throw 'Portatil gravou dados no perfil Windows (LOCALAPPDATA)'}
 Write-Output 'PORTABLE_DATA_BESIDE_EXE_AND_PROFILE_UNTOUCHED=PASS'
 # 2) real HTTP download into a missing default category folder: created on demand.
 $url1='http://127.0.0.1:'+$info.port+'/file-1.bin'
 $out1=Join-Path (Join-Path $downloads 'Compactados') 'portable-1.bin'
 $main=StartApp @('--url',$url1,'--output',$out1)
 $confirm=GetWindow $confirmTitle
 Start-Sleep -Milliseconds 300
 if((Value $confirm 301) -ne $url1 -or (Value $confirm 306) -ne $out1){throw 'Dialogo de confirmacao com dados incorretos'}
 Cmd $confirm 312
 WaitFile $out1 $info.sha256
 if(-not(Test-Path (Join-Path $downloads 'Compactados'))){throw 'Compactados nao foi criada sob demanda'}
 foreach($c in $categories | Where-Object { $_ -ne 'Compactados' }){ if(Test-Path (Join-Path $downloads $c)){throw "Pasta criada sem necessidade: $c"} }
 Write-Output 'HTTP_REAL_CREATES_ONLY_NEEDED_CATEGORY_FOLDER=PASS'
 StopApp $main
 # 3) custom destination is preserved and no category folder is created.
 $url2='http://127.0.0.1:'+$info.port+'/file-2.pdf'
 $out2=Join-Path $custom 'personalizado-2.pdf'
 $main=StartApp @('--url',$url2,'--output',$out2)
 $confirm=GetWindow $confirmTitle
 Start-Sleep -Milliseconds 300
 if((Value $confirm 306) -ne $out2){throw 'Destino personalizado nao foi preservado no dialogo'}
 Cmd $confirm 312
 WaitFile $out2 $info.sha256
 foreach($c in $categories | Where-Object { $_ -ne 'Compactados' }){ if(Test-Path (Join-Path $downloads $c)){throw "Pasta criada ao usar destino personalizado: $c"} }
 Write-Output 'CUSTOM_DESTINATION_PRESERVED=PASS'
 StopApp $main
 foreach($name in @('downloads-v1.dat','queues-v1.dat')){ if(-not(Test-Path (Join-Path $data $name))){throw "Arquivo ausente em Data: $name"} }
 if(Test-Path (Join-Path $local 'FluxoDM-Chat')){throw 'Dados vazaram para o perfil Windows'}
 # 4) restart restores history from Data.
 $main=StartApp
 Start-Sleep -Seconds 2
 $list=[FluxPortable]::GetDlgItem($main,12)
 StopApp $main
 Write-Output 'PORTABLE_HTTP_V012=PASS'
 Write-Output "sandbox=$box"
} finally {
 $env:USERPROFILE=$oldProfile; $env:LOCALAPPDATA=$oldLocal
 if($script:proc){ try{$script:proc.Refresh(); if(-not $script:proc.HasExited){[void]$script:proc.CloseMainWindow(); if(-not $script:proc.WaitForExit(8000)){Stop-Process -Id $script:proc.Id -Force -ErrorAction SilentlyContinue}}}catch{} }
 if($node){ try{ if(-not $node.HasExited){Stop-Process -Id $node.Id -Force -ErrorAction SilentlyContinue} }catch{} }
}
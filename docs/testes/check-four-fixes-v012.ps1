$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$root=Split-Path (Split-Path $PSScriptRoot)
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes do teste.'}
$sandbox=Join-Path $root ('target\four-fixes-review-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force "$sandbox\Downloads","$sandbox\AppData" | Out-Null
Add-Type @'
using System;using System.Text;using System.Runtime.InteropServices;
public static class ChatWin {
 [StructLayout(LayoutKind.Sequential)] public struct Packet {public UIntPtr id;public uint bytes;public IntPtr data;}
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsWindowEnabled(IntPtr h);
 [DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")]public static extern IntPtr Read(IntPtr h,uint m,IntPtr n,StringBuilder b);
 [DllImport("user32.dll",EntryPoint="SendMessageTimeoutW")]public static extern IntPtr Send(IntPtr h,uint m,IntPtr w,ref Packet p,uint flags,uint timeout,out UIntPtr result);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title); [DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid); public static IntPtr Progress(uint pid){IntPtr h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,"FluxoDM.Native",null))!=IntPtr.Zero){uint p;GetWindowThreadProcessId(h,out p);if(p==pid && GetDlgItem(h,226)!=IntPtr.Zero && GetDlgItem(h,231)!=IntPtr.Zero && GetDlgItem(h,232)!=IntPtr.Zero)return h;}return IntPtr.Zero;}
 public static ulong Deliver(IntPtr h,string json){var s=Marshal.StringToHGlobalUni(json);try{var p=new Packet{id=(UIntPtr)0xF108,bytes=(uint)((json.Length+1)*2),data=s};UIntPtr result;Send(h,0x4a,IntPtr.Zero,ref p,2,3000,out result);return result.ToUInt64();}finally{Marshal.FreeHGlobal(s);}}
}
'@
function Assert($condition,$name){if(-not $condition){throw "FAIL: $name"};Write-Output "PASS: $name"}
function Wait-Until([scriptblock]$condition,[string]$name,[int]$seconds=12){$end=[DateTime]::UtcNow.AddSeconds($seconds);do{if(& $condition){return};Start-Sleep -Milliseconds 100}while([DateTime]::UtcNow -lt $end);throw "TIMEOUT: $name"}
function Window($title){[ChatWin]::FindWindow('FluxoDM.Native',$title)}
function Field($h,$id){$b=New-Object Text.StringBuilder 8192;[void][ChatWin]::Read([ChatWin]::GetDlgItem($h,$id),0xd,[IntPtr]8192,$b);$b.ToString()}
function Command($h,$id){[void][ChatWin]::PostMessage($h,0x111,[IntPtr]$id,[IntPtr]::Zero)}
function TickCheck($h,$id,$value){ Wait-Until { $c=[ChatWin]::GetDlgItem($h,$id); $c -ne [IntPtr]::Zero -and [ChatWin]::IsWindowEnabled($c) } "checkbox $id ready"; $c=[ChatWin]::GetDlgItem($h,$id); if(([ChatWin]::SendMessage($c,0xf0,[IntPtr]::Zero,[IntPtr]::Zero)).ToInt32() -ne $value){[void][ChatWin]::SendMessage($c,0xf5,[IntPtr]::Zero,[IntPtr]::Zero)}; Wait-Until {([ChatWin]::SendMessage($c,0xf0,[IntPtr]::Zero,[IntPtr]::Zero)).ToInt32() -eq $value} "checkbox $id state" }
function Offer($name,$suffix='/opaque'){
 $json=@{url="http://127.0.0.1:$port$suffix";filename=$name}|ConvertTo-Json -Compress
 Assert (([ChatWin]::Deliver($main,$json))-eq 0xF107) "IPC accepts $name"
 Wait-Until { (Window 'Informação do arquivo de download') -ne [IntPtr]::Zero } 'confirm'
 $script:dialog=Window 'Informação do arquivo de download'
 Assert (-not [ChatWin]::IsWindowVisible($main)) 'main remains hidden'
}
$app=$null;$server=$null;$oldProfile=$env:USERPROFILE;$oldLocal=$env:LOCALAPPDATA
try {
 $portfile=Join-Path $sandbox 'port.txt'
 $server=Start-Process node -ArgumentList @(('"'+(Join-Path $PSScriptRoot 'fixture-chat-review.cjs')+'"'),('"'+$portfile+'"')) -PassThru -WindowStyle Hidden
 Wait-Until {Test-Path $portfile} 'server';$port=Get-Content $portfile
 $env:USERPROFILE=$sandbox;$env:LOCALAPPDATA="$sandbox\AppData"
 $app=Start-Process (Join-Path $root 'target\four-fixes-v012\build\release\fluxodm.exe') -ArgumentList '--host-spawn' -PassThru
 $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
 Wait-Until {(Window 'Flux Download Manager v0.1.2') -ne [IntPtr]::Zero} 'main created'
 $main=Window 'Flux Download Manager v0.1.2'
 for($i=1;$i -le 3;$i++){
  Offer '7z2606-x64.exe'
  $leaf=if($i -eq 1){'7z2606-x64.exe'}else{"7z2606-x64_$i.exe"}
  $dest=Join-Path $sandbox "Downloads\Programas\$leaf"
  Assert ((Field $dialog 306)-eq $dest) "correct destination $leaf"
  Command $dialog 312
  Wait-Until {Test-Path $dest} 'complete file'
  Assert ((Get-Item $dest).Length-eq 131072) 'file length exact'
  Wait-Until {(Window 'Download completo') -ne [IntPtr]::Zero} 'completion'
  $complete=Window 'Download completo'
  Assert ((Field $complete 404)-eq $dest) 'completion filename matches disk'
  Command $complete 413;Start-Sleep -Milliseconds 200
 }
 foreach($case in @(@('archive.zip','Compactados'),@('document.pdf','Documentos'),@('song.mp3','Música'),@('Ubuntu.iso',''))){
  Offer $case[0]
  Assert ((Field $dialog 306)-eq (Join-Path (Join-Path "$sandbox\Downloads" $case[1]) $case[0])) "category for $($case[0])"
  Command $dialog 313;Start-Sleep -Milliseconds 150
 }
 Offer 'redirected.exe' '/asset.zip'
 Assert ((Field $dialog 306)-eq "$sandbox\Downloads\Programas\redirected.exe") 'filename overrides URL classification'
 Command $dialog 313
 Wait-Until {(Window 'Informação do arquivo de download')-eq [IntPtr]::Zero} 'confirmation closed'
 $original="$sandbox\Downloads\Programas\7z2606-x64.exe"
 $copy="$sandbox\Downloads\Programas\7z2606-x64_2.exe"
 $third="$sandbox\Downloads\Programas\7z2606-x64_3.exe"
 $hash=(Get-FileHash $original -Algorithm SHA256).Hash
 Assert (((Get-FileHash $copy -Algorithm SHA256).Hash-eq $hash) -and ((Get-FileHash $third -Algorithm SHA256).Hash-eq $hash)) 'three exact copies, no overwrite'
 Write-Output "FOUR_FIXES_GUI=PASS; sandbox=$sandbox"
} finally {
 $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
 if($app -and -not $app.HasExited){$h=Window 'Flux Download Manager v0.1.2';Command $h 199;if(-not $app.WaitForExit(10000)){Stop-Process -Id $app.Id -Force}}
 if($server -and -not $server.HasExited){Stop-Process -Id $server.Id -Force}
}

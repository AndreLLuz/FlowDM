$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$root=Split-Path (Split-Path $PSScriptRoot)
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes do teste.'}
$sandbox=Join-Path $root ('target\chat-review-'+[guid]::NewGuid().ToString('N'))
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
 $app=Start-Process (Join-Path $root 'target\dpi-fix-v012\release\fluxodm.exe') -ArgumentList '--host-spawn' -PassThru
 $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
 Wait-Until {(Window 'Flux Download Manager v0.1.2') -ne [IntPtr]::Zero} 'main created'
 $main=Window 'Flux Download Manager v0.1.2'
 for($i=1;$i -le 3;$i++){
  Offer '7z2606-x64.exe' ('/opaque?case='+$i)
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
  Command $dialog 313;Wait-Until {(Window 'Cancelando um download') -ne [IntPtr]::Zero} 'cancel warning';$warning=Window 'Cancelando um download';Command $warning 1826;Wait-Until {(Window 'Informação do arquivo de download') -eq [IntPtr]::Zero} 'cancel dialog closed'
 }
 Command $main 104
 Wait-Until {(Window 'Confirmação') -ne [IntPtr]::Zero} 'delete confirmation'
 $del=Window 'Confirmação'
 TickCheck $del 1802 1;TickCheck $del 1801 1
 Assert (-not [ChatWin]::IsWindowEnabled([ChatWin]::GetDlgItem($del,1802))) 'disk deletion disables skip'
 Assert (([ChatWin]::SendMessage([ChatWin]::GetDlgItem($del,1802),0xf0,[IntPtr]::Zero,[IntPtr]::Zero)).ToInt32()-eq 0) 'disk deletion unchecks skip'
 Command $del 1804;Wait-Until {(Window 'Confirmação') -eq [IntPtr]::Zero} 'No dialog closed'
 Assert (Test-Path $dest) 'No preserves disk'
 Command $main 104;Wait-Until {(Window 'Confirmação') -ne [IntPtr]::Zero} 'delete again';$del=Window 'Confirmação'
 TickCheck $del 1801 1; Assert (([ChatWin]::SendMessage([ChatWin]::GetDlgItem($del,1801),0xf0,[IntPtr]::Zero,[IntPtr]::Zero)).ToInt32()-eq 1) 'disk checked before Yes'; Command $del 1803
 Wait-Until {-not(Test-Path $dest)} 'confirmed disk removal'
 Assert (Test-Path "$sandbox\Downloads\Programas\7z2606-x64.exe") 'original file preserved'; Assert (Test-Path "$sandbox\Downloads\Programas\7z2606-x64_2.exe") 'second file preserved'
 Offer 'slow.exe' '/slow'
 $slow=Field $dialog 306;Command $dialog 312
 Wait-Until {([ChatWin]::Progress([uint32]$app.Id))-ne [IntPtr]::Zero} 'progress'
 $progress=[ChatWin]::Progress([uint32]$app.Id)
 Wait-Until {(Field $progress 226)-eq 'Sim'} 'resume capability while running'
 Assert ((Field $progress 235)-eq '') 'technical strip text removed'
 Command $progress 231
 Start-Sleep -Milliseconds 700
 Assert (Test-Path ($slow+'.part')) 'pause preserves partial'
 $before=@(Get-Content ($portfile+'.requests')).Count
 Command $progress 231
 Wait-Until {Test-Path $slow} 'resumed final file' 60
 $ranges=@(Get-Content ($portfile+'.requests') | Select-Object -Skip $before | ForEach-Object {ConvertFrom-Json $_} | Where-Object {$_.url -eq '/slow' -and $_.start -gt 0})
 Assert ($ranges.Count -gt 0) 'resume requests nonzero offsets'
 Assert ((Get-Item $slow).Length -eq 4194304) 'resumed file exact length'
 $expected=New-Object byte[] 4194304; for($i=0;$i -lt $expected.Length;$i++){$expected[$i]=70}; $sha=[Security.Cryptography.SHA256]::Create(); $hash=[BitConverter]::ToString($sha.ComputeHash($expected)).Replace('-',''); Assert ((Get-FileHash $slow -Algorithm SHA256).Hash -eq $hash) 'resumed file SHA256 matches'
 $complete=Window 'Download completo'; if($complete -ne [IntPtr]::Zero){Command $complete 413}
 Offer 'cancel.exe' '/slow-cancel'
 $slow=Field $dialog 306;Command $dialog 312
 Wait-Until {([ChatWin]::Progress([uint32]$app.Id))-ne [IntPtr]::Zero} 'cancel progress'
 $progress=[ChatWin]::Progress([uint32]$app.Id)
 Wait-Until {Test-Path ($slow+'.part')} 'cancel partial created'
 Command $progress 232
 Wait-Until {-not(Test-Path ($slow+'.part'))} 'cancel removes partial'
 Assert (-not(Test-Path $slow)) 'cancel publishes no final file'
 Write-Output "CHAT_REVIEW_GUI=PASS; sandbox=$sandbox"
} finally {
 $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
 if($app -and -not $app.HasExited){$h=Window 'Flux Download Manager v0.1.2';Command $h 199;if(-not $app.WaitForExit(10000)){Stop-Process -Id $app.Id -Force}}
 if($server -and -not $server.HasExited){Stop-Process -Id $server.Id -Force}
}

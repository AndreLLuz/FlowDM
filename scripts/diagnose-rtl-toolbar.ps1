$root='C:\Users\AndreLL\Documents\FluxoDM-Chat';$exe=Join-Path $root 'target\i18n-work-v011\release\fluxodm.exe';$env:LOCALAPPDATA=Join-Path $root 'target\i18n-work-v011\visual-profile';$proc=Start-Process $exe -PassThru;Start-Sleep 2
Add-Type @"
using System;using System.Runtime.InteropServices;
public struct RR{public int Left,Top,Right,Bottom;}
public class DD{
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
 [DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out RR r);
 [DllImport("user32.dll")]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")]public static extern IntPtr GetWindowLongPtrW(IntPtr h,int i);
}
"@
$main=(Get-Process -Id $proc.Id).MainWindowHandle
[void][DD]::SendMessage($main,0x111,[IntPtr]::new(751),[IntPtr]::Zero);Start-Sleep -Milliseconds 400
$mr=New-Object RR;[void][DD]::GetWindowRect($main,[ref]$mr);Write-Output ("MAIN "+$mr.Left+','+$mr.Top+' '+$mr.Right+','+$mr.Bottom+' EX='+([DD]::GetWindowLongPtrW($main,-20).ToInt64().ToString('X')))
foreach($id in @(100,101,102,103,104,105,106,107,108,109,110,111,112,150)){
 $h=[DD]::GetDlgItem($main,$id);$r=New-Object RR
 if($h -ne [IntPtr]::Zero){[void][DD]::GetWindowRect($h,[ref]$r);$ex=[DD]::GetWindowLongPtrW($h,-20).ToInt64().ToString('X');Write-Output ("ID "+$id+" x="+($r.Left-$mr.Left)+" w="+($r.Right-$r.Left)+" ex="+$ex)}
}
$proc.CloseMainWindow()|Out-Null;Start-Sleep -Milliseconds 500;Get-Process -Id $proc.Id -ErrorAction SilentlyContinue|Stop-Process -Force

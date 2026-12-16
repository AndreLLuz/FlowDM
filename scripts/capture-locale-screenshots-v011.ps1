$ErrorActionPreference='Stop'
$root='C:\Users\AndreLL\Documents\FluxoDM-Chat'
$exe=Join-Path $root 'target\i18n-work-v011\release\fluxodm.exe'
$out=Join-Path $root 'target\i18n-work-v011\visual-review-37'
$profile=Join-Path $root 'target\i18n-work-v011\visual-profile-37'
if(-not (Test-Path $exe)){throw 'Release executable not found; build first.'}
if(Get-Process fluxodm -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $exe}){throw 'Close the isolated visual-review executable before starting.'}
New-Item -ItemType Directory -Force $out,$profile | Out-Null
$env:LOCALAPPDATA=$profile
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
public class VisualNative {
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpi);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] private static extern bool GetWindowRect(IntPtr h,out RECT r);
 public static int[] WindowRect(IntPtr h){RECT r;GetWindowRect(h,out r);return new int[]{r.Left,r.Top,r.Right,r.Bottom};}
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
 [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,uint msg,IntPtr wp,IntPtr lp);
}
"@
[void][VisualNative]::SetThreadDpiAwarenessContext([IntPtr]::new(-4))
$proc=Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru
try {
 $h=[IntPtr]::Zero
 for($i=0;$i -lt 60;$i++){
   Start-Sleep -Milliseconds 250
   $running=Get-Process fluxodm -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $exe -and $_.MainWindowHandle -ne [IntPtr]::Zero} | Select-Object -First 1
   if($running){$h=$running.MainWindowHandle;break}
 }
 if($h -eq [IntPtr]::Zero){throw 'FluxoDM main window not found'}
 [void][VisualNative]::ShowWindow($h,9);[void][VisualNative]::SetForegroundWindow($h)
 $languages=@(
  'en','ar','bs','nl-BE','bg','zh-CN','zh-TW','cs','de','da','es','et','fi','fr',
  'ka','el','hi','hu','id','it','ja','ko','mn','ms','nl','nb','pl','pt','pt-BR',
  'ro','ru','sk','sr','sv','th','tr','vi'
 )
 $rect=[VisualNative]::WindowRect($h)
 $width=[int]$rect[2]-[int]$rect[0];$height=[int]$rect[3]-[int]$rect[1]
 if($width -lt 500 -or $height -lt 300){throw "Unexpected window size $width x $height"}
 for($index=0;$index -lt $languages.Count;$index++){
   [void][VisualNative]::SendMessage($h,0x111,[IntPtr]::new(750+$index),[IntPtr]::Zero)
   Start-Sleep -Milliseconds 180
   $rect=[VisualNative]::WindowRect($h)
   $w=[int]$rect[2]-[int]$rect[0];$ht=[int]$rect[3]-[int]$rect[1]
   $bmp=New-Object System.Drawing.Bitmap($w,$ht)
   $g=[System.Drawing.Graphics]::FromImage($bmp)
   $g.CopyFromScreen([int]$rect[0],[int]$rect[1],0,0,$bmp.Size)
   $name=('{0:D2}-{1}.png' -f $index,$languages[$index])
   $bmp.Save((Join-Path $out $name),[System.Drawing.Imaging.ImageFormat]::Png)
   $g.Dispose();$bmp.Dispose()
   Write-Output "Captured $name"
 }
} finally {
 if($proc -and -not $proc.HasExited){$proc.CloseMainWindow()|Out-Null;if(-not $proc.WaitForExit(3000)){$proc.Kill()}}
}
Get-Process fluxodm -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $exe} | Stop-Process -Force -ErrorAction SilentlyContinue
Write-Output "Screenshots saved to $out"

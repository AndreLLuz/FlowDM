$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$exe=Join-Path $root 'target\i18n-work-v011\release\fluxodm.exe'
$out=Join-Path $root 'target\i18n-work-v011\visual-reviewed-37'
$profile=Join-Path $root 'target\i18n-work-v011\visual-profile-reviewed-37'
if(Get-Process fluxodm -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $exe}){throw 'Close the test executable first.'}
New-Item -ItemType Directory -Force $out,$profile | Out-Null
$env:LOCALAPPDATA=$profile
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public class FluxReview {
 [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left,Top,Right,Bottom; }
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpi);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
 [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder s,int max);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] private static extern int GetClassName(IntPtr h,StringBuilder s,int max);
 [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 public delegate bool EnumCallback(IntPtr h,IntPtr l);
 [DllImport("user32.dll")] private static extern bool EnumWindows(EnumCallback cb,IntPtr l);
 public static IntPtr[] Windows(int pid) {
  List<IntPtr> hits=new List<IntPtr>();
  EnumWindows(delegate(IntPtr h,IntPtr l){uint p;GetWindowThreadProcessId(h,out p);StringBuilder sb=new StringBuilder(128);GetClassName(h,sb,128);
   if(p==pid&&IsWindowVisible(h)&&sb.ToString()=="FluxoDM.Native")hits.Add(h); return true;},IntPtr.Zero);
  return hits.ToArray();
 }
 public static string Text(IntPtr h){StringBuilder sb=new StringBuilder(2048);GetWindowText(h,sb,sb.Capacity);return sb.ToString();}
}
"@
[void][FluxReview]::SetThreadDpiAwarenessContext([IntPtr]::new(-4))
function Save-Window([IntPtr]$win,[string]$name,[bool]$mainCrop) {
 [void][FluxReview]::SetForegroundWindow($win)
 Start-Sleep -Milliseconds 150
 $r=New-Object FluxReview+RECT
 if(-not [FluxReview]::GetWindowRect($win,[ref]$r)){throw "No rectangle $name"}
 $w=$r.Right-$r.Left;$hh=$r.Bottom-$r.Top
 if($mainCrop){$hh=[Math]::Min($hh,800)}
 if($w -lt 50 -or $hh -lt 50){throw "Invalid dimensions $name"}
 $bmp=New-Object Drawing.Bitmap($w,$hh);$g=[Drawing.Graphics]::FromImage($bmp)
 $g.CopyFromScreen($r.Left,$r.Top,0,0,$bmp.Size)
 $g.Dispose()
 $width=[Math]::Min(1584,$w);$height=[int]($hh*$width/$w)
 $scaled=New-Object Drawing.Bitmap($width,$height);$g=[Drawing.Graphics]::FromImage($scaled)
 $g.InterpolationMode=[Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
 $g.DrawImage($bmp,0,0,$width,$height);$g.Dispose();$bmp.Dispose()
 $scaled.Save((Join-Path $out ($name+'.png')),[Drawing.Imaging.ImageFormat]::Png);$scaled.Dispose()
}
$source=[IO.File]::ReadAllText((Join-Path $root 'src\ui_i18n.rs'))
$codes=@([regex]::Matches((($source -split 'const LANGUAGES:',2)[1] -split '\];',2)[0],'\("[^"]+",\s*"([^"]+)"\)')|ForEach-Object {$_.Groups[1].Value})
if($codes.Count -ne 37){throw "Expected 37 catalog codes, found $($codes.Count)"}
$buttons=@{100='add';150='magnet';101='start';102='stop';103='stop_all';104='delete';105='delete_completed';106='options';107='schedule';108='start_queue';109='stop_queue';110='theme';111='github';112='support_toolbar'}
$priority=@('zh-CN','zh-TW','ja','ko','hi','th','ka','bg','mn','ru','ar','pt-BR')
$proc=Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru
$h=[IntPtr]::Zero
try{
 for($j=0;$j -lt 50;$j++){Start-Sleep -Milliseconds 200;$hw=@([FluxReview]::Windows($proc.Id));if($hw.Count){$h=$hw[0];break}}
 if($h -eq [IntPtr]::Zero){throw 'Main window not found'}
 [void][FluxReview]::ShowWindow($h,9)
 for($i=0;$i -lt $codes.Count;$i++){
  $code=$codes[$i]
  [void][FluxReview]::SendMessage($h,0x111,[IntPtr]::new(750+$i),[IntPtr]::Zero)
  Start-Sleep -Milliseconds 150
  $json=[IO.File]::ReadAllText((Join-Path $root "locales\$code.json"))
  foreach($id in $buttons.Keys){
   $key=$buttons[$id];$m=[regex]::Match($json,('(?m)^\s*"'+[regex]::Escape($key)+'"\s*:\s*("(?:[^"\\]|\\.)*")'))
   if(-not $m.Success){throw "Missing catalog key: $code/$key"}
   $expected=(('{"v":'+$m.Groups[1].Value+'}')|ConvertFrom-Json).v
   $actual=[FluxReview]::Text([FluxReview]::GetDlgItem($h,$id))
   if($expected -cne $actual){throw "Wrong label $code/${key}: <$actual> expected <$expected>"}
  }
  Save-Window $h "$code-main" $true
  if($priority -contains $code){
   foreach($spec in @(@(100,'add'),@(150,'magnet'),@(106,'options'),@(107,'schedule'))){
    [void][FluxReview]::PostMessage($h,0x111,[IntPtr]::new([int]$spec[0]),[IntPtr]::Zero)
    $dialog=[IntPtr]::Zero
    for($j=0;$j -lt 20;$j++){Start-Sleep -Milliseconds 100;$others=@([FluxReview]::Windows($proc.Id)|Where-Object {$_ -ne $h});if($others.Count){$dialog=$others[0];break}}
    if($dialog -eq [IntPtr]::Zero){throw "Dialog not found $code/$($spec[1])"}
    Save-Window $dialog "$code-$($spec[1])" $false
    [void][FluxReview]::PostMessage($dialog,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    Write-Output "OK $code/$($spec[1])"
   }
  }
  Write-Output "OK $code : 14 exact labels and main capture"
 }
} finally{
 if($h -ne [IntPtr]::Zero){[void][FluxReview]::PostMessage($h,0x111,[IntPtr]::new(199),[IntPtr]::Zero)}
 if(-not $proc.WaitForExit(5000)){ $proc.Kill() }
}
Write-Output "Saved to $out"

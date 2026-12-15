$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$exe=Join-Path $root 'target\i18n-unmirrored-v011\release\fluxodm.exe'
$out=Join-Path $root 'target\i18n-unmirrored-v011\visual-reviewed-39'
$profile=Join-Path $root 'target\i18n-unmirrored-v011\visual-profile-reviewed-39'
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Close the test executable first.'}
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
 [DllImport("user32.dll",EntryPoint="GetWindowLongW")] public static extern int GetWindowLong(IntPtr h,int idx);
 [DllImport("user32.dll")] private static extern bool EnumChildWindows(IntPtr h,EnumCallback cb,IntPtr l);
 [DllImport("user32.dll")] public static extern IntPtr GetMenu(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetSubMenu(IntPtr h,int pos);
 [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr h);
 [DllImport("user32.dll")] public static extern uint GetMenuItemID(IntPtr h,int pos);
 [DllImport("user32.dll")] public static extern uint GetMenuState(IntPtr h,uint id,uint flags);
 public static void AssertLayout(IntPtr h) {
  if((GetWindowLong(h,-20)&0x00401000)!=0)throw new Exception("Mirrored top-level window");
  bool mirror=false;EnumChildWindows(h,delegate(IntPtr c,IntPtr l){if((GetWindowLong(c,-20)&0x00401000)!=0)mirror=true; return true;},IntPtr.Zero);
  if(mirror)throw new Exception("Mirrored child window");
 }
 public static string Geometry(IntPtr h,int[] ids) {
  RECT origin;GetWindowRect(h,out origin);StringBuilder b=new StringBuilder();
  foreach(int id in ids){IntPtr c=GetDlgItem(h,id);RECT r;if(c==IntPtr.Zero||!GetWindowRect(c,out r))throw new Exception("Missing geometry "+id);b.AppendFormat("{0}:{1},{2},{3},{4};",id,r.Left-origin.Left,r.Top-origin.Top,r.Right-origin.Left,r.Bottom-origin.Top);}
  return b.ToString();
 }
 public static string MenuOrder(IntPtr h) {
  IntPtr menu=GetMenu(h);StringBuilder b=new StringBuilder();
  for(int i=0;i<GetMenuItemCount(menu);i++){IntPtr sub=GetSubMenu(menu,i);b.Append(GetMenuItemID(sub,0)).Append(';');}
  return b.ToString();
 }
 public static IntPtr LanguageMenu(IntPtr h) {
  IntPtr menu=GetMenu(h);
  for(int i=0;i<GetMenuItemCount(menu);i++){IntPtr sub=GetSubMenu(menu,i);for(int j=0;j<GetMenuItemCount(sub);j++){IntPtr child=GetSubMenu(sub,j);if(child!=IntPtr.Zero&&GetMenuItemCount(child)==39&&GetMenuItemID(child,0)==750)return child;}}
  throw new Exception("39-language submenu missing");
 }
 [DllImport("user32.dll")] public static extern bool GetMenuItemRect(IntPtr h,IntPtr menu,uint pos,out RECT r);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [StructLayout(LayoutKind.Sequential)] public struct POINT {public int X,Y;}
 [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
 [DllImport("user32.dll")] public static extern void mouse_event(uint flags,uint dx,uint dy,uint data,UIntPtr extra);
 [DllImport("user32.dll")] public static extern void keybd_event(byte key,byte scan,uint flags,UIntPtr extra);
 public static int[] LanguageMenuPosition(IntPtr h) {
  IntPtr menu=GetMenu(h), lang=LanguageMenu(h);
  for(int i=0;i<GetMenuItemCount(menu);i++){IntPtr sub=GetSubMenu(menu,i);for(int j=0;j<GetMenuItemCount(sub);j++)if(GetSubMenu(sub,j)==lang)return new int[]{i,j};}
  throw new Exception("Language menu position missing");
 }
 public static string Text(IntPtr h){StringBuilder sb=new StringBuilder(2048);GetWindowText(h,sb,sb.Capacity);return sb.ToString();}
}
"@
[void][FluxReview]::SetThreadDpiAwarenessContext([IntPtr]::new(-4))
function Save-Window([IntPtr]$win,[string]$name,[bool]$mainCrop,[bool]$preserveMenu=$false) {
 if(-not $preserveMenu){[void][FluxReview]::SetForegroundWindow($win)}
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
if($codes.Count -ne 39){throw "Expected 39 catalog codes, found $($codes.Count)"}
$buttons=@{100='add';150='magnet';101='start';102='stop';103='stop_all';104='delete';105='delete_completed';106='options';107='schedule';108='start_queue';109='stop_queue';110='theme';111='github';112='support_toolbar'}
$priority=@('zh-CN','zh-TW','ja','ko','hi','th','ka','bg','mn','ru','ar','fa','he','pt','pt-BR')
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
  [FluxReview]::AssertLayout($h)
  $geo=[FluxReview]::Geometry($h,[int[]](@(10,11,12,150)+(100..112)))
  $order=[FluxReview]::MenuOrder($h)
  if($i -eq 0){$baseline=$geo;$baseOrder=$order}else{if($geo -ne $baseline){throw "Geometry changed in $code : $geo vs $baseline"};if($order -ne $baseOrder){throw "Root menu reordered in $code"}}
  $languageMenu=[FluxReview]::LanguageMenu($h)
  for($n=0;$n -lt 39;$n++){ $state=[FluxReview]::GetMenuState($languageMenu,750+$n,0); if($state -eq [uint32]::MaxValue -or (($state -band 8) -ne 0) -ne ($n -eq $i)){throw "Incorrect language selection $code/$n"} }
  Save-Window $h "$code-main" $true
  if(@('ar','fa','he','pt','pt-BR') -contains $code){
   $menu=[FluxReview]::GetMenu($h);$pos=[FluxReview]::LanguageMenuPosition($h);$sub=[FluxReview]::GetSubMenu($menu,$pos[0])
   $rect=New-Object FluxReview+RECT;$cursor=New-Object FluxReview+POINT
   [void][FluxReview]::GetCursorPos([ref]$cursor)
   try{
    [void][FluxReview]::SetForegroundWindow($h)
    if(-not [FluxReview]::GetMenuItemRect($h,$menu,$pos[0],[ref]$rect)){throw "Root menu rect missing $code"}
    [void][FluxReview]::SetCursorPos([int](($rect.Left+$rect.Right)/2),[int](($rect.Top+$rect.Bottom)/2))
    [FluxReview]::mouse_event(2,0,0,0,[UIntPtr]::Zero);[FluxReview]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 350
    if(-not [FluxReview]::GetMenuItemRect($h,$sub,$pos[1],[ref]$rect)){throw "Language submenu rect missing $code"}
    [void][FluxReview]::SetCursorPos([int](($rect.Left+$rect.Right)/2),[int](($rect.Top+$rect.Bottom)/2))
    Start-Sleep -Milliseconds 600
    $last=New-Object FluxReview+RECT
    if(-not [FluxReview]::GetMenuItemRect($h,$languageMenu,0,[ref]$last)){throw "Language popup not visible $code"}
    Save-Window $h "$code-language-menu" $false $true
    Write-Output "OK $code / real language popup"
   } finally {
    for($k=0;$k -lt 2;$k++){[FluxReview]::keybd_event(27,0,0,[UIntPtr]::Zero);[FluxReview]::keybd_event(27,0,2,[UIntPtr]::Zero);Start-Sleep -Milliseconds 80}
    [void][FluxReview]::SetCursorPos($cursor.X,$cursor.Y)
   }
  }
  if($priority -contains $code){
   foreach($spec in @(@(100,'add'),@(150,'magnet'),@(106,'options'),@(107,'schedule'))){
    [void][FluxReview]::PostMessage($h,0x111,[IntPtr]::new([int]$spec[0]),[IntPtr]::Zero)
    $dialog=[IntPtr]::Zero
    for($j=0;$j -lt 20;$j++){Start-Sleep -Milliseconds 100;$others=@([FluxReview]::Windows($proc.Id)|Where-Object {$_ -ne $h});if($others.Count){$dialog=$others[0];break}}
    if($dialog -eq [IntPtr]::Zero){throw "Dialog not found $code/$($spec[1])"}
    [FluxReview]::AssertLayout($dialog)
    Save-Window $dialog "$code-$($spec[1])" $false
    [void][FluxReview]::PostMessage($dialog,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    Write-Output "OK $code/$($spec[1])"
   }
  }
  Write-Output "OK $code : 14 exact labels, identical geometry, menu order, language radio and no mirror flags"
 }
} finally{
 if($h -ne [IntPtr]::Zero){[void][FluxReview]::PostMessage($h,0x111,[IntPtr]::new(199),[IntPtr]::Zero)}
 if(-not $proc.WaitForExit(5000)){ $proc.Kill() }
}
Write-Output "Saved to $out"
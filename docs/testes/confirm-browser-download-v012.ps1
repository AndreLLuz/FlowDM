param([string]$Url,[string]$Output,[string]$Sha256,[switch]$CloseApp,[switch]$FindOnly)
$ErrorActionPreference='Stop'
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public class EndToEnd012 {
 public delegate bool EnumWindowsProc(IntPtr h, IntPtr l);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
 [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] public static extern IntPtr Read(IntPtr h, uint m, IntPtr w, StringBuilder s);
 [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] public static extern IntPtr Set(IntPtr h, uint m, IntPtr w, string s);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc cb, IntPtr l);
 public static IntPtr FindConfirmation(string wanted) {
  IntPtr found=IntPtr.Zero;
  EnumWindows((h,l)=>{
   var cls=new StringBuilder(128); GetClassName(h,cls,cls.Capacity);
   if(cls.ToString()!="FluxoDM.Native") return true;
   var title=new StringBuilder(256); GetWindowText(h,title,title.Capacity);
   if(!title.ToString().StartsWith("Inform",StringComparison.Ordinal)) return true;
   var text=new StringBuilder(4096);
   Read(GetDlgItem(h,301),13,(IntPtr)text.Capacity,text);
   if(text.ToString()==wanted) { found=h; return false; }
   return true;
  },IntPtr.Zero);
  return found;
 }
}
'@
$end=[DateTime]::UtcNow.AddSeconds(20)
do {
 $dialog=[EndToEnd012]::FindConfirmation($Url)
 if($dialog -ne [IntPtr]::Zero){break}
 Start-Sleep -Milliseconds 100
}while([DateTime]::UtcNow -lt $end)
if($dialog -eq [IntPtr]::Zero){throw "No matching FluxoDM confirmation for URL: $Url"}
if($FindOnly){"BROWSER_CONFIRMATION_FOUND $Url";return}
[void][EndToEnd012]::Set([EndToEnd012]::GetDlgItem($dialog,306),12,[IntPtr]0,$Output)
[void][EndToEnd012]::PostMessage($dialog,0x111,[IntPtr]312,[IntPtr]0)
$end=[DateTime]::UtcNow.AddSeconds(45);$ok=$false
do {
 if(Test-Path -LiteralPath $Output){try{if((Get-FileHash -LiteralPath $Output).Hash.ToLowerInvariant() -eq $Sha256.ToLowerInvariant()){$ok=$true;break}}catch{}}
 Start-Sleep -Milliseconds 200
}while([DateTime]::UtcNow -lt $end)
if(!$ok){throw "SHA-256 mismatch or timeout for $Url"}
"BROWSER_TO_FLUXODM_SHA256_PASS $Url"
if($CloseApp){
 $main=[EndToEnd012]::FindWindow('FluxoDM.Native','Flux Download Manager v0.1.2')
 if($main -ne [IntPtr]::Zero){[void][EndToEnd012]::PostMessage($main,0x111,[IntPtr]199,[IntPtr]0)}
}

param([string]$Url,[string]$Output,[string]$Sha256)
$ErrorActionPreference='Stop'
Add-Type @'
using System;using System.Text;using System.Runtime.InteropServices;
public class EndToEnd012 {
[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
[DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr h,int id);
[DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)]public static extern IntPtr Read(IntPtr h,uint m,IntPtr w,StringBuilder s);
[DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)]public static extern IntPtr Set(IntPtr h,uint m,IntPtr w,string s);
[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
}
'@
$end=[DateTime]::UtcNow.AddSeconds(15)
do {
 $dialog=[EndToEnd012]::FindWindow('FluxoDM.Native',('Informa'+[char]0xe7+[char]0xe3+'o do arquivo de download'))
 if($dialog -ne [IntPtr]::Zero){break}
 Start-Sleep -Milliseconds 100
}while([DateTime]::UtcNow -lt $end)
if($dialog -eq [IntPtr]::Zero){throw 'No confirmation from browser'}
$b=[Text.StringBuilder]::new(4096)
[void][EndToEnd012]::Read([EndToEnd012]::GetDlgItem($dialog,301),13,[IntPtr]4096,$b)
if($b.ToString() -ne $Url){throw 'Unexpected URL; refusing to touch dialog'}
$main=[EndToEnd012]::FindWindow('FluxoDM.Native','Flux Download Manager v0.1.2')
try {
 [void][EndToEnd012]::Set([EndToEnd012]::GetDlgItem($dialog,306),12,[IntPtr]0,$Output)
 [void][EndToEnd012]::PostMessage($dialog,0x111,[IntPtr]312,[IntPtr]0)
 $end=[DateTime]::UtcNow.AddSeconds(30);$ok=$false
 do {
  if(Test-Path $Output){try{if((Get-FileHash $Output).Hash.ToLowerInvariant() -eq $Sha256){$ok=$true;break}}catch{}}
  Start-Sleep -Milliseconds 200
 }while([DateTime]::UtcNow -lt $end)
 if(!$ok){throw 'Download hash mismatch or timeout'}
 'BROWSER_TO_INSTALLED_APP_DOWNLOAD_SHA256=PASS'
} finally {
 if($main -ne [IntPtr]::Zero){[void][EndToEnd012]::PostMessage($main,0x111,[IntPtr]199,[IntPtr]0)}
}

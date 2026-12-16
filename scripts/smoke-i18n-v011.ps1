$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$exe=Join-Path $root 'target\i18n-work-v011\release\fluxodm.exe'
$isolated=Join-Path $root 'target\i18n-work-v011\smoke-profile'
New-Item -ItemType Directory -Force $isolated | Out-Null
$env:LOCALAPPDATA=$isolated
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class UiSmoke {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder output, int max);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
}
"@
$existing=Get-Process fluxodm -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | Select-Object -First 1
if($existing){throw 'The test executable is already running. Do not interrupt an active download to run UI smoke tests.'}
$proc=Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru
$h=[IntPtr]::Zero
try {
  for($i=0;$i -lt 40;$i++){
    Start-Sleep -Milliseconds 250
    $running=Get-Process fluxodm -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe -and $_.MainWindowHandle -ne [IntPtr]::Zero } | Select-Object -First 1
    if($running){$proc=$running;$h=$running.MainWindowHandle;break}
  }
  if($h -eq [IntPtr]::Zero){throw 'Main window was not found'}
  foreach($index in (0..36)){
    $test=@($index, "Locale index $index")
    $id=750+[int]$test[0]
    [void][UiSmoke]::SendMessage($h,0x111,[IntPtr]::new($id),[IntPtr]::Zero)
    Start-Sleep -Milliseconds 250
    $button=[UiSmoke]::GetDlgItem($h,100)
    if($button -eq [IntPtr]::Zero){throw "Toolbar button 100 missing in $($test[1])"}
    $sb=[System.Text.StringBuilder]::new(256)
    [void][UiSmoke]::GetWindowText($button,$sb,256)
    $value=$sb.ToString()
    if([string]::IsNullOrWhiteSpace($value)){throw "Empty Add button after choosing $($test[1])"}
    if([int]$test[0] -ne 0 -and $value -eq 'Add'){throw "Language did not change: $($test[1])"}
    Write-Output "OK $($test[1]): $value"
  }
} finally {
  if($h -ne [IntPtr]::Zero){[void][UiSmoke]::SendMessage($h,0x111,[IntPtr]::new(199),[IntPtr]::Zero)}
  if($proc){$proc.WaitForExit(5000) | Out-Null}
}
Write-Output 'Localization GUI smoke finished in isolated profile.'

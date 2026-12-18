param([Parameter(Mandatory=$true)][string]$Backup,[Parameter(Mandatory=$true)][string]$Heartbeat,[Parameter(Mandatory=$true)][string]$Stop,[Parameter(Mandatory=$true)][string]$Log,[int]$StaleSeconds=20,[Parameter(Mandatory=$true)][datetime]$Deadline)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'display-mode-dpifix-v012.ps1')
function GuardLog([string]$s){Add-Content -LiteralPath $Log -Value ("{0:o} {1}" -f (Get-Date),$s) -Encoding UTF8}
$original=$null
try{
 $original=Get-Content -Raw -LiteralPath $Backup | ConvertFrom-Json
 $origDpi=if($null -ne $original.Dpi){[int]$original.Dpi}else{216}
 $origScale=if($null -ne $original.ScalePercent){[int]$original.ScalePercent}else{225}
 function Restore-Original {
  $cur=Set-DisplayModeVerified $original 5
  Start-Sleep -Milliseconds 500
  $dpi=Get-MonitorDpi
  if($dpi -ne $origDpi){
   $s=Set-DpiScalePercent $origScale 5
   $dpi=Get-MonitorDpi
  }
  return [pscustomobject]@{Mode=$cur;Dpi=$dpi;Ok=((Test-SameDisplayMode $cur $original) -and ($dpi -eq $origDpi))}
 }
 GuardLog "GUARD_START original=$($original.Width)x$($original.Height)@$($original.RefreshRate)Hz dpi=$origDpi scale=${origScale}% pid=$PID"
 while($true){
  $now=Get-Date
  if(Test-Path -LiteralPath $Stop){
   $cur=Get-CurrentDisplayMode
   $dpi=Get-MonitorDpi
   if(-not(Test-SameDisplayMode $cur $original) -or $dpi -ne $origDpi){
    try{$r=Restore-Original;if($r.Ok){GuardLog "STOP_RESTORED current=$($r.Mode.Text()) dpi=$($r.Dpi)"}else{GuardLog "STOP_RESTORE_INCOMPLETE current=$($r.Mode.Text()) dpi=$($r.Dpi)"}}catch{GuardLog "STOP_RESTORE_FAIL $($_.Exception.Message)"}
   }
   else{GuardLog "GUARD_STOP current=$($cur.Text()) dpi=$dpi"}
   break
  }
  $reason=$null
  if($now -gt $Deadline){$reason='DEADLINE'}
  elseif(-not(Test-Path -LiteralPath $Heartbeat)){$reason='HEARTBEAT_MISSING'}
  else{
   $age=($now-(Get-Item -LiteralPath $Heartbeat).LastWriteTime).TotalSeconds
   if($age -gt $StaleSeconds){$reason="HEARTBEAT_STALE_$([int]$age)s"}
  }
  if($reason){
   GuardLog "GUARD_RESTORE reason=$reason"
   try{$r=Restore-Original;if($r.Ok){GuardLog "GUARD_RESTORED current=$($r.Mode.Text()) dpi=$($r.Dpi)"}else{GuardLog "GUARD_RESTORE_INCOMPLETE current=$($r.Mode.Text()) dpi=$($r.Dpi)"}}catch{GuardLog "GUARD_RESTORE_FAIL $($_.Exception.Message)"}
   break
  }
  Start-Sleep -Milliseconds 500
 }
}catch{GuardLog "GUARD_ERROR $($_.Exception.Message)"}

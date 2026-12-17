param([string]$Backup=(Join-Path (Split-Path (Split-Path $PSScriptRoot)) 'target\dpi-v012\display-original.json'))
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'display-mode-v012.ps1')
if(-not(Test-Path -LiteralPath $Backup)){throw "Backup de modo ausente: $Backup"}
$original=Get-Content -Raw -LiteralPath $Backup | ConvertFrom-Json
$origDpi=if($null -ne $original.Dpi){[int]$original.Dpi}else{216}
$origScale=if($null -ne $original.ScalePercent){[int]$original.ScalePercent}else{225}
$cur=Set-DisplayModeVerified $original 5
Start-Sleep -Milliseconds 500
$dpi=Get-MonitorDpi
if($dpi -ne $origDpi){$s=Set-DpiScalePercent $origScale 5;$dpi=Get-MonitorDpi}
$ok=(Test-SameDisplayMode $cur $original) -and ($dpi -eq $origDpi)
Write-Output "DISPLAY_RESTORED=$($cur.Text()) dpi=$dpi scale=${origScale}% ok=$ok"
if(-not $ok){exit 1}

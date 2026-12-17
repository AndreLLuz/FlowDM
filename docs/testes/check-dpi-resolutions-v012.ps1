param([switch]$DryRun,[switch]$FallbackAutoScale,[string[]]$Only=@())
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
. (Join-Path $PSScriptRoot 'display-mode-v012.ps1')
$root=Split-Path (Split-Path $PSScriptRoot)
$run=Join-Path $root 'target\dpi-v012\resolution-tests'
$backup=Join-Path $root 'target\dpi-v012\display-original.json'
$heartbeat=Join-Path $run 'heartbeat.txt'
$stop=Join-Path $run 'guard-stop.txt'
$log=Join-Path $run 'display-resolutions.log'
$guardLog=Join-Path $run 'guard.log'
$guardScript=Join-Path $PSScriptRoot 'guard-display-v012.ps1'
$probe=Join-Path $PSScriptRoot 'check-dpi-v012.ps1'
$targetScale=225
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes do teste de resolucoes.'}
New-Item -ItemType Directory -Force $run | Out-Null
Remove-Item -LiteralPath $stop,$guardLog -ErrorAction SilentlyContinue
function Log([string]$s){$line="{0:o} {1}" -f (Get-Date),$s;Add-Content -LiteralPath $log -Value $line -Encoding UTF8;Write-Output $line}
function Touch-Heartbeat {Set-Content -LiteralPath $heartbeat -Value ((Get-Date).ToString('o')) -Encoding ascii}
function Restore-OriginalModeAndScale($original,$origDpi){
 $cur=Set-DisplayModeVerified $original 5
 Start-Sleep -Milliseconds 500
 $dpi=Get-MonitorDpi
 if($dpi -ne $origDpi){$null=Set-DpiScalePercent $targetScale 5;$dpi=Get-MonitorDpi}
 return [pscustomobject]@{Mode=$cur;Dpi=$dpi;Ok=((Test-SameDisplayMode $cur $original) -and ($dpi -eq $origDpi))}
}
$original=Get-CurrentDisplayMode
$originalDpi=Get-MonitorDpi
if($original.Width -ne 3840 -or $original.Height -ne 2160){throw "Resolucao original inesperada: $($original.Text()). Nada foi alterado."}
if($originalDpi -ne 216){throw "Escala original inesperada: ${originalDpi} DPI (esperado 216). Nada foi alterado."}
$origScale=Get-DpiScaleInfo
if($origScale.CurrentPercent -ne $targetScale){throw "Percentual original inesperado: $($origScale.CurrentPercent)% (esperado ${targetScale}%). Nada foi alterado."}
$backupData=$original | Select-Object *
$backupData | Add-Member -NotePropertyName Dpi -NotePropertyValue $originalDpi
$backupData | Add-Member -NotePropertyName ScalePercent -NotePropertyValue $targetScale
$backupData | ConvertTo-Json | Set-Content -LiteralPath $backup -Encoding UTF8
Log "ORIGINAL $($original.Text()) dpi=$originalDpi scale=$($origScale.CurrentPercent)% rec=$($origScale.RecommendedPercent)% backup=$backup"
Touch-Heartbeat
$deadline=(Get-Date).AddMinutes(8)
$guard=$null
$overall=0
$limitations=0
try{
 $guard=Start-Process powershell.exe -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$guardScript`"",'-Backup',"`"$backup`"",'-Heartbeat',"`"$heartbeat`"",'-Stop',"`"$stop`"",'-Log',"`"$guardLog`"",'-StaleSeconds','20','-Deadline',"`"$($deadline.ToString('o'))`"") -PassThru -WindowStyle Hidden
 Start-Sleep -Milliseconds 800
 if($guard.HasExited){throw 'Watchdog independente nao iniciou.'}
 Log "GUARD_STARTED pid=$($guard.Id) deadline=$($deadline.ToString('o'))"
 $specs=@(@(2560,1440),@(1920,1080))
 if($Only.Count -gt 0){$specs=@($specs | Where-Object { $Only -contains "$($_[0])x$($_[1])" })}
 foreach($spec in $specs){
  $w=[int]$spec[0];$h=[int]$spec[1];$label="${w}x${h}"
  Touch-Heartbeat
  $freqs=@([DisplayModeV012]::Supported($w,$h) -split ',' | Where-Object {$_ -ne ''} | ForEach-Object {[int]$_})
  if($freqs.Count -eq 0){Log "MODE_UNSUPPORTED $label; pulando";continue}
  $hz=if($freqs -contains 60){60}else{($freqs|Sort-Object)[0]}
  Log "MODE_SELECTED $label@${hz}Hz supported=$($freqs -join ',')"
  $target=[pscustomobject]@{Width=$w;Height=$h;RefreshRate=$hz;BitsPerPixel=32}
  $child=$null
  try{
   try{$applied=Set-DisplayModeVerified $target;Log "MODE_APPLIED $($applied.Text())"}catch{Log "MODE_APPLY_FAIL $label $($_.Exception.Message)";$overall=1;continue}
   Start-Sleep -Milliseconds 600
   $scaleInfo=Get-DpiScaleInfo
   Log "MODE_AUTO_SCALE $label percent=$($scaleInfo.CurrentPercent)% rec=$($scaleInfo.RecommendedPercent)% supported=$($scaleInfo.MinPercent)-$($scaleInfo.MaxPercent)% dpi=$(Get-MonitorDpi)"
   $runLabel=$label
   $supplement=$false
   try{$forced=Set-DpiScalePercent $targetScale 4;Log "MODE_SCALE_FORCED $label percent=$($forced.Percent)% dpi=$($forced.Dpi) rec=$($forced.RecommendedPercent)%"}
   catch{
    if($FallbackAutoScale){
     $supplement=$true
     $limitations++
     $autoPct=$scaleInfo.CurrentPercent
     $runLabel="$label-dpi$autoPct"
     Log "MODE_SCALE_UNSUPPORTED $label requested=${targetScale}% nao suportado (faixa Windows $($scaleInfo.MinPercent)-$($scaleInfo.MaxPercent)%); executando cenario suplementar na escala automatica ${autoPct}% dpi=$(Get-MonitorDpi)"
    }else{Log "MODE_SCALE_FORCE_FAIL $label $($_.Exception.Message)";$overall=1;continue}
   }
   $modeDpi=Get-MonitorDpi
   if(-not $supplement -and $modeDpi -ne $originalDpi){Log "MODE_DPI_UNEXPECTED $label dpi=$modeDpi expected=$originalDpi; teste NAO executado para nao rotular escala errada";$overall=1;continue}
   if($DryRun){Log "DRY_RUN_OK $label mode=$($applied.Width)x$($applied.Height)@$($applied.RefreshRate)Hz dpi=$modeDpi scale=$(if($supplement){$scaleInfo.CurrentPercent}else{$targetScale})%";continue}
   Start-Sleep -Milliseconds 500
   $stdout=Join-Path $run "$runLabel-console.txt";$stderr=Join-Path $run "$runLabel-stderr.txt"
   $child=Start-Process powershell.exe -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$probe`"",'-RunName',"`"$runLabel`"",'-CaptureSubdir',"`"$runLabel`"") -PassThru -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr
   $null=$child.Handle
   while(-not $child.HasExited){Touch-Heartbeat;Start-Sleep -Milliseconds 1000}
   $probeOk=(Test-Path $stdout) -and [bool](Select-String -LiteralPath $stdout -Pattern '^DPI_BASELINE=OK$' -Quiet)
   if($child.ExitCode -eq 0 -and $probeOk){Log "TEST_PASS $runLabel"}else{Log "TEST_FAIL $runLabel exit=$($child.ExitCode) probeOk=$probeOk";$overall=1;if(Test-Path $stderr){Get-Content $stderr | Select-Object -Last 12 | ForEach-Object {Log "STDERR $_"}}}
  }finally{
   Touch-Heartbeat
   try{$r=Restore-OriginalModeAndScale $original $originalDpi;Log "RESTORED_AFTER_TEST current=$($r.Mode.Text()) dpi=$($r.Dpi) ok=$($r.Ok)";if(-not $r.Ok){$overall=1}}catch{Log "RESTORE_AFTER_TEST_FAIL $($_.Exception.Message)";$overall=1}
  }
 }
}finally{
 Touch-Heartbeat
 Log 'FINALLY_RESTORE_BEGIN'
 try{$r=Restore-OriginalModeAndScale $original $originalDpi;Log "FINALLY_CURRENT current=$($r.Mode.Text()) dpi=$($r.Dpi) ok=$($r.Ok)";if(-not $r.Ok){$overall=1}}catch{Log "FINALLY_RESTORE_FAIL $($_.Exception.Message)";$overall=1}
 Set-Content -LiteralPath $stop -Value 'stop' -Encoding ascii
 if($guard){
  if(-not $guard.WaitForExit(8000)){Stop-Process -Id $guard.Id -Force -ErrorAction SilentlyContinue}
 }
 $final=Get-CurrentDisplayMode
 $finalDpi=Get-MonitorDpi
 $finalScale=Get-DpiScaleInfo
 $ok=(Test-SameDisplayMode $final $original) -and ($finalDpi -eq $originalDpi) -and ($finalScale.CurrentPercent -eq $targetScale)
 Log "FINAL current=$($final.Text()) dpi=$finalDpi scale=$($finalScale.CurrentPercent)% original=$($original.Text()) dpi=$originalDpi scale=$($origScale.CurrentPercent)% match=$ok"
 if(-not $ok){$overall=1}
 if(Test-Path $guardLog){Get-Content $guardLog | ForEach-Object {Log "GUARD $_"}}
}
if($overall -ne 0){exit 1}
if($DryRun){Write-Output "RESOLUTION_DRYRUN=OK ORIGINAL_RESTORED=$($original.Text()) dpi=$originalDpi scale=225% LIMITATIONS=$limitations"}
elseif($limitations -gt 0){Write-Output "RESOLUTION_TESTS=OK_WITH_LIMITATIONS ORIGINAL_RESTORED=$($original.Text()) dpi=$originalDpi scale=225% LIMITATIONS=$limitations (225% indisponivel em modo suplementar; ver log)"}
else{Write-Output "RESOLUTION_TESTS=OK ORIGINAL_RESTORED=$($original.Text()) dpi=$originalDpi scale=225% LIMITATIONS=0"}

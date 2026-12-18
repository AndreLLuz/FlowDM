param(
 [ValidateSet('all','matrix','refresh','ranges')][string]$Stage='all',
 [switch]$Resume,
 [string[]]$OnlyRes=@(),
 [int[]]$OnlyScales=@()
)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
. (Join-Path $PSScriptRoot 'display-mode-dpifix-v012.ps1')
$root=Split-Path (Split-Path $PSScriptRoot)
$run=Join-Path $root 'target\dpi-fix-v012\matrix'
$backup=Join-Path $run 'display-original.json'
$heartbeat=Join-Path $run 'heartbeat.txt'
$stop=Join-Path $run 'guard-stop.txt'
$log=Join-Path $run 'matrix.log'
$guardLog=Join-Path $run 'guard.log'
$guardScript=Join-Path $PSScriptRoot 'guard-display-dpifix-v012.ps1'
$probe=Join-Path $PSScriptRoot 'check-dpi-dpifix-v012.ps1'
$tsv=Join-Path $run 'cases.tsv'
$targetScale=225
$allScales=@(100,125,150,175,200,225)
$resolutions=@(@(1280,720),@(1366,768),@(1600,900),@(1920,1080),@(2560,1440),@(3840,2160))
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes da matriz de DPI.'}
if(-not(Test-Path $run)){New-Item -ItemType Directory -Force $run | Out-Null}
Remove-Item -LiteralPath $stop,$guardLog -ErrorAction SilentlyContinue
if(-not $Resume -or -not(Test-Path $tsv)){Set-Content -LiteralPath $tsv -Value "run,res,hz,scale,dpi,status,outWorkWindows,outsideWindows,zeroWindows,clippedWindows,overlapWindows,clipTotal,details" -Encoding UTF8}
function Log([string]$s){$line="{0:o} {1}" -f (Get-Date),$s;Add-Content -LiteralPath $log -Value $line -Encoding UTF8;Write-Host $line}
function Touch-Heartbeat {Set-Content -LiteralPath $heartbeat -Value ((Get-Date).ToString('o')) -Encoding ascii}
function Restore-OriginalModeAndScale($original,$origDpi){
 $cur=Set-DisplayModeVerified $original 5
 Start-Sleep -Milliseconds 500
 $dpi=Get-MonitorDpi
 if($dpi -ne $origDpi){$null=Set-DpiScalePercent $targetScale 5;$dpi=Get-MonitorDpi}
 return [pscustomobject]@{Mode=$cur;Dpi=$dpi;Ok=((Test-SameDisplayMode $cur $original) -and ($dpi -eq $origDpi))}
}
function Parse-Inspect([string]$path){
 $res=@()
 if(-not $path -or -not(Test-Path $path)){return $res}
 $lines=Get-Content -LiteralPath $path
 $map=@{}
 foreach($l in $lines){
  if($l -match '^\[([^\]]+)\] dpi=(\d+)\t'){ $n=$matches[1]; if(-not $map.ContainsKey($n)){$map[$n]=[ordered]@{name=$n;dpi=$matches[2]}}; if($l -match 'client=([^\t]+)'){$map[$n].client=$matches[1]}; if($l -match 'outWork=(\d)'){$map[$n].outWork=[int]$matches[1]}; if($l -match 'outWorkPx=([^\t]+)'){$map[$n].outWorkPx=$matches[1]}; if($l -match 'controls=(\d+)'){$map[$n].controls=[int]$matches[1]} }
  elseif($l -match '^\[([^\]]+)\] FLAGS\t(.*)$'){ $n=$matches[1]; $f=@{}; foreach($p in ($matches[2] -split "`t")){if($p -match '^([^=]+)=(.+)$'){$f[$matches[1]]=[int]$matches[2]}}; if(-not $map.ContainsKey($n)){$map[$n]=[ordered]@{name=$n}}; $map[$n].flags=$f; $map[$n].clipTotal=$f['clippedText'] }
 }
 foreach($k in $map.Keys){$res+=[pscustomobject]$map[$k]}
 return $res
}
function Save-CaseSummary([string]$tag,[int]$w,[int]$h,[int]$hz,[int]$pct,[int]$dpi,[string]$status,[string]$inspectPath){
 $wins=Parse-Inspect $inspectPath
 $ow=@($wins|Where-Object{$_.outWork -eq 1}|ForEach-Object{$_.name})
 $out=@($wins|Where-Object{$_.flags -and $_.flags['outsideControls'] -gt 0}|ForEach-Object{$_.name})
 $zero=@($wins|Where-Object{$_.flags -and $_.flags['zeroControls'] -gt 0}|ForEach-Object{$_.name})
 $clip=@($wins|Where-Object{$_.flags -and $_.flags['clippedText'] -gt 0}|ForEach-Object{$_.name})
 $ov=@($wins|Where-Object{$_.flags -and $_.flags['overlappingPairs'] -gt 0}|ForEach-Object{$_.name})
 $clipTotal=($wins|ForEach-Object{if($_.clipTotal){[int]$_.clipTotal}else{0}}|Measure-Object -Sum).Sum
 if($null -eq $clipTotal){$clipTotal=0}
 $details=@()
 foreach($win in $wins){
  if($win.outWork -eq 1){$details+="$($win.name)=outWork[$($win.outWorkPx)]"}
  if($win.flags -and $win.flags['outsideControls'] -gt 0){$details+="$($win.name)=outside($($win.flags['outsideControls']))"}
  if($win.flags -and $win.flags['clippedText'] -gt 0){$details+="$($win.name)=clip($($win.flags['clippedText']))"}
 }
 $detailText=(($details -join '; ') -replace '"','""')
 $row=@($tag,"${w}x${h}",$hz,$pct,$dpi,$status,($ow -join '|'),($out -join '|'),($zero -join '|'),($clip -join '|'),($ov -join '|'),$clipTotal,$detailText)
 Add-Content -LiteralPath $tsv -Value ($row -join ',') -Encoding UTF8
 Log ("CASE_SUMMARY run={0} res={1}x{2} hz={3} scale={4} dpi={5} status={6} outWorkWindows={7} outsideControls={8} clippedTextControls={9} clippedWindows={10}" -f $tag,$w,$h,$hz,$pct,$dpi,$status,$ow.Count,$out.Count,$clipTotal,$clip.Count)
}
function Invoke-Probe([string]$tag,[int]$w,[int]$h,[int]$hz,[int]$pct,[int]$dpi){
 $stdout=Join-Path $run ("probe-"+($tag -replace '[\\/@]','_')+"-out.txt")
 $stderr=Join-Path $run ("probe-"+($tag -replace '[\\/@]','_')+"-err.txt")
 $child=Start-Process powershell.exe -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$probe`"",'-RunName',"matrix\$tag",'-CaptureSubdir',"matrix\$tag") -PassThru -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr
 $null=$child.Handle
 while(-not $child.HasExited){Touch-Heartbeat;Start-Sleep -Milliseconds 1000}
 $probeOk=(Test-Path $stdout) -and [bool](Select-String -LiteralPath $stdout -Pattern '^DPI_BASELINE=OK$' -Quiet)
 $status=if($child.ExitCode -eq 0 -and $probeOk){'PASS'}else{'FAIL'}
 $inspect="$(Join-Path $root "target\dpi-fix-v012\matrix\$tag\inspect.txt")"
 Save-CaseSummary $tag $w $h $hz $pct $dpi $status $inspect
 if($status -ne 'PASS' -and (Test-Path $stderr)){Get-Content $stderr | Select-Object -Last 12 | ForEach-Object {Log "STDERR($tag) $_"}}
 return $status
}
function Select-BaseHz([int]$w,[int]$h){
 $freqs=@([DisplayModeV012]::Supported($w,$h) -split ',' | Where-Object {$_ -ne ''} | ForEach-Object {[int]$_} | Sort-Object)
 if($freqs.Count -eq 0){return $null}
 if($freqs -contains 60){return 60}
 if($freqs -contains 100){return 100}
 return $freqs[0]
}
function Test-OnlyRes([int]$w,[int]$h){ if($OnlyRes.Count -eq 0){return $true}; return ($OnlyRes -contains "${w}x${h}") }
$original=Get-CurrentDisplayMode
$originalDpi=Get-MonitorDpi
if($original.Width -ne 3840 -or $original.Height -ne 2160 -or $original.RefreshRate -ne 60){throw "Modo original inesperado: $($original.Text()). Nada foi alterado."}
if($originalDpi -ne 216){throw "Escala original inesperada: ${originalDpi} DPI. Nada foi alterado."}
$origScale=Get-DpiScaleInfo
if($origScale.CurrentPercent -ne 225){throw "Percentual original inesperado: $($origScale.CurrentPercent)%. Nada foi alterado."}
$backupData=$original | Select-Object *
$backupData | Add-Member -NotePropertyName Dpi -NotePropertyValue $originalDpi
$backupData | Add-Member -NotePropertyName ScalePercent -NotePropertyValue 225
$backupData | ConvertTo-Json | Set-Content -LiteralPath $backup -Encoding UTF8
Log "ORIGINAL $($original.Text()) dpi=$originalDpi scale=225% stage=$Stage"
Touch-Heartbeat
$deadline=(Get-Date).AddMinutes(50)
$guard=$null
$overall=0
$cases=0
$fails=0
$limitations=0
try{
 $guard=Start-Process powershell.exe -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$guardScript`"",'-Backup',"`"$backup`"",'-Heartbeat',"`"$heartbeat`"",'-Stop',"`"$stop`"",'-Log',"`"$guardLog`"",'-StaleSeconds','20','-Deadline',"`"$($deadline.ToString('o'))`"") -PassThru -WindowStyle Hidden
 Start-Sleep -Milliseconds 800
 if($guard.HasExited){throw 'Watchdog independente nao iniciou.'}
 Log "GUARD_STARTED pid=$($guard.Id) deadline=$($deadline.ToString('o'))"

 if($Stage -eq 'ranges' -or $Stage -eq 'all'){
  foreach($spec in $resolutions){
   $w=[int]$spec[0];$h=[int]$spec[1]
   if(-not(Test-OnlyRes $w $h)){continue}
   Touch-Heartbeat
   $hz=Select-BaseHz $w $h
   if($null -eq $hz){Log "RANGE_SKIP ${w}x${h} sem modo suportado";continue}
   try{
    $target=[pscustomobject]@{Width=$w;Height=$h;RefreshRate=$hz;BitsPerPixel=32}
    $applied=Set-DisplayModeVerified $target
    Start-Sleep -Milliseconds 600
    $si=Get-DpiScaleInfo
    Log ("RANGE_RES res={0}x{1} hz={2} auto={3}% rec={4}% min={5}% max={6}% dpi={7}" -f $w,$h,$hz,$si.CurrentPercent,$si.RecommendedPercent,$si.MinPercent,$si.MaxPercent,(Get-MonitorDpi))
   }catch{Log "RANGE_FAIL ${w}x${h} $($_.Exception.Message)";$overall=1}
  }
 }

 if($Stage -eq 'matrix' -or $Stage -eq 'all'){
  foreach($spec in $resolutions){
   $w=[int]$spec[0];$h=[int]$spec[1]
   if(-not(Test-OnlyRes $w $h)){continue}
   Touch-Heartbeat
   $hz=Select-BaseHz $w $h
   if($null -eq $hz){Log "MATRIX_RES_UNSUPPORTED ${w}x${h}";$limitations++;continue}
   $freqs=[DisplayModeV012]::Supported($w,$h)
   Log "MATRIX_RES_BEGIN res=${w}x${h} hz=$hz supportedHz=$freqs"
   try{
    $target=[pscustomobject]@{Width=$w;Height=$h;RefreshRate=$hz;BitsPerPixel=32}
    $null=Set-DisplayModeVerified $target
    Start-Sleep -Milliseconds 600
   }catch{Log "MATRIX_MODE_FAIL ${w}x${h}@${hz} $($_.Exception.Message)";$overall=1;continue}
   $si=Get-DpiScaleInfo
   Log ("MATRIX_RANGE res={0}x{1} hz={2} auto={3}% rec={4}% range={5}-{6}%" -f $w,$h,$hz,$si.CurrentPercent,$si.RecommendedPercent,$si.MinPercent,$si.MaxPercent)
   foreach($pct in $allScales){
    if($OnlyScales.Count -gt 0 -and ($OnlyScales -notcontains $pct)){continue}
    Touch-Heartbeat
    $tag="r${w}x${h}_hz${hz}_s${pct}"
    if($pct -lt $si.MinPercent -or $pct -gt $si.MaxPercent){
     Log "MATRIX_LIMITATION res=${w}x${h} hz=$hz scale=${pct} status=WINDOWS_UNSUPPORTED range=$($si.MinPercent)-$($si.MaxPercent)%"
     $limitations++
     Save-CaseSummary $tag $w $h $hz $pct 0 'WINDOWS_UNSUPPORTED' ''
     continue
    }
    if($Resume -and (Test-Path (Join-Path $run "probe-$($tag -replace '[\\/@]','_')-out.txt")) -and (Select-String -LiteralPath (Join-Path $run "probe-$($tag -replace '[\\/@]','_')-out.txt") -Pattern '^DPI_BASELINE=OK$' -Quiet)){
     Log "MATRIX_SKIP_EXISTING $tag"
     continue
    }
    try{
     $forced=Set-DpiScalePercent $pct 4
     $dpi=Get-MonitorDpi
     if($dpi -ne [int]($pct*96/100)){throw "DPI medido $dpi difere de $($pct*96/100) em ${w}x${h}@$pct%"}
     $cases++
     $status=Invoke-Probe $tag $w $h $hz $pct $dpi
     if($status -ne 'PASS'){$fails++;$overall=1}
     Log ("MATRIX_CASE run={0} res={1}x{2} hz={3} scale={4} dpi={5} status={6}" -f $tag,$w,$h,$hz,$pct,$dpi,$status)
    }catch{Log "MATRIX_SCALE_FAIL $tag $($_.Exception.Message)";$overall=1;$limitations++;Save-CaseSummary $tag $w $h $hz $pct 0 'SETUP_FAIL' ''}
   }
   Log "MATRIX_RES_END res=${w}x${h} hz=$hz"
  }
 }

 if($Stage -eq 'refresh' -or $Stage -eq 'all'){
  $refreshCases=@(
   @(1280,720,120,100),@(1280,720,144,100),
   @(1366,768,120,100),
   @(1600,900,120,125),
   @(1920,1080,100,100),@(1920,1080,120,100),@(1920,1080,144,100),
   @(2560,1440,119,125),@(2560,1440,144,125),
   @(3840,2160,120,225),@(3840,2160,144,225)
  )
  foreach($rc in $refreshCases){
   $w=[int]$rc[0];$h=[int]$rc[1];$hz=[int]$rc[2];$pct=[int]$rc[3]
   if(-not(Test-OnlyRes $w $h)){continue}
   Touch-Heartbeat
   $tag="refresh_r${w}x${h}_hz${hz}_s${pct}"
   $probeOut=Join-Path $run ("probe-"+($tag -replace '[\\/@]','_')+"-out.txt")
   if($Resume -and (Test-Path $probeOut) -and [bool](Select-String -LiteralPath $probeOut -Pattern '^DPI_BASELINE=OK$' -Quiet)){Log "REFRESH_SKIP_EXISTING $tag";continue}
   $freqs=@([DisplayModeV012]::Supported($w,$h) -split ',' | Where-Object {$_ -ne ''} | ForEach-Object {[int]$_})
   if($freqs -notcontains $hz){Log "REFRESH_LIMITATION res=${w}x${h} hz=$hz status=FREQUENCY_UNSUPPORTED supported=$($freqs -join ',')";$limitations++;continue}
   try{$target=[pscustomobject]@{Width=$w;Height=$h;RefreshRate=$hz;BitsPerPixel=32};$null=Set-DisplayModeVerified $target;Start-Sleep -Milliseconds 600}catch{Log "REFRESH_MODE_FAIL $tag $($_.Exception.Message)";$overall=1;continue}
   $si=Get-DpiScaleInfo
   if($pct -lt $si.MinPercent -or $pct -gt $si.MaxPercent){Log "REFRESH_LIMITATION res=${w}x${h} hz=$hz scale=${pct} status=WINDOWS_UNSUPPORTED range=$($si.MinPercent)-$($si.MaxPercent)%";$limitations++;continue}
   try{
    $null=Set-DpiScalePercent $pct 4
    $dpi=Get-MonitorDpi
    if($dpi -ne [int]($pct*96/100)){throw "DPI medido $dpi difere de $($pct*96/100)"}
    $cases++
    $status=Invoke-Probe $tag $w $h $hz $pct $dpi
    if($status -ne 'PASS'){$fails++;$overall=1}
    Log ("REFRESH_CASE run={0} res={1}x{2} hz={3} scale={4} dpi={5} status={6}" -f $tag,$w,$h,$hz,$pct,$dpi,$status)
   }catch{Log "REFRESH_SETUP_FAIL $tag $($_.Exception.Message)";$overall=1}
  }
 }
}finally{
 Touch-Heartbeat
 Log 'FINALLY_RESTORE_BEGIN'
 try{$r=Restore-OriginalModeAndScale $original $originalDpi;Log "FINALLY_CURRENT current=$($r.Mode.Text()) dpi=$($r.Dpi) ok=$($r.Ok)";if(-not $r.Ok){$overall=1}}catch{Log "FINALLY_RESTORE_FAIL $($_.Exception.Message)";$overall=1}
 Set-Content -LiteralPath $stop -Value 'stop' -Encoding ascii
 if($guard){if(-not $guard.WaitForExit(8000)){Stop-Process -Id $guard.Id -Force -ErrorAction SilentlyContinue}}
 $final=Get-CurrentDisplayMode
 $finalDpi=Get-MonitorDpi
 $finalScale=Get-DpiScaleInfo
 $ok=(Test-SameDisplayMode $final $original) -and ($finalDpi -eq $originalDpi) -and ($finalScale.CurrentPercent -eq 225)
 Log "FINAL current=$($final.Text()) dpi=$finalDpi scale=$($finalScale.CurrentPercent)% original=$($original.Text()) dpi=$originalDpi scale=225% match=$ok"
 if(-not $ok){$overall=1}
 if(Test-Path $guardLog){Get-Content $guardLog | ForEach-Object {Log "GUARD $_"}}
 Log "MATRIX_FINISHED stage=$Stage cases=$cases fails=$fails limitations=$limitations overall=$overall"
}
if($overall -ne 0){exit 1}
Write-Output "MATRIX_STAGE=$Stage OK CASES=$cases FAILS=$fails LIMITATIONS=$limitations RESTORED=3840x2160@60Hz/225%"

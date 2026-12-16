param(
  [int]$BatchChars = 3200,
  [int]$DelayMs = 450,
  [int]$MaxRetries = 4,
  [string[]]$OnlyLanguages = @()
)
$ErrorActionPreference = 'Stop'
$root = 'C:\Users\AndreLL\Documents\FluxoDM-Chat'
$localeDir = Join-Path $root 'locales'
$sourcePath = Join-Path $localeDir 'en.json'
$source = Get-Content -LiteralPath $sourcePath -Raw -Encoding UTF8 | ConvertFrom-Json
$keys = @($source.PSObject.Properties.Name)
$languages = @(
  'ar','bs','nl-BE','bg','zh-CN','zh-TW','cs','de','da','es','et','fa','fi','fr',
  'ka','el','hi','hu','id','it','he','ja','ko','mn','ms','nl','nb','pl','pt','pt-BR',
  'ro','ru','sk','sr','sv','th','tr','vi'
)
if($OnlyLanguages.Count -gt 0){$languages=@($languages|Where-Object {$OnlyLanguages -contains $_})}
$preserve = @('FluxoDM','BitTorrent','HTTP','HTTPS','Magnet','GitHub','Windows','KiB/s','Ctrl','Shift','Ctrl+N','F3','PIX','PayPal','URL','ETag','TLS','JSON','QR')
$encoding = [System.Text.UTF8Encoding]::new($false)
$metaPath = Join-Path $root 'translation-progress-google.json'
$progress = [ordered]@{ service='Google Translate public Chrome translation endpoint'; source='en'; updated=(Get-Date).ToString('o'); completed=@{}; notes='Machine translation draft; must be reviewed by native speakers. Existing non-English values were preserved.' }
if(Test-Path $metaPath){try{$old=Get-Content $metaPath -Raw -Encoding UTF8|ConvertFrom-Json;foreach($p in $old.completed.PSObject.Properties){$progress.completed[$p.Name]=$p.Value}}catch{}}
function Save-Progress {
  $progress.updated=(Get-Date).ToString('o')
  [IO.File]::WriteAllText($metaPath,($progress|ConvertTo-Json -Depth 20),$encoding)
}
function Protect-Text([string]$text) {
  $tokens=[System.Collections.Generic.List[object]]::new()
  $i=0
  $v=[regex]::Replace($text,'\{[^{}\r\n]+\}|\r\n|\n|\r|\t',{
    param($m)
    $token='ZXQHOLD'+$i.ToString('D4')+'ZXQ'
    $tokens.Add([pscustomobject]@{token=$token;value=$m.Value})
    $i++
    return $token
  })
  foreach($term in $preserve){
    $escaped=[regex]::Escape($term)
    $v=[regex]::Replace($v,$escaped,{
      param($m)
      $token='ZXQHOLD'+$i.ToString('D4')+'ZXQ'
      $tokens.Add([pscustomobject]@{token=$token;value=$m.Value})
      $i++
      return $token
    },[System.Text.RegularExpressions.RegexOptions]::IgnoreCase)
  }
  return ,@($v,$tokens)
}
function Restore-Text([string]$text,$tokens) {
  foreach($item in $tokens){$text=$text.Replace($item.token,[string]$item.value)}
  return $text
}
function Translate-Chunk([string]$target,[string[]]$texts) {
  $protected=@()
  foreach($text in $texts){$protected+=,(Protect-Text $text)}
  $joined=($protected|ForEach-Object { [string]$_[0] }) -join 'ZXQITEMZXQ'
  $uri='https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl=en&tl='+[uri]::EscapeDataString($target)+'&q='+[uri]::EscapeDataString($joined)
  $translated=$null
  for($attempt=1;$attempt -le $MaxRetries;$attempt++){
    try{
      $translated=Invoke-RestMethod -Uri $uri -Method Get -TimeoutSec 30 -Headers @{'User-Agent'='Mozilla/5.0'}
      break
    }catch{
      if($attempt -eq $MaxRetries){throw}
      Start-Sleep -Seconds ([Math]::Min(12,2*$attempt))
    }
  }
  if($translated -isnot [string]){$translated=[string]$translated}
  $parts=@($translated -split 'ZXQITEMZXQ',0,'SimpleMatch')
  if($parts.Count -ne $texts.Count){
    throw "Delimiter mismatch for $target (expected $($texts.Count), got $($parts.Count)); original strings preserved."
  }
  $result=@()
  for($j=0;$j -lt $parts.Count;$j++){
    $restored=Restore-Text $parts[$j] $protected[$j][1]
    if([string]::IsNullOrWhiteSpace($restored)){throw "Empty translation for $target"}
    foreach($item in $protected[$j][1]){
      if(-not $restored.Contains([string]$item.value)){throw "Protected token lost in $target"}
    }
    $result+=,$restored.Trim()
  }
  return ,$result
}
$done=0
foreach($code in $languages){
  $file=Join-Path $localeDir ($code+'.json')
  $catalog=Get-Content -LiteralPath $file -Raw -Encoding UTF8|ConvertFrom-Json
  $pending=@()
  foreach($key in $keys){
    $prop=$catalog.PSObject.Properties[$key]
    if($null -eq $prop -or $prop.Value -isnot [string] -or [string]::IsNullOrWhiteSpace($prop.Value)){
      if($null -ne $prop){$prop.Value=[string]$source.$key}
      continue
    }
    if($prop.Value -ceq [string]$source.$key){$pending+=,$key}
  }
  if($pending.Count -eq 0){Write-Output "$code : already has no exact-English fallback";continue}
  $target=$code
  if($code -eq 'nl-BE' -or $code -eq 'nl'){$target='nl'}
  if($code -eq 'pt-BR'){$target='pt'}
  $translatedCount=0
  $cursor=0
  while($cursor -lt $pending.Count){
    $batchKeys=[System.Collections.Generic.List[string]]::new()
    $batchTexts=[System.Collections.Generic.List[string]]::new()
    $size=0
    while($cursor -lt $pending.Count){
      $key=$pending[$cursor]
      $value=[string]$source.$key
      $candidate=$size+$value.Length+11
      if($batchKeys.Count -gt 0 -and $candidate -gt $BatchChars){break}
      $batchKeys.Add($key);$batchTexts.Add($value);$size=$candidate;$cursor++
    }
    $results=Translate-Chunk $target $batchTexts.ToArray()
    for($j=0;$j -lt $batchKeys.Count;$j++){
      $key=$batchKeys[$j]
      $prop=$catalog.PSObject.Properties[$key]
      $prop.Value=[string]$results[$j]
    }
    $translatedCount+=$batchKeys.Count
    # Checkpoint after every successful batch; a network interruption never loses earlier work.
    [IO.File]::WriteAllText($file,($catalog|ConvertTo-Json -Depth 30),$encoding)
    Write-Output "$code : $translatedCount / $($pending.Count) translated"
    Start-Sleep -Milliseconds $DelayMs
  }
  $progress.completed[$code]=[ordered]@{ translated=$translatedCount; total=$keys.Count; fallback_remaining=($keys.Count-$pending.Count-$translatedCount); finished=(Get-Date).ToString('o') }
  Save-Progress
  $done++
  Write-Output "FINISHED $code"
}
Write-Output "Finished $done locale catalogs. Metadata: $metaPath"

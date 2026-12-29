$newest=Get-ChildItem -Recurse -File (Join-Path $root 'src'),(Join-Path $root 'locales'),(Join-Path $root 'help') | Where-Object { $_.Extension -ne '.html' } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
foreach($name in @('Cargo.toml','Cargo.lock','build.rs')){$item=Get-Item (Join-Path $root $name); if($item.LastWriteTime -gt $newest.LastWriteTime){$newest=$item}}
$exeInfo=Get-Item (Join-Path $release 'fluxodm.exe')
if($exeInfo.LastWriteTime -lt $newest.LastWriteTime){throw "fluxodm.exe is older than $($newest.FullName); rebuild required"}
foreach($file in @('fluxodm.exe','fluxodm-native-host.exe')){if(-not(Test-Path (Join-Path $release $file))){throw "Missing release file: $file"}}
if(-not(Test-Path (Join-Path $release 'help\pt-BR\index.html'))){throw 'Offline help missing'}
$versionLine = Select-String -LiteralPath (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+(?:\.[0-9]+)?)"\s*$' | Select-Object -First 1
if(-not $versionLine){throw 'Cannot read numeric package version from Cargo.toml'}
$packageVersion = $versionLine.Matches[0].Groups[1].Value
if($packageVersion -ne '0.2.2'){throw 'FlowDM 0.2.2 packaging requires Cargo.toml version 0.2.2'}
$extensionManifest = Get-Content (Join-Path $root 'browser-extension\manifest.json') -Raw | ConvertFrom-Json
if($extensionManifest.version -ne $packageVersion){throw "Browser extension version '$($extensionManifest.version)' differs from Cargo version '$packageVersion'"}
function Normalize-ResourceVersion([string]$value) {
  if([string]::IsNullOrWhiteSpace($value)){return ''}
  $trimmed=$value.Trim()
  if($trimmed -eq $packageVersion){return $packageVersion}
  if($trimmed -eq "$packageVersion.0"){return $packageVersion}
  return $trimmed
}
foreach($spec in @(
  @{File='fluxodm.exe';Product='FlowDM';Description=('FlowDM ' + [char]0x2014 + ' gerenciador de downloads')},
  @{File='fluxodm-native-host.exe';Product='FlowDM Native Host';Description='FlowDM browser integration host'}
)){
  $binary=Join-Path $release $spec.File
  $info=[Diagnostics.FileVersionInfo]::GetVersionInfo($binary)
  if((Normalize-ResourceVersion $info.FileVersion) -ne $packageVersion){throw "$($spec.File) FileVersion is missing or differs from Cargo version ${packageVersion}: '$($info.FileVersion)'"}
  if((Normalize-ResourceVersion $info.ProductVersion) -ne $packageVersion){throw "$($spec.File) ProductVersion is missing or differs from Cargo version ${packageVersion}: '$($info.ProductVersion)'"}
  if([string]::IsNullOrWhiteSpace($info.ProductName) -or $info.ProductName.Trim() -ne $spec.Product){throw "$($spec.File) ProductName is missing or incorrect: '$($info.ProductName)'"}
  if([string]::IsNullOrWhiteSpace($info.FileDescription) -or $info.FileDescription.Trim() -ne $spec.Description){throw "$($spec.File) FileDescription is missing or incorrect: '$($info.FileDescription)'"}
  if($info.OriginalFilename.Trim() -ne $spec.File){throw "$($spec.File) OriginalFilename is missing or incorrect: '$($info.OriginalFilename)'"}
}

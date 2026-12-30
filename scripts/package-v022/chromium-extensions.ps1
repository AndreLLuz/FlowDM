function New-StoreExtensionZip([string]$storeName) {
  $stage = Join-Path $targetDir ("extension-store-" + $storeName + "-" + [Guid]::NewGuid().ToString("N"))
  $storeZip = Join-Path $dist ("FlowDM-Extension-" + $storeName + "-0.2.2.zip")
  try {
    Copy-Item (Join-Path $root 'browser-extension') $stage -Recurse
    $manifestPath = Join-Path $stage 'manifest.json'
    $manifestText = [IO.File]::ReadAllText($manifestPath, [Text.UTF8Encoding]::new($false, $true))
    $manifest = $manifestText | ConvertFrom-Json
    if($manifest.version -ne $packageVersion){throw "$storeName extension manifest version mismatch"}
    if($manifest.PSObject.Properties.Name -contains 'key') {
      $manifest.PSObject.Properties.Remove('key')
      $json = ConvertTo-Json -InputObject $manifest -Depth 100
      [IO.File]::WriteAllText($manifestPath, $json + "`n", [Text.UTF8Encoding]::new($false))
    }
    $validatedManifestText = [IO.File]::ReadAllText($manifestPath, [Text.UTF8Encoding]::new($false, $true))
    $validatedManifest = $validatedManifestText | ConvertFrom-Json
    if($validatedManifest.version -ne $packageVersion -or ($validatedManifest.PSObject.Properties.Name -contains 'key')) {
      throw "$storeName extension ZIP manifest failed version/key validation"
    }
    foreach($textFile in Get-ChildItem $stage -Recurse -File | Where-Object { $_.Extension -in @('.json','.js','.html','.css','.svg','.txt') }) {
      [void]([Text.UTF8Encoding]::new($false, $true).GetString([IO.File]::ReadAllBytes($textFile.FullName)))
      $relative = $textFile.FullName.Substring($stage.Length).TrimStart('\')
      $sourcePath = Join-Path (Join-Path $root 'browser-extension') $relative
      if($relative -ne 'manifest.json' -and (Get-FileHash $textFile.FullName -Algorithm SHA256).Hash -ne (Get-FileHash $sourcePath -Algorithm SHA256).Hash) {
        throw "$storeName ZIP changed extension text/UTF-8 file: $relative"
      }
    }
    New-PackageZip $stage $storeZip
    $archive = [IO.Compression.ZipFile]::OpenRead($storeZip)
    try {
      $entry = $archive.GetEntry('manifest.json')
      if(-not $entry){throw "$storeName ZIP has no root manifest.json"}
      $reader = New-Object IO.StreamReader($entry.Open(), [Text.UTF8Encoding]::new($false, $true))
      try { $zipManifest = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
      if($zipManifest.version -ne $packageVersion -or ($zipManifest.PSObject.Properties.Name -contains 'key')) {
        throw "$storeName ZIP manifest failed final validation"
      }
      $paths = @($archive.Entries | ForEach-Object { $_.FullName })
      if(@($paths | Where-Object { $_ -match '\\' }).Count){throw "$storeName ZIP has illegal path separators"}
      if($paths -notcontains 'background.js' -or $paths -notcontains 'popup.html' -or $paths -notcontains 'popup.js') {
        throw "$storeName ZIP is missing extension files or localized UTF-8 content"
      }
    } finally { $archive.Dispose() }
    return $storeZip
  } finally {
    if(Test-Path -LiteralPath $stage){
      $resolvedStage=(Resolve-Path -LiteralPath $stage).Path
      if((Split-Path -Parent $resolvedStage) -ne (Resolve-Path -LiteralPath $targetDir).Path -or (Get-Item -LiteralPath $resolvedStage).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Unexpected extension staging directory'}
      Remove-Item -LiteralPath $resolvedStage -Recurse -Force
    }
  }
}
$chromeStoreZip = New-StoreExtensionZip 'Chrome'
$edgeStoreZip = Join-Path $dist 'FlowDM-Extension-Edge-0.2.2.zip'
$operaStoreZip = Join-Path $dist 'FlowDM-Extension-Opera-0.2.2.zip'
$chromeStoreZip = Join-Path $dist 'FlowDM-Extension-Chrome-0.2.2.zip'
Copy-Item -LiteralPath $chromeStoreZip -Destination $edgeStoreZip -Force
Copy-Item -LiteralPath $chromeStoreZip -Destination $operaStoreZip -Force
$edgeArchive = [IO.Compression.ZipFile]::OpenRead($edgeStoreZip)
try {
  $entry = $edgeArchive.GetEntry('manifest.json')
  $reader = New-Object IO.StreamReader($entry.Open(), [Text.UTF8Encoding]::new($false, $true))
  try { $edgeManifest = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
  if($edgeManifest.version -ne $packageVersion -or ($edgeManifest.PSObject.Properties.Name -contains 'key')) {
    throw 'Edge Add-ons ZIP manifest failed final validation'
  }
} finally { $edgeArchive.Dispose() }

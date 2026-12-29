$firefoxStage=Join-Path $targetDir ("extension-firefox-" + [Guid]::NewGuid().ToString("N"))
$firefoxZip=Join-Path $dist 'FlowDM-Extension-Firefox-0.2.2.zip'
try {
  Push-Location $root
  try { node scripts\build-firefox-extension.cjs $firefoxStage; if($LASTEXITCODE -ne 0){throw 'Firefox extension build failed'} }
  finally { Pop-Location }
  $firefoxManifest=Get-Content (Join-Path $firefoxStage 'manifest.json') -Raw | ConvertFrom-Json
  if($firefoxManifest.version -ne $packageVersion -or -not $firefoxManifest.browser_specific_settings.gecko.id){throw 'Firefox manifest version/ID validation failed'}
  if(Test-Path $firefoxZip){throw "Refusing to overwrite existing Firefox extension ZIP: $firefoxZip"}
  [IO.Compression.ZipFile]::CreateFromDirectory($firefoxStage,$firefoxZip,[IO.Compression.CompressionLevel]::Optimal,$false)
  $firefoxArchive=[IO.Compression.ZipFile]::OpenRead($firefoxZip)
  try {
    $entry=$firefoxArchive.GetEntry('manifest.json')
    if(-not $entry){throw 'Firefox ZIP has no root manifest.json'}
    $reader=New-Object IO.StreamReader($entry.Open(),[Text.UTF8Encoding]::new($false,$true))
    try { $zipFirefoxManifest=$reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
    if($zipFirefoxManifest.version -ne $packageVersion -or -not $zipFirefoxManifest.browser_specific_settings.gecko.id){throw 'Firefox ZIP manifest failed final validation'}
  } finally { $firefoxArchive.Dispose() }
} finally { if(Test-Path $firefoxStage){Remove-Item -LiteralPath $firefoxStage -Recurse -Force} }

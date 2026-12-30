# Package the exact Firefox variant already staged for the portable and installer.
$firefoxZip=Join-Path $dist 'FlowDM-Extension-Firefox-0.2.3.zip'
New-PackageZip $firefoxStage $firefoxZip

function Get-ArchiveEntryHash($archive,[string]$name) {
  $entry=$archive.GetEntry($name)
  if(-not $entry){throw "Missing package entry: $name"}
  $stream=$entry.Open()
  try { return (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
  finally { $stream.Dispose() }
}

$firefoxArchive=[IO.Compression.ZipFile]::OpenRead($firefoxZip)
try {
  $portableArchive=[IO.Compression.ZipFile]::OpenRead($zip)
  try {
    $files=@(Get-ChildItem -LiteralPath $firefoxStage -Recurse -File)
    $portableFiles=@($portableArchive.Entries | Where-Object { $_.FullName.StartsWith('browser-extension-firefox/',[StringComparison]::Ordinal) })
    if($firefoxArchive.Entries.Count -ne $files.Count -or $portableFiles.Count -ne $files.Count){
      throw 'Firefox package file count differs from installer stage'
    }
    foreach($file in $files){
      $relative=$file.FullName.Substring($firefoxStage.Length).TrimStart('\').Replace('\','/')
      $expected=(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
      if((Get-ArchiveEntryHash $firefoxArchive $relative) -ne $expected -or (Get-ArchiveEntryHash $portableArchive "browser-extension-firefox/$relative") -ne $expected){
        throw "Firefox package content differs from installer stage: $relative"
      }
    }
  } finally { $portableArchive.Dispose() }
} finally { $firefoxArchive.Dispose() }

$zip=Join-Path $dist 'FlowDM-Portable-0.2.2-x64.zip'
if(Test-Path $zip){Remove-Item $zip -Force}
$flag=Join-Path $portable 'portable.flag'
New-Item -ItemType File $flag | Out-Null
Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem
try {
  $fs=[IO.File]::Create($zip)
  $za=New-Object IO.Compression.ZipArchive($fs,[IO.Compression.ZipArchiveMode]::Create)
  try {
    foreach($item in Get-ChildItem $portable -Recurse -File){
      $rel=$item.FullName.Substring($portable.Length).TrimStart('\').Replace('\','/')
      [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($za,$item.FullName,$rel,[IO.Compression.CompressionLevel]::Optimal)
    }
  } finally { $za.Dispose(); $fs.Dispose() }
} finally { Remove-Item -LiteralPath $flag }
$zr=[IO.Compression.ZipFile]::OpenRead($zip)
try { $names=@($zr.Entries | ForEach-Object { $_.FullName }) } finally { $zr.Dispose() }
if($names -notcontains 'portable.flag'){throw 'ZIP is missing portable.flag'}
$bad=@($names | Where-Object { $_ -match '(^|/)Data(/|$)' -or $_ -match '\.(dat|part|tmp|log|lock)$' -or $_ -match 'native-host\.json$' -or $_ -match '\\' })
if($bad.Count){throw ('ZIP contains unexpected entries: ' + ($bad -join ', '))}

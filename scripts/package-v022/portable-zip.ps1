Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem
function New-PackageZip([string]$sourceDirectory,[string]$destinationZip) {
  $sourceDirectory=(Resolve-Path -LiteralPath $sourceDirectory).Path
  $fs=[IO.File]::Open($destinationZip,[IO.FileMode]::CreateNew)
  try {
    $za=New-Object IO.Compression.ZipArchive($fs,[IO.Compression.ZipArchiveMode]::Create)
    try {
      foreach($item in Get-ChildItem -LiteralPath $sourceDirectory -Recurse -File){
        # ZIP entry separators must be '/' on both Windows PowerShell and pwsh.
        $rel=$item.FullName.Substring($sourceDirectory.Length).TrimStart('\').Replace('\','/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($za,$item.FullName,$rel,[IO.Compression.CompressionLevel]::Optimal)
      }
    } finally { $za.Dispose() }
  } finally { $fs.Dispose() }
}

$zip=Join-Path $dist 'FlowDM-Portable-0.2.3-x64.zip'
$flag=Join-Path $portable 'portable.flag'
New-Item -ItemType File $flag | Out-Null
try {
  New-PackageZip $portable $zip
} finally { Remove-Item -LiteralPath $flag }
$zr=[IO.Compression.ZipFile]::OpenRead($zip)
try { $names=@($zr.Entries | ForEach-Object { $_.FullName }) } finally { $zr.Dispose() }
if($names -notcontains 'portable.flag'){throw 'ZIP is missing portable.flag'}
if($names -notcontains 'browser-extension-firefox/manifest.json'){throw 'Portable ZIP is missing the Firefox extension'}
$bad=@($names | Where-Object { $_ -match '(^|/)Data(/|$)' -or $_ -match '\.(dat|part|tmp|log|lock)$' -or $_ -match 'native-host(?:-firefox)?\.json$' -or $_ -match '\\' })
if($bad.Count){throw ('ZIP contains unexpected entries: ' + ($bad -join ', '))}

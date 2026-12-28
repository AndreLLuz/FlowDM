param([switch]$SkipBuild, [switch]$PortableOnly, [switch]$Offline, [string]$InnoCompiler)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$targetDir=Join-Path $root 'target\flowdm-v021'
$cargoTarget=Join-Path $targetDir 'build-target'
$release=Join-Path $cargoTarget 'release'
$dist=Join-Path $targetDir 'package'
$portable=Join-Path $dist ("stage-v021-" + [Guid]::NewGuid().ToString("N"))
$issc=Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'
if(-not(Test-Path $issc)){$cmd=Get-Command ISCC.exe -ErrorAction SilentlyContinue; if($cmd){$issc=$cmd.Source}else{$issc=Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'}}
if($InnoCompiler){$issc=$InnoCompiler}
if(-not $SkipBuild){
  $offlineArgs = @()
  if($Offline){$offlineArgs += '--offline'}
  Push-Location $root
  try {
    cargo build --release --locked --bin fluxodm --bin fluxodm-native-host --target-dir $cargoTarget @offlineArgs
    if($LASTEXITCODE -ne 0){throw 'cargo build failed'}


    node scripts\build-help-v021.cjs --release-dir $release
    if($LASTEXITCODE -ne 0){throw 'offline help build failed'}
  } finally { Pop-Location }
}
$newest=Get-ChildItem -Recurse -File (Join-Path $root 'src'),(Join-Path $root 'locales'),(Join-Path $root 'help') | Where-Object { $_.Extension -ne '.html' } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
foreach($name in @('Cargo.toml','Cargo.lock','build.rs')){$item=Get-Item (Join-Path $root $name); if($item.LastWriteTime -gt $newest.LastWriteTime){$newest=$item}}
$exeInfo=Get-Item (Join-Path $release 'fluxodm.exe')
if($exeInfo.LastWriteTime -lt $newest.LastWriteTime){throw "fluxodm.exe is older than $($newest.FullName); rebuild required"}
foreach($file in @('fluxodm.exe','fluxodm-native-host.exe')){if(-not(Test-Path (Join-Path $release $file))){throw "Missing release file: $file"}}
if(-not(Test-Path (Join-Path $release 'help\pt-BR\index.html'))){throw 'Offline help missing'}
$versionLine = Select-String -LiteralPath (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+(?:\.[0-9]+)?)"\s*$' | Select-Object -First 1
if(-not $versionLine){throw 'Cannot read numeric package version from Cargo.toml'}
$packageVersion = $versionLine.Matches[0].Groups[1].Value
if($packageVersion -ne '0.2.1'){throw 'FlowDM 0.2.1 packaging requires Cargo.toml version 0.2.1'}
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
New-Item -ItemType Directory -Force $dist | Out-Null
$releaseNotes=Join-Path $dist 'FlowDM-Release-0.2.1.md'
Copy-Item (Join-Path $root 'docs\release-v0.2.1.md') $releaseNotes -Force
$runtime = Join-Path $dist 'vc_redist.x64.exe'
if (-not $PortableOnly) {
  if (-not (Test-Path $runtime)) {
    Invoke-WebRequest -Uri 'https://aka.ms/vc14/vc_redist.x64.exe' -OutFile $runtime
  }
  $signature = Get-AuthenticodeSignature -LiteralPath $runtime
  if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'CN=Microsoft Corporation(?:,|$)') {
    throw 'Invalid Microsoft Visual C++ Redistributable signature'
  }
}

New-Item -ItemType Directory -Force $portable | Out-Null
Copy-Item (Join-Path $release 'fluxodm.exe') $portable
Copy-Item (Join-Path $release 'fluxodm-native-host.exe') $portable
foreach($file in @('fluxodm.exe','fluxodm-native-host.exe')){
  $built=(Get-FileHash (Join-Path $release $file) -Algorithm SHA256).Hash
  $staged=(Get-FileHash (Join-Path $portable $file) -Algorithm SHA256).Hash
  if($built -ne $staged){throw "Staged $file differs from canonical release build"}
}
Copy-Item (Join-Path $root 'LICENSE') $portable
Copy-Item (Join-Path $release 'help') (Join-Path $portable 'help') -Recurse
Copy-Item (Join-Path $root 'browser-extension') (Join-Path $portable 'browser-extension') -Recurse
New-Item -ItemType Directory -Force (Join-Path $portable 'assets') | Out-Null
Copy-Item (Join-Path $root 'assets\fluxodm.ico'),(Join-Path $root 'assets\fluxodm-classic.ico') (Join-Path $portable 'assets')
$compiler=Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
& $compiler /nologo /codepage:65001 /target:winexe /reference:System.Web.Extensions.dll "/win32icon:$root\assets\fluxodm.ico" "/out:$portable\FluxoDM-Browser.exe" "$root\packaging\BrowserSetup.cs" "$root\packaging\NativeHostRegistration.cs"
if($LASTEXITCODE -ne 0){throw 'Browser setup compilation failed'}
$readme=@'
FlowDM 0.2.1 experimental | Windows x64

No ZIP portátil, extraia a pasta inteira para um local gravável. Mantenha portable.flag.
O histórico e as preferências ficam em Data ao lado do programa. Os downloads
usam a pasta Downloads do Windows e os caminhos escolhidos são absolutos.
Na versão instalada, o histórico fica no perfil do Windows.
Se o ZIP portátil não abrir devido a VCRUNTIME140.dll, instale o Visual C++
Redistributable x64 oficial: https://aka.ms/vc14/vc_redist.x64.exe

Integração opcional com navegadores
A extensão oficial está publicada na Chrome Web Store para Chrome e Brave (versão 0.1.7) e na Microsoft Edge Add-ons para Edge (versão 0.1.8). Até a atualização das versões nas lojas, o carregamento manual sem compactação da extensão 0.2.1 continua disponível.
Brave e Chrome compartilham a mesma integração: ativar ou desativar afeta ambos.
Edge usa uma integração separada.
1. Em Opções, selecione Brave e Chrome (integração compartilhada) ou Edge e clique em Ativar / atualizar.
2. Cole o endereço indicado na barra do navegador. Ative Modo do desenvolvedor.
3. Clique em Carregar sem compactação e escolha a pasta browser-extension.
4. Clique em Testar conexão na extensão. Use o botão direito sobre um link e
   escolha Baixar com FlowDM. Confirme o destino no aplicativo.
Antes de mover ou remover o portátil, desative as integrações que esta cópia registrou.
Se mudar a pasta de lugar, atualize a integração e carregue a nova pasta da extensão.
'@
[IO.File]::WriteAllText((Join-Path $portable 'LEIA-ME.txt'),$readme,[Text.UTF8Encoding]::new($true))
$zip=Join-Path $dist 'FlowDM-Portable-0.2.1-x64.zip'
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
function New-StoreExtensionZip([string]$storeName) {
  $stage = Join-Path $targetDir ("extension-store-" + $storeName + "-" + [Guid]::NewGuid().ToString("N"))
  $storeZip = Join-Path $dist ("FlowDM-Extension-" + $storeName + "-0.2.1.zip")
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
    if(Test-Path $storeZip){Remove-Item -LiteralPath $storeZip -Force}
    [IO.Compression.ZipFile]::CreateFromDirectory($stage, $storeZip, [IO.Compression.CompressionLevel]::Optimal, $false)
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
      if($paths -notcontains 'background.js' -or $paths -notcontains 'popup.html' -or $paths -notcontains 'popup.js') {
        throw "$storeName ZIP is missing extension files or localized UTF-8 content"
      }
    } finally { $archive.Dispose() }
    return $storeZip
  } finally {
    if(Test-Path $stage){Remove-Item -LiteralPath $stage -Recurse -Force}
  }
}
$chromeStoreZip = New-StoreExtensionZip 'Chrome'
$edgeStoreZip = Join-Path $dist 'FlowDM-Extension-Edge-0.2.1.zip'
$chromeStoreZip = Join-Path $dist 'FlowDM-Extension-Chrome-0.2.1.zip'
Copy-Item -LiteralPath $chromeStoreZip -Destination $edgeStoreZip -Force
$edgeArchive = [IO.Compression.ZipFile]::OpenRead($edgeStoreZip)
try {
  $entry = $edgeArchive.GetEntry('manifest.json')
  $reader = New-Object IO.StreamReader($entry.Open(), [Text.UTF8Encoding]::new($false, $true))
  try { $edgeManifest = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
  if($edgeManifest.version -ne $packageVersion -or ($edgeManifest.PSObject.Properties.Name -contains 'key')) {
    throw 'Edge Add-ons ZIP manifest failed final validation'
  }
} finally { $edgeArchive.Dispose() }

if($PortableOnly){Get-FileHash $zip,$chromeStoreZip,$edgeStoreZip -Algorithm SHA256; return}
if(-not(Test-Path $issc)){throw "Inno Setup compiler not found: $issc"}
& $issc "/DStageDir=$portable" (Join-Path $root 'packaging\FlowDM-v021.iss')
if($LASTEXITCODE -ne 0){throw "ISCC failed: $LASTEXITCODE"}
$setupInfo=[Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $dist "FlowDM-Setup-$packageVersion-x64.exe"))
if((Normalize-ResourceVersion $setupInfo.ProductVersion) -ne $packageVersion){throw "Installer ProductVersion is missing or differs from Cargo version ${packageVersion}: '$($setupInfo.ProductVersion)'"}
if($setupInfo.ProductName.Trim() -ne 'FlowDM'){throw "Installer ProductName is missing or incorrect: '$($setupInfo.ProductName)'"}
$hashes=Get-FileHash (Join-Path $dist 'FlowDM-Setup-0.2.1-x64.exe'),$zip,$chromeStoreZip,$edgeStoreZip,$releaseNotes -Algorithm SHA256
$hashes | ForEach-Object { $_.Hash.ToLowerInvariant() + '  ' + (Split-Path $_.Path -Leaf) } | Set-Content -Encoding ASCII (Join-Path $dist 'SHA256SUMS.txt')
$hashes | Format-Table Path,Hash -AutoSize
Get-Item (Join-Path $dist 'FlowDM-Setup-0.2.1-x64.exe'),$zip | Select Name,Length

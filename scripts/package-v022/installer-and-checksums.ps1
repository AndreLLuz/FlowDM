if(-not(Test-Path $issc)){throw "Inno Setup compiler not found: $issc"}
$issSource=Join-Path $root 'packaging\FlowDM-v022.iss'
$issTemp=Join-Path $root ('packaging\FlowDM-v022-' + [Guid]::NewGuid().ToString('N') + '.iss')
$issText=[IO.File]::ReadAllText($issSource)
$issText=$issText.Replace('..\target\flowdm-v022\package',$dist)
[IO.File]::WriteAllText($issTemp,$issText,[Text.UTF8Encoding]::new($false))
try { & $issc "/DStageDir=$portable" $issTemp; if($LASTEXITCODE -ne 0){throw "ISCC failed: $LASTEXITCODE"} }
finally { if(Test-Path $issTemp){Remove-Item -LiteralPath $issTemp -Force} }
if($LASTEXITCODE -ne 0){throw "ISCC failed: $LASTEXITCODE"}
$setupInfo=[Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $dist "FlowDM-Setup-$packageVersion-x64.exe"))
if((Normalize-ResourceVersion $setupInfo.ProductVersion) -ne $packageVersion){throw "Installer ProductVersion is missing or differs from Cargo version ${packageVersion}: '$($setupInfo.ProductVersion)'"}
if($setupInfo.ProductName.Trim() -ne 'FlowDM'){throw "Installer ProductName is missing or incorrect: '$($setupInfo.ProductName)'"}
$hashes=Get-FileHash (Join-Path $dist 'FlowDM-Setup-0.2.2-x64.exe'),$zip,$chromeStoreZip,$edgeStoreZip,$operaStoreZip,$firefoxZip,$releaseNotes -Algorithm SHA256
$hashes | ForEach-Object { $_.Hash.ToLowerInvariant() + '  ' + (Split-Path $_.Path -Leaf) } | Set-Content -Encoding ASCII (Join-Path $dist 'SHA256SUMS.txt')
$hashes | Format-Table Path,Hash -AutoSize
Get-Item (Join-Path $dist 'FlowDM-Setup-0.2.2-x64.exe'),$zip | Select Name,Length

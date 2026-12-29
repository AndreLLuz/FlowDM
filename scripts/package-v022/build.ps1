if(-not $SkipBuild){
  $offlineArgs = @()
  if($Offline){$offlineArgs += '--offline'}
  Push-Location $root
  try {
    cargo build --release --locked --bin fluxodm --bin fluxodm-native-host --target-dir $cargoTarget @offlineArgs
    if($LASTEXITCODE -ne 0){throw 'cargo build failed'}


    node scripts\build-help-v022.cjs --release-dir $release
    if($LASTEXITCODE -ne 0){throw 'offline help build failed'}
  } finally { Pop-Location }
}

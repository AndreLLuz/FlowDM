# Backup, override temporario e restauracao das chaves HKCU de Native Messaging do FluxoDM.
# Uso manual de emergencia: powershell -NoProfile -ExecutionPolicy Bypass -File docs\testes\cloud-registry-v012.ps1 -Action Restore
[CmdletBinding()]
param(
  [ValidateSet('Backup','SetValue','Restore','Verify')][string]$Action = 'Verify',
  [string]$Value = '',
  [string]$BackupDir = ''
)
$ErrorActionPreference = 'Continue'
$project = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
if (-not $BackupDir) { $BackupDir = Join-Path $project 'target\cloud-v012\registry-backup' }
$BackupDir = [IO.Path]::GetFullPath($BackupDir)
$stateFile = Join-Path $BackupDir 'state.json'
$keys = @(
  [ordered]@{ Name = 'google-chrome'; Path = 'HKCU\Software\Google\Chrome\NativeMessagingHosts\br.com.fluxodm.bridge'; SubKey = 'Software\Google\Chrome\NativeMessagingHosts\br.com.fluxodm.bridge' },
  [ordered]@{ Name = 'brave'; Path = 'HKCU\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\br.com.fluxodm.bridge'; SubKey = 'Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\br.com.fluxodm.bridge' }
)
function Get-KeySnapshot([string]$subKey) {
  $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($subKey, $false)
  if ($null -eq $key) { return [ordered]@{ Exists = $false; DefaultValue = $null; Kind = $null; ValueCount = 0; SubKeyCount = 0 } }
  try {
    $names = $key.GetValueNames()
    $kind = if ($names -contains '') { [string]$key.GetValueKind('') } else { $null }
    $val = if ($names -contains '') { $key.GetValue('', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) } else { $null }
    return [ordered]@{ Exists = $true; DefaultValue = $val; Kind = $kind; ValueCount = $key.ValueCount; SubKeyCount = $key.SubKeyCount }
  } finally { $key.Dispose() }
}
function Export-Key([string]$regPath, [string]$file) {
  if (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file -Force }
  $output = & reg.exe export $regPath $file /y /reg:64 2>&1
  if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $file)) { throw "reg export falhou para ${regPath}: $output" }
  return (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
}
if ($Action -eq 'Backup') {
  if (Test-Path -LiteralPath $stateFile) { throw "Backup ja existe e nao sera sobrescrito: $stateFile" }
  New-Item -ItemType Directory -Force -Path $BackupDir | Out-Null
  $entries = @()
  foreach ($k in $keys) {
    $snap = Get-KeySnapshot $k.SubKey
    $entry = [ordered]@{ Name = $k.Name; Path = $k.Path; Exists = $snap.Exists; DefaultValue = $snap.DefaultValue; Kind = $snap.Kind; ValueCount = $snap.ValueCount; SubKeyCount = $snap.SubKeyCount; ExportFile = $null; ExportSha256 = $null }
    if ($snap.Exists) {
      $exportName = $k.Name + '.original.reg'
      $exportPath = Join-Path $BackupDir $exportName
      $entry.ExportFile = $exportName
      $entry.ExportSha256 = Export-Key $k.Path $exportPath
    }
    $entries += $entry
  }
  $state = [ordered]@{ CreatedUtc = [DateTime]::UtcNow.ToString('o'); BackupDir = $BackupDir; Keys = $entries }
  [IO.File]::WriteAllText($stateFile, ($state | ConvertTo-Json -Depth 6), (New-Object System.Text.UTF8Encoding($false)))
  Write-Output "REGISTRY_BACKUP=OK $stateFile"
  foreach ($e in $entries) { Write-Output ("  {0} exists={1} value={2} sha256={3}" -f $e.Name, $e.Exists, $e.DefaultValue, $e.ExportSha256) }
  exit 0
}
if (-not (Test-Path -LiteralPath $stateFile)) { throw "Backup ausente: $stateFile. Interrompa e nao altere o Registro." }
$state = Get-Content -LiteralPath $stateFile -Raw -Encoding UTF8 | ConvertFrom-Json
if ($Action -eq 'SetValue') {
  if (-not $Value) { throw 'Informe -Value para SetValue.' }
  foreach ($e in $state.Keys) {
    $cur = Get-KeySnapshot ($keys | Where-Object { $_.Name -eq $e.Name }).SubKey
    if ($cur.Exists -and $cur.DefaultValue -ne $e.DefaultValue) { throw "Chave $($e.Name) nao esta no valor original; restaure antes: atual=$($cur.DefaultValue)" }
    & reg.exe add $e.Path /ve /t REG_SZ /d $Value /f /reg:64 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "reg add falhou: $($e.Path)" }
    $now = Get-KeySnapshot (($keys | Where-Object { $_.Name -eq $e.Name }).SubKey)
    if ($now.DefaultValue -ne $Value) { throw "Falha ao confirmar override em $($e.Path)" }
  }
  Write-Output "REGISTRY_SET=OK value=$Value"
  exit 0
}
if ($Action -eq 'Restore') {
  $log = @()
  $errors = @()
  foreach ($k in $keys) {
    try {
      $e = $state.Keys | Where-Object { $_.Name -eq $k.Name }
      if (-not $e) { throw "Entrada de backup ausente para $($k.Name)" }
      if ($e.Exists) {
        $exportPath = Join-Path $BackupDir $e.ExportFile
        if (-not (Test-Path -LiteralPath $exportPath)) { throw "Arquivo de backup ausente: $exportPath" }
        $hash = (Get-FileHash -LiteralPath $exportPath -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($hash -ne $e.ExportSha256) { throw "Backup corrompido (hash difere): $exportPath" }
        $out = (& reg.exe import $exportPath /reg:64 2>&1 | Out-String).Trim()
        if ($LASTEXITCODE -ne 0) { throw "reg import falhou para $($e.Name): $out" }
      } else {
        $out = (& reg.exe delete $k.Path /f /reg:64 2>&1 | Out-String).Trim()
        if ($LASTEXITCODE -ne 0) { throw "reg delete falhou para $($e.Name): $out" }
      }
      $snap = Get-KeySnapshot $k.SubKey
      if ($snap.Exists -ne [bool]$e.Exists) { throw "Restauracao divergente (existencia) em $($k.Name)" }
      if ($e.Exists) {
        if ($snap.DefaultValue -ne $e.DefaultValue -or $snap.Kind -ne $e.Kind -or $snap.ValueCount -ne $e.ValueCount -or $snap.SubKeyCount -ne $e.SubKeyCount) {
          throw "Restauracao divergente em $($k.Path): original=$($e.DefaultValue) atual=$($snap.DefaultValue)"
        }
        $tmpExport = Join-Path $BackupDir ($k.Name + '.restored-check.reg')
        $restoredHash = Export-Key $k.Path $tmpExport
        if ($restoredHash -ne $e.ExportSha256) { throw "Export restaurado difere do original em $($k.Name): $restoredHash != $($e.ExportSha256)" }
        Remove-Item -LiteralPath $tmpExport -Force
        $log += [ordered]@{ Name = $k.Name; Path = $k.Path; Exists = $true; DefaultValue = $snap.DefaultValue; ExportSha256 = $restoredHash; Match = $true }
      } else {
        $log += [ordered]@{ Name = $k.Name; Path = $k.Path; Exists = $false; DefaultValue = $null; Match = $true }
      }
    } catch {
      $errors += ($k.Name + ': ' + $_.Exception.Message)
      $log += [ordered]@{ Name = $k.Name; Path = $k.Path; Match = $false; Error = $_.Exception.Message }
    }
  }
  $result = [ordered]@{ RestoredUtc = [DateTime]::UtcNow.ToString('o'); BackupStateUtc = $state.CreatedUtc; Keys = $log; Errors = $errors }
  [IO.File]::WriteAllText((Join-Path $BackupDir 'restore-verification.json'), ($result | ConvertTo-Json -Depth 6), (New-Object System.Text.UTF8Encoding($false)))
  if ($errors.Count -gt 0) {
    Write-Output 'REGISTRY_RESTORE=FAIL'
    $errors | ForEach-Object { Write-Output ("  ERROR " + $_) }
    exit 1
  }
  Write-Output 'REGISTRY_RESTORE=OK'
  foreach ($l in $log) { Write-Output ("  {0} exists={1} value={2} sha256={3} match={4}" -f $l.Name, $l.Exists, $l.DefaultValue, $l.ExportSha256, $l.Match) }
  exit 0
}
if ($Action -eq 'Verify') {
  foreach ($k in $keys) {
    $e = $state.Keys | Where-Object { $_.Name -eq $k.Name }
    $snap = Get-KeySnapshot $k.SubKey
    $ok = ($snap.Exists -eq [bool]$e.Exists) -and (-not $e.Exists -or ($snap.DefaultValue -eq $e.DefaultValue -and $snap.Kind -eq $e.Kind))
    Write-Output ("{0} match={1} exists={2} value={3}" -f $k.Name, $ok, $snap.Exists, $snap.DefaultValue)
    if (-not $ok) { exit 2 }
  }
  exit 0
}

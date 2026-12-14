# Prepara manifesto para Native Messaging. NAO altera Registro ou navegador.
# Exemplo: .\scripts\Prepare-NativeHost-v008.ps1 -ExtensionIds 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string[]]$ExtensionIds,
  [string]$TargetDir = '',
  [switch]$Force
)
$ErrorActionPreference = 'Stop'
$project = Split-Path $PSScriptRoot -Parent
if (-not $TargetDir) { $TargetDir = Join-Path $project 'target\release-v008\release' }
$TargetDir = [IO.Path]::GetFullPath($TargetDir)
$hostExe = Join-Path $TargetDir 'fluxodm-native-host.exe'
$appExe = Join-Path $TargetDir 'fluxodm.exe'
if (-not (Test-Path -LiteralPath $hostExe -PathType Leaf)) { throw "Host nao encontrado: $hostExe. Compile a versao 0.0.8." }
if (-not (Test-Path -LiteralPath $appExe -PathType Leaf)) { throw "FluxoDM nao encontrado: $appExe. Compile a versao 0.0.8." }
$ids = @($ExtensionIds | ForEach-Object { $_ -split '[,;]' } | ForEach-Object { $_.Trim().ToLowerInvariant() } | Where-Object { $_ } | Select-Object -Unique)
if ($ids.Count -lt 1 -or $ids.Count -gt 10) { throw 'Informe de 1 a 10 IDs de extensao.' }
foreach ($id in $ids) {
  if ($id -cnotmatch '^[a-p]{32}$') { throw "ID invalido: $id. Copie o ID exibido em Gerenciar extensoes." }
}
$manifestPath = Join-Path $TargetDir 'native-host.json'
if ((Test-Path -LiteralPath $manifestPath) -and -not $Force) {
  throw "Manifesto ja existe: $manifestPath. Use -Force conscientemente para substituir."
}
$manifest = [ordered]@{
  name = 'br.com.fluxodm.bridge'
  description = 'FluxoDM Native Messaging 0.0.8 (opt-in)'
  path = $hostExe
  type = 'stdio'
  allowed_origins = @($ids | ForEach-Object { "chrome-extension://$_/" })
}
$json = $manifest | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText($manifestPath, $json, (New-Object System.Text.UTF8Encoding($false)))
Write-Output "Manifesto preparado: $manifestPath"
Write-Output ('Origens autorizadas: ' + ($manifest.allowed_origins -join ', '))
Write-Output 'Registro do Windows NAO alterado. Nenhuma extensao foi instalada.'

# Requer acao explicita do usuario para criar/remover os registros HKCU.
# Por padrao apenas exibe os caminhos: nao altera Windows.
[CmdletBinding(SupportsShouldProcess=$true,ConfirmImpact='High')]
param(
 [string[]]$Browsers=@('Brave','Chrome','Edge'),
 [switch]$Register,
 [switch]$Unregister,
 [switch]$Force,
 [string]$TargetDir=''
)
$ErrorActionPreference='Stop'
if ($Register -and $Unregister) {throw 'Use somente -Register OU -Unregister.'}
# Powershell -File recebe 'Brave,Chrome,Edge' como string unica; suporte as duas formas.
$Browsers=@($Browsers | ForEach-Object { $_ -split '[,;]' } | ForEach-Object { $_.Trim() } | Where-Object { $_ } | Select-Object -Unique)
foreach($browser in $Browsers) { if($browser -notin @('Brave','Chrome','Edge')) {throw "Navegador invalido: $browser"} }
$project=Split-Path $PSScriptRoot -Parent
if (-not $TargetDir) { $TargetDir=Join-Path $project 'target\release-v009\release' }
$TargetDir=[IO.Path]::GetFullPath($TargetDir)
$manifestPath=Join-Path $TargetDir 'native-host.json'
$registry=@{
 Brave='HKCU:\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\br.com.fluxodm.bridge'
 Chrome='HKCU:\Software\Google\Chrome\NativeMessagingHosts\br.com.fluxodm.bridge'
 Edge='HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\br.com.fluxodm.bridge'
}
if ($Register) {
  if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {throw "Manifesto ausente: $manifestPath"}
  $manifest=Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
  if ($manifest.name -ne 'br.com.fluxodm.bridge' -or $manifest.type -ne 'stdio') {throw 'Manifesto invalido.'}
  if ($manifest.path -ne (Join-Path $TargetDir 'fluxodm-native-host.exe')) {throw 'Manifesto aponta para outro host.'}
  $origins=@($manifest.allowed_origins)
  if ($origins.Count -lt 1 -or $origins.Count -gt 10) {throw 'Lista de origens invalida.'}
  foreach ($origin in $origins) {
    if ($origin -cnotmatch '^chrome-extension://[a-p]{32}/$') {throw "Origem invalida: $origin"}
  }
}
foreach ($browser in $Browsers) {
  $key=$registry[$browser]
  $exists=Test-Path -LiteralPath $key
  $current=if($exists){(Get-Item -LiteralPath $key).GetValue('')}else{$null}
  if ($Register) {
    if ($current -and $current -ne $manifestPath -and -not $Force) {
      throw "$browser ja possui um registro para o FluxoDM em outro local. Use -Force somente se conferir."
    }
    if ($PSCmdlet.ShouldProcess($key,"Registrar host: $manifestPath")) {
      if (-not $exists) { New-Item -Path $key -Force | Out-Null }
      Set-Item -LiteralPath $key -Value $manifestPath
      Write-Output "Registrado: $browser"
    }
  } elseif ($Unregister) {
    if (-not $exists) {Write-Output "Nao registrado: $browser";continue}
    if ($current -ne $manifestPath -and -not $Force) {throw "$browser aponta para outro manifesto; recusei apagar."}
    if ($PSCmdlet.ShouldProcess($key,'Remover somente a chave NativeMessagingHosts do FluxoDM')) {
      Remove-Item -LiteralPath $key
      Write-Output "Desregistrado: $browser"
    }
  } else {
    Write-Output "$browser -> $key"
    Write-Output "Valor atual: $current"
  }
}

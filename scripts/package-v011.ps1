$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$release=Join-Path $root 'target\i18n-unmirrored-v011\release'
$dist=Join-Path $root 'dist'
$portable=Join-Path $dist 'FluxoDM-Portable-0.1.1-x64'
$issc=Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'
if(-not(Test-Path $issc)){$cmd=Get-Command ISCC.exe -ErrorAction SilentlyContinue; if($cmd){$issc=$cmd.Source}else{$issc=Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'}}
foreach($file in @('fluxodm.exe','fluxodm-native-host.exe')){if(-not(Test-Path (Join-Path $release $file))){throw "Missing release file: $file"}}
if(-not(Test-Path (Join-Path $release 'help\pt-BR\index.html'))){throw 'Offline help missing'}
New-Item -ItemType Directory -Force $dist | Out-Null
if(Test-Path $portable){Remove-Item $portable -Recurse -Force}
New-Item -ItemType Directory -Force $portable | Out-Null
Copy-Item (Join-Path $release 'fluxodm.exe') $portable
Copy-Item (Join-Path $release 'fluxodm-native-host.exe') $portable
Copy-Item (Join-Path $release 'help') (Join-Path $portable 'help') -Recurse
Copy-Item (Join-Path $root 'browser-extension') (Join-Path $portable 'browser-extension') -Recurse
New-Item -ItemType Directory -Force (Join-Path $portable 'assets') | Out-Null
Copy-Item (Join-Path $root 'assets\fluxodm.ico'),(Join-Path $root 'assets\fluxodm-classic.ico') (Join-Path $portable 'assets')
$readme=@'
FluxoDM 0.1.1 — versão de testes
================================

PORTÁTIL
Extraia esta pasta e execute fluxodm.exe. A Ajuda offline acompanha o aplicativo.
O histórico e as preferências são guardados no perfil do Windows do usuário.
Não execute duas cópias do FluxoDM ao mesmo tempo com o mesmo perfil.

EXTENSÃO PARA NAVEGADOR — INSTALAÇÃO MANUAL DE TESTE
A extensão Chromium está na pasta browser-extension.
1. Abra chrome://extensions (Chrome), brave://extensions (Brave) ou edge://extensions (Edge).
2. Ative Modo do desenvolvedor.
3. Selecione Carregar sem compactação e escolha a pasta browser-extension.
4. Copie o ID exibido para configurar o Native Messaging.
O host e os scripts de configuração acompanham a distribuição.
5. No PowerShell, aberto na pasta do FluxoDM, execute (substitua ID pelo ID exibido):
   .\scripts\Prepare-NativeHost-v011.ps1 -ExtensionIds ID -TargetDir .
6. Execute .\scripts\Register-NativeHost-v011.ps1 -Register -TargetDir . e confirme.
Para desregistrar, execute o mesmo script com -Unregister em vez de -Register.
Se a política de execução restringir scripts, use PowerShell com -ExecutionPolicy Bypass apenas nessa sessão, nunca uma alteração permanente. O registro do Native Messaging
é manual e separado; a instalação não altera o Registro nem instala a extensão no navegador.
A extensão ainda não está publicada na Chrome Web Store.

A compilação de teste é experimental. Não representa uma versão estável ou assinada.
'@
[IO.File]::WriteAllText((Join-Path $portable 'LEIA-ME.txt'),$readme,[Text.UTF8Encoding]::new($true))
New-Item -ItemType Directory -Force (Join-Path $portable 'scripts') | Out-Null
Copy-Item (Join-Path $root 'scripts\Prepare-NativeHost-v011.ps1'),(Join-Path $root 'scripts\Register-NativeHost-v011.ps1') (Join-Path $portable 'scripts')
$zip=Join-Path $dist 'FluxoDM-Portable-0.1.1-x64.zip'
if(Test-Path $zip){Remove-Item $zip -Force}
Compress-Archive -Path (Join-Path $portable '*') -DestinationPath $zip -CompressionLevel Optimal
if(-not(Test-Path $issc)){throw "Inno Setup compiler not found: $issc"}
& $issc (Join-Path $root 'packaging\FluxoDM-v011.iss')
if($LASTEXITCODE -ne 0){throw "ISCC failed: $LASTEXITCODE"}
$hashes=Get-FileHash (Join-Path $dist 'FluxoDM-Setup-0.1.1-x64.exe'),$zip -Algorithm SHA256
$hashes | ForEach-Object { $_.Hash.ToLowerInvariant() + '  ' + (Split-Path $_.Path -Leaf) } | Set-Content -Encoding ASCII (Join-Path $dist 'SHA256SUMS.txt')
$hashes | Format-Table Path,Hash -AutoSize
Get-Item (Join-Path $dist 'FluxoDM-Setup-0.1.1-x64.exe'),$zip | Select Name,Length
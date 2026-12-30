New-Item -ItemType Directory -Force $dist | Out-Null
$releaseNotes=Join-Path $dist 'FlowDM-Release-0.2.2.md'
Copy-Item (Join-Path $root 'docs\release-v0.2.2.md') $releaseNotes -Force
$runtime = Join-Path $dist 'vc_redist.x64.exe'
if (-not $PortableOnly) {
  if (-not (Test-Path $runtime)) {
    $reusableRuntime=Join-Path $root 'target\flowdm-v021\package\vc_redist.x64.exe'
    if(Test-Path $reusableRuntime){Copy-Item -LiteralPath $reusableRuntime -Destination $runtime}
    else {Invoke-WebRequest -Uri 'https://aka.ms/vc14/vc_redist.x64.exe' -OutFile $runtime}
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
$firefoxStage=Join-Path $portable 'browser-extension-firefox'
node (Join-Path $root 'scripts\build-firefox-extension.cjs') $firefoxStage
if($LASTEXITCODE -ne 0){throw 'Firefox extension build failed'}
$firefoxManifest=[IO.File]::ReadAllText((Join-Path $firefoxStage 'manifest.json'),[Text.UTF8Encoding]::new($false,$true)) | ConvertFrom-Json
if($firefoxManifest.version -ne $packageVersion -or $firefoxManifest.browser_specific_settings.gecko.id -cne 'flowdm@andrelluz.github.io' -or $firefoxManifest.PSObject.Properties.Name -contains 'key'){
  throw 'Firefox manifest version/ID/key validation failed'
}
New-Item -ItemType Directory -Force (Join-Path $portable 'assets') | Out-Null
Copy-Item (Join-Path $root 'assets\fluxodm.ico'),(Join-Path $root 'assets\fluxodm-classic.ico') (Join-Path $portable 'assets')
$compiler=Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
& $compiler /nologo /codepage:65001 /target:winexe /reference:System.Web.Extensions.dll "/win32icon:$root\assets\fluxodm.ico" "/out:$portable\FluxoDM-Browser.exe" "$root\packaging\BrowserSetup.cs" "$root\packaging\NativeHostRegistration.cs"
if($LASTEXITCODE -ne 0){throw 'Browser setup compilation failed'}
$readme=@'
FlowDM 0.2.2 experimental | Windows x64

No ZIP portátil, extraia a pasta inteira para um local gravável. Mantenha portable.flag.
O histórico e as preferências ficam em Data ao lado do programa. Os downloads
usam a pasta Downloads do Windows e os caminhos escolhidos são absolutos.
Na versão instalada, o histórico fica no perfil do Windows.
Se o ZIP portátil não abrir devido a VCRUNTIME140.dll, instale o Visual C++
Redistributable x64 oficial: https://aka.ms/vc14/vc_redist.x64.exe

Integração opcional com navegadores
As extensões nas lojas dependem da disponibilidade de cada versão. Brave, Chrome e Opera compartilham a integração Chromium; Edge usa integração separada. O Firefox usa uma extensão temporária de desenvolvimento, removida pelo navegador ao fechar até a publicação de uma versão assinada.
Brave e Chrome compartilham a mesma integração: ativar ou desativar afeta ambos.
Edge usa uma integração separada.
1. Em Opções, selecione Brave e Chrome (integração compartilhada) ou Edge e clique em Ativar / atualizar.
2. Cole o endereço indicado na barra do navegador. Ative Modo do desenvolvedor.
3. Clique em Carregar sem compactação e escolha a pasta browser-extension.
4. Clique em Testar conexão na extensão. Use o botão direito sobre um link e
   escolha Baixar com FlowDM. Confirme o destino no aplicativo.
Firefox: em Opções, ative a integração Mozilla Firefox. No Firefox, abra
about:debugging, selecione Este Firefox e clique em Carregar extensão temporária.
Escolha browser-extension-firefox\manifest.json e use Testar conexão na extensão.
Antes de mover ou remover o portátil, desative as integrações que esta cópia registrou.
Se mudar a pasta de lugar, atualize a integração e carregue a nova pasta da extensão.
'@
[IO.File]::WriteAllText((Join-Path $portable 'LEIA-ME.txt'),$readme,[Text.UTF8Encoding]::new($true))

# Correção Native Messaging — 16/12/2026

> **Nota de atualização (16/12/2026):** relatório histórico desta etapa. O estado vigente após a revisão Cloud — host aguardando `Delivered`, cold start sem `--url`, janela localizada sem depender do título exato da versão, `onDeterminingFilename` e foco da confirmação — está em `docs/testes/cloud-v012.md` e `HANDOFF.md`.

## Causa confirmada
Brave no Windows consultou a chave Software/Google/Chrome/NativeMessagingHosts/br.com.fluxodm.bridge, que apontava para target/release-v007 já removido. O assistente registrava Brave apenas em BraveSoftware/Brave-Browser. Reproduzido: hello no Brave falhava mesmo com essa última chave válida; atualizar a chave Google/Chrome para o manifesto instalado fez o hello retornar ok e release 0.1.2.

## Correções
- BrowserSetup.cs usa Google/Chrome para Brave e Chrome e informa que os dois compartilham configuração. Edge mantém Microsoft/Edge. Ativar/desativar para Brave afeta também Chrome.
- Popup mostra a versão de chrome.runtime.getManifest(), eliminando o título fixo 0.1.0.
- Assistente e popup da instalação AppData/Local/Programs/FluxoDM atualizados; backups em target/native-fix-v012/installed-backup. Preferência carregada do Brave confirmou essa pasta como origem da extensão.
- A chave Google/Chrome foi reparada para a instalação atual; valor anterior preservado em previous-chrome-host.txt. A chave Edge foi alterada temporariamente para o teste e restaurada.

## Testes
- Brave real, perfil separado, extensão da pasta instalada, registro real e host instalado: handshake, observação de download PDF, envio pela extensão, diálogo de confirmação, download HTTP de 1024 bytes pelo FluxoDM e SHA-256 exato PASS. Histórico e destinos usados pelo teste ficam em target/browser-e2e-final-v012.
- Script reproduzível: node docs/testes/check-browser-e2e-v012.cjs (Brave por padrão), com auxiliar confirm-browser-download-v012.ps1. Executar sem FluxoDM pessoal aberto. O host precisa estar registrado para a instalação atual.
- Testes de política da extensão e registro/remoção do assistente em sandbox PASS.
- A tentativa adicional de ponta a ponta em Chrome/Edge parou na comunicação CDP ao iniciar navegadores de teste. Não classificar como aprovação desses dois navegadores. Handshake Brave/Chrome já confirmado no teste anterior after-registry.log.
- Evidências: target/native-fix-v012. Pacotes recompilados em dist/v012, hashes atualizados.

## Limites
Esta correção repara a conexão. A versão 0.1.2 continua observando e oferecendo envio manual; não intercepta cliques automaticamente como IDM. URLs com parâmetros sensíveis podem ser excluídas da lista automática pelo filtro atual. Não houve alteração dessa política, instalação de extensão no perfil habitual ou publicação no GitHub.
O navegador habitual pode precisar recarregar a extensão para atualizar o popup. Não foi reiniciado automaticamente.

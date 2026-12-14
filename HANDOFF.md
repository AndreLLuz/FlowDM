# HANDOFF.md — FluxoDM 0.0.7 concluída e validada nos 3 navegadores; próxima 0.0.8 aguarda autorização

**Atualização:** 14/12/2026. Documento de continuidade pelo Remote Desktop Commander, neste chat até surgir lentidão; caso necessário, retomar em novo chat a partir daqui.

## 1. Proteção e identidade

- **Projeto:** FluxoDM, aplicativo nativo Windows 10/11 em Rust + Win32, protótipo de gerenciador de downloads HTTP/HTTPS e BitTorrent experimental.
- **ÚNICA pasta autorizada para código:** `C:\Users\AndreLL\Documents\FluxoDM-Chat`. Não tocar no projeto original do Work.
- **Remote Desktop Commander:** máquina `DESKTOP-ANDRELL`; confirmar que está online antes de comandos.
- **Git:** branch `main`, repositório `https://github.com/AndreLLuz/FluxoDM.git`. Versão 0.0.6 partiu de commit **local** `fe719d7`. Confirmar estado atualizado com `git status --short` e `git log -1 --oneline`.
- **Nada de GitHub push sem autorização explícita**; **nenhum Release público antes da v1.0.0**. A origem remota continua com código anterior até o usuário autorizar backup.
- Preservar ícones e identidade visual aprovados. O `assets/fluxodm.ico` original aparece na barra de título/tarefas; extensão recebeu PNGs extraídos dele.
- **Não alterar** Defender, firewall, associações, protocolo magnet, políticas de navegador, permissões, inicialização ou Registro HKCU/HKLM sem autorização específica.
- **Não iniciar v0.0.8** antes da confirmação explícita do usuário. O usuário deseja continuar no chat atual até apresentar lentidão; nesse caso, transferir contexto por este HANDOFF.

## 2. Estado 0.0.7

**Código, build e testes de integração ponta a ponta concluídos para a prévia experimental.** Após autorização expressa do usuário, o host Native Messaging foi registrado em HKCU para Brave, Chrome e Edge e seu manifesto conferido; o Google Chrome foi instalado pelo usuário. A extensão foi carregada nos navegadores reais por CDP **em perfis isolados de teste**, ID `pnbiigcecedndhbepnobijmgnkhifmag`, e as três integrações baixaram corretamente arquivos HTTP locais de 1024 bytes após confirmação pela janela Win32. **Não se instalou extensão permanentemente nos perfis habituais**, nem se auditou o software para distribuição.

- `browser-extension/manifest.json` (Chromium MV3), `background.js`, `popup.html`, `popup.js`: menu de contexto **Baixar com FluxoDM**, opção de ativar/desativar, exceções por hostname, teste de conexão e envio manual. **Sem captura automática** na 0.0.7.
- `browser-extension/icons/`: ícones PNG 16/32/48/128 extraídos do ICO original com `scripts/Extract-ExtensionIcons-v007.ps1`.
- `src/browser_bridge.rs`: JSON nativo com prefixo little-endian de 4 bytes, limite de 64 KiB; esquema versão 1 e operações `hello`/`download`. Autoriza origem exata `chrome-extension://<id>/` listada em `native-host.json`; valida URLs HTTP/HTTPS até 8 KiB, sem credenciais, controles ou campos arbitrários.
- `src/bin/fluxodm-native-host.rs`: executável console independente `fluxodm-native-host.exe`, usa stdin/stdout binários. Não interpreta texto recebido como shell.
- `src/browser_ipc.rs` + mudança mínima em `src/ui.rs`: host entrega a URL ao FluxoDM já aberto por `WM_COPYDATA` e recebe ACK; abre a janela existente de confirmação, com destino/categoria/fila sugeridos. Se a confirmação estiver ocupada, recusa sem sobrescrever. Se app estiver fechado, executa `fluxodm.exe --url <link>`. O diálogo de download exige ação do usuário; nunca baixa automaticamente.
- `src/ui.rs`: título principal atualizado para `FluxoDM v0.0.7 - Navegadores`; URL de partida `--url` é consumida uma vez (não reaparece em novos downloads).
- `src/ui_queues.rs`: título do agendador atualizado, sem alteração funcional do mecanismo da 0.0.6.
- `Cargo.toml` e `Cargo.lock`: v0.0.7 com dependências diretas `serde_json` e `url` já disponíveis no cache offline.
- `scripts/Prepare-NativeHost-v007.ps1`: prepara `native-host.json` em `target/release-v007/release/` com lista de IDs sem tocar HKCU. `scripts/Register-NativeHost-v007.ps1`: **não modifica Registro sem `-Register` ou `-Unregister` e confirmação de cada operação**.
- Brave, Chrome e Edge encontrados instalados e aprovados nos testes reais isolados da 0.0.7. Registro HKCU ativo nas três chaves NativeMessagingHosts do FluxoDM, apontando para `target/release-v007/release/native-host.json`; Chrome instalado pelo usuário.

## 3. Estado anterior 0.0.6 preservado

- Filas HTTP: Principal, Sincronização e até oito filas, ordem manual, limite 1–16 downloads por fila/global, até oito segmentos por arquivo, controle iniciar/parar e prioridade real.
- Agendamento semanal HH:MM, início/parada local, atravessa meia-noite, app precisa ficar aberto.
- Categorias, subpastas do Downloads, memória de pastas personalizadas, destino manual sempre respeitado.
- Persistência separada de `%LOCALAPPDATA%\FluxoDM-Chat\downloads-v1.dat` e `queues-v1.dat`, hashes SHA-256 e gravação atômica. Proteção contra sobrescrita dos arquivos, parciais e registros inválidos; ETag forte exigido para retomada persistente.
- Exclusão da lista com confirmação Não padrão e sem apagar arquivo físico.
- Magnet/Torrent experimental isolado e limitado a um torrent; não integrar à lista até a 0.0.9.

## 4. Testes comprovados

- `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `cargo build --release --locked --offline --target-dir target\release-v007`, `git diff --check`.
- **83 execuções de testes Rust aprovadas** em `cargo test` (54 no app, 25 no utilitário HTTP e 4 no host; os 4 casos do host também rodam no app, total de 79 casos distintos). **1 fixture BitTorrent ignorada** intencionalmente.
- `node docs/testes/check-extension-v007.cjs`: PASS (Manifest V3, menu, desligamento, exceções, URL inválida e handshake).
- `node docs/testes/check-browsers-v007.cjs`: PASS, extensão real MV3 carregada em Brave/Chrome/Edge por CDP em perfis isolados; ID `pnbiigcecedndhbepnobijmgnkhifmag` nos três.
- `node docs/testes/check-browser-integration-v007.cjs`: **BROWSER_E2E PASS**, extensão real (popup), Native Messaging com HKCU registrado, GUI Win32 e servidor HTTP loopback reais. Em cada navegador: hello, URL inválida, chave off, exclusões, recusa de diálogo ocupado e confirmação de início seguida de download de 1024 bytes exatos. `check-browser-gui-v007.ps1` protege e automatiza a GUI de teste.
- `scripts/Register-NativeHost-v007.ps1` executado por autorização explícita; manifesto `target/release-v007/release/native-host.json` gerado, três chaves HKCU conferidas. Nenhum perfil habitual recebeu instalação persistente da extensão.
- `docs/testes/check-native-v007.ps1`: PASS (host real por STDIO binário, janela Win32 com app aberto e fechado, URL no diálogo, destino sugerido, bloqueio file:, recusa quando ocupado). Não alterou Registro nem perfil de navegador.
- `docs/testes/check-default-folders-v007.ps1`: PASS (pastas e persistência).
- `docs/testes/check-delete-v007.ps1`: PASS (Não e Sim da exclusão, sem apagar arquivos).
- `docs/testes/check-queue-integration-v007.ps1`: PASS (três arquivos HTTP de loopback, prioridade, limite 1/1, parar/reiniciar, SHA-256 idêntico e persistência).
- `docs/testes/check-scheduler-v007.ps1`: ver resultado final em `docs/testes/v0.0.7.md` (teste em horário real).
- Detalhes completos e limitações em `docs/testes/v0.0.7.md`.

## 5. Como executar (PowerShell)

```powershell
Set-Location 'C:\Users\AndreLL\Documents\FluxoDM-Chat'
git status --short
git log -1 --oneline
cargo fmt --check
cargo check --locked --offline
cargo test --locked --offline
cargo build --release --locked --offline --target-dir target\release-v007
node docs/testes/check-extension-v007.cjs
node docs/testes/check-browser-integration-v007.cjs
powershell -NoProfile -ExecutionPolicy Bypass -File docs/testes/check-native-v007.ps1
```

Binários locais: `C:\Users\AndreLL\Documents\FluxoDM-Chat\target\release-v007\release\fluxodm.exe` e `fluxodm-native-host.exe` ao lado. O host precisa do manifesto `native-host.json` nesse mesmo diretório. Para testes use os perfis isolados criados pelos scripts.

**Extensão real**: o usuário, se aprovar, carrega `browser-extension/` manualmente em `brave://extensions`, `chrome://extensions` ou `edge://extensions`, copia IDs exatos e prepara o manifesto:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\Prepare-NativeHost-v007.ps1 -ExtensionIds '<ID-real-de-32-letras>'
```

**Registro HKCU da 0.0.7 já foi autorizado e executado**, usando `scripts/Register-NativeHost-v007.ps1`, para Brave, Chrome e Edge. NÃO desfazer ou mudar esse registro sem nova autorização; consulte `README.md` para caminhos exatos e para atualização de ID (se instalar a extensão num perfil habitual e ele diferir).

## 6. Limitações/riscos

- Versão experimental: não declarar software pronto para uso público sem auditoria, testes Windows 10/11 em máquinas distintas, redes difíceis e navegador real.
- No HTTP permanecem ausentes redirecionamentos 3xx, cookies/autenticação, `Content-Disposition`; alguns links protegidos e assinados falham. Host não envia cookies e não contorna restrições do navegador.
- O fluxo de IPC `WM_COPYDATA` não autentica criptograficamente processos locais; valida entrada e pede confirmação do usuário.
- Native Messaging: registro HKCU foi expressamente autorizado e executado em Brave/Chrome/Edge. A compatibilidade com perfis de **teste** foi validada ponta a ponta. Instalação manual em perfis habituais é opcional e não foi executada; se houver ID diferente, atualizar allowlist do manifesto conforme README.
- Retomada persistente exige bytes/ETag fortes verificáveis e checkpoint; sem isso `.part` fica protegido contra sobrescrita. Agenda só funciona com app aberto.
- Alertas transitivos conhecidos `chrono 0.4.46` (RUSTSEC-2026-0543) e `ringbuf 0.4.8` (RUSTSEC-2026-0293) ainda não resolvidos.

## 7. Próxima etapa SOMENTE após autorização: 0.0.8

Planejamento: captura aprimorada de downloads oferecidos pelo navegador e mídias **não protegidas**, podendo discutir HLS/DASH e filtros com consentimento; não baixar conteúdos protegidos/DRM, nem buscar cookies/tokens sem decisões explícitas de segurança. Projetar primeiro escopo e permissões; preservar compatibilidade dos recursos 0.0.1–0.0.7 e identidade visual. **Não antecipar múltiplos torrents da 0.0.9**.

**Parada obrigatória:** após a entrega e commit LOCAL da 0.0.7, não executar tarefas da 0.0.8 sem confirmação do usuário.

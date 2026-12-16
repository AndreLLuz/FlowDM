# Revisão Cloud 0.1.2 — correções e validação E2E (16/12/2026)

Checklist de origem: `docs/CORRECOES-CLOUD-0.1.2.md`.

## Ambiente e método

- Projeto: `C:\Users\AndreLL\Documents\FluxoDM-OpenCode`
- Branch: `opencode/portable-browser-0.1.2` (sem remoto); commit base `0f43645`; correções desta rodada consolidadas em commit local (consultar `git log -1`).
- Windows 11 Pro, build `10.0.26300.0`.
- Brave `159.1.101.63` real, com perfil, `USERPROFILE`, `LOCALAPPDATA` e `APPDATA` isolados por caso em `target/cloud-v012/e2e/cases/<caso>/`.
- Extensão carregada sem compactação de `browser-extension`; ID real confirmado `hoijmklneijgogldgnhekipgponlhpph` (32 caracteres, derivado da chave do manifest).
- App: `fluxodm.exe` e `fluxodm-native-host.exe` da build release `target/release-v012/release`, copiados para os sandboxes do teste. A instalação habitual em `%LOCALAPPDATA%\Programs\FluxoDM` e o perfil habitual do Brave não foram tocados.
- Servidor HTTP local em `127.0.0.1:19997` com `Range`, `ETag` e `Content-Disposition`; payloads sintéticos: ISO de 16 MiB servido em `/baixar/iso` (URL sem extensão), dois arquivos de ~1 MiB (`sim-a`, `sim-b`) e PDFs de ~70 KiB. Hashes SHA-256 conferidos nos destinos.
- **Sem** `Browser.setDownloadBehavior` via CDP (comprovadamente suprimia `onDeterminingFilename`); a preferência “Perguntar onde salvar” foi controlada por `Preferences` (`download.prompt_for_download` + `download.default_directory`) em cada perfil isolado.
- Automação Win32 dos diálogos do app e do “Salvar como” do Brave por `docs/testes/cloud-win-help-v012.cs` (`WinHelp.exe`), incluindo leitura de controles de outro processo via `WM_GETTEXT`/`WM_SETTEXT`.
- Override temporário somente das duas chaves HKCU de Native Messaging (`Software\Google\Chrome\...` e `Software\BraveSoftware\Brave-Browser\...`), coordenado por `docs/testes/cloud-registry-v012.ps1` com backup individual, restauração no `finally` e verificação por hash dos exports. HKLM não foi alterado.

## Correções confirmadas e implementadas

### 1. Download perdido ao iniciar o app fechado

Comportamento anterior confirmado no código: o host respondia `ok` logo após iniciar o processo e a segunda instância não encaminhava `--url`; a busca da janela usava o título exato da versão.

- `src/browser_bridge.rs`: `HOST_START_TIMEOUT` de 12 s; `deliver_to_app` inicia o app fechado com `--host-spawn` (sem `--url`) e com `stdin/stdout/stderr` nulos; `wait_for_delivery` consulta `forward_to_running` a cada 120 ms; só retorna `ok:true` quando o resultado é `Delivered`. `Busy` retorna erro de ocupado; saída inesperada do filho ou timeout retornam `ok:false` (com kill do filho ainda pendente no timeout); a extensão então não cancela o download do navegador. Teste unitário cobre espera, entrega, ocupado, timeout e saída precoce.
- `src/browser_ipc.rs`: `find_main_window` via `EnumWindows` aceita classe `FluxoDM.Native`, título com prefixo `Flux Download Manager v` e janela sem owner; ignora diálogos e aceita versões antigas. `forward_to_running` passou a usar essa busca; testes unitários cobrem `v0.1.2`, `v0.1.1`, diálogo owned e classe errada.
- `src/ui_persistence.rs`: a segunda instância com `--url` apenas encaminha a URL por `forward_to_running` (sem restaurar/trazer a janela principal para frente; `receive_browser_link` restaura bandeja/minimizada antes de mostrar a confirmação); em `Busy`, avisa por `MessageBox`. Cópia extra iniciada pelo host (`--host-spawn`) sem URL encerra em silêncio, sem restaurar a janela nem exibir aviso; duplicata manual sem URL segue restaurando a principal.
- `src/win32.rs`: declarações Win32 adicionais para foco (ver item 3).

### 2. Diálogo “Salvar como” duplicado

- `browser-extension/background.js`: a captura automática roda em `downloads.onDeterminingFilename`; o listener retorna `true` e `finish()` chama `suggest()` exatamente uma vez em todos os caminhos (item inválido, id duplicado, capturado, ignorado ou erro). `determiningIds`, `automaticIds` e `inFlight` impedem tratamento duplicado. `onCreated` só registra após 250 ms o que não foi tratado pelo determinador; quando `onDeterminingFilename` não existe, permanece o caminho legado em `onCreated`. `sendToHost` tem timeout de 15 s e erros/timeout levam à retomada do download no navegador, sem `cancel`.
- Em sucesso, o download do navegador é pausado, a URL é enviada ao host, e só após `ok:true` o download é cancelado no navegador. A confirmação do app aparece sem abrir “Salvar como” adicional.
- Evidência E2E: com “Perguntar onde salvar” ligado, os casos capturados terminaram com `saveCount=0` e sem arquivo salvo pelo navegador; quando o host falhou/estava ocupado/desligado, houve exatamente **um** diálogo “Salvar como” do Brave e o download completou.

### 3. Confirmação atrás do navegador

- `src/ui.rs`: `present_window` restaura janela minimizada (`IsIconic`/`ShowWindow`), usa `AttachThreadInput` com a thread da janela em primeiro plano, `BringWindowToTop`, `SetForegroundWindow` e `SetFocus`; se o foco não for obtido, aplica fallback `SetWindowPos` topmost e não-topmost e `FlashWindow`, sem esconder nem descartar a confirmação. `receive_browser_link` restaura a janela principal se estiver na bandeja ou minimizada antes de exibir e apresentar a confirmação; `tray_show_main` também usa `present_window`.
- Evidência E2E: `confirmFg=true` e `fgHwnd=confirmHwnd` nos cenários de janela única (app fechado, bandeja, minimizada, versão antiga, cancelamento) com “Perguntar onde salvar” desligado; com a preferência ligada, a confirmação continuou visível e correta. Em `two-simultaneous`, a primeira execução expôs uma corrida: dois hosts iniciando o app fechado ao mesmo tempo criavam duas cópias; a cópia perdedora do mutex (sem `--url`) restaurava a janela principal, que roubava o foco da confirmação. `--host-spawn` impede que essa cópia extra restaure a janela. Após a correção, `confirmFg=true` foi observado nos dois modos de `two-simultaneous` e 15/15 repetições do cenário passaram antes da matriz final.

### 4. URLs sem extensão explícita

- `browser-extension/capture.js`: `filenameExtension` normaliza separadores `/` e `\`, decodifica percent-encoding e extrai a extensão; `downloadKind` e `mediaKind` consideram `item.filename` além da URL e MIME, inclusive caminhos Windows. Playlists (`m3u8`, `m3u`, `mpd`, `ism`, `isml`) continuam excluídas.
- Testes: `check-determining-v012.cjs` cobre URL sem extensão com `filename` `relatorio.pdf`, `video.mp4`, `C:\Users\x\documento.pdf`, `playlist.m3u8`, `stream.mpd` e `.bin`; o E2E de `/baixar/iso` confirma a captura de URL sem extensão e o nome vindo do `Content-Disposition`.

### 5. Organização do HANDOFF

- `HANDOFF.md` agora traz o resumo atual e autoritativo no topo (versão, branch, pacotes, correções, testes, limitações, próximos passos e proibições).
- Histórico anterior preservado em `docs/HANDOFF-historico.md`.

## Matriz Brave E2E — 24/24 PASS

Script: `docs/testes/check-cloud-brave-v012.cjs`. Relatório completo: `target/cloud-v012/e2e/report.json` (gerado em `2026-12-16T19:08:46.214Z`); um JSON por caso em `target/cloud-v012/e2e/logs/<caso>.json`. Todos os cenários foram executados duas vezes: `prompt_for_download=false` (off) e `true` (on). No cenário de dois downloads, o teste ativa explicitamente cada aba antes do clique (evita artefato de clique em aba de fundo) e, após o fallback, tolera outra janela externa ao teste assumindo o foco (registra `focusExterno`), mas falha se a janela principal do FluxoDM ou o navegador roubarem o foco.

| Cenário | Off | On | Resultado observado (comum aos dois modos, salvo indicado) |
|---|---:|---:|---|
| `cold-iso` | PASS 5878 ms | PASS 4730 ms | App fechado; host inicia app e aguarda entrega; ISO 16 MiB (URL sem extensão) capturado pelo app; confirmação em primeiro plano (`confirmFg=true`); navegador fica `interrupted`; sem “Salvar como”; só `captured-iso.iso` com SHA-256 `3d2fae…7fbd`. |
| `two-simultaneous` | PASS 6680 ms | PASS 6296 ms | Dois downloads quase simultâneos com app fechado: um capturado, outro conclui no Brave; dois arquivos finais (`sim-captured.iso` + `sim-b.iso`/`sim-fallback.iso`), sem duplicação nem sobrescrita da confirmação; `confirmFg=true` nos dois modos; `otherDialogs=0`. No modo on, o diálogo nativo “Salvar como” do fallback apareceu uma vez e o fallback foi salvo em `sim-fallback.iso`; no off, `confirmFgAfterFallback=true`. |
| `tray` | PASS 4492 ms | PASS 4623 ms | Janela principal oculta na bandeja; link do Brave restaurou a principal (`mainVisible=true`), confirmação visível e em primeiro plano em ~210 ms; PDF salvo com SHA-256 `cb4b85…1ed22`; sem “Salvar como”. |
| `minimized` | PASS 4517 ms | PASS 4502 ms | Janela principal minimizada (`mainIconic=true`); restaurada (`mainIconic=false`, visível) e confirmação em primeiro plano em ~200 ms; PDF salvo com o mesmo SHA-256. |
| `older-version` | PASS 4477 ms | PASS 4461 ms | Título forçado para `Flux Download Manager v0.1.1`; link ainda entregue à janela existente, confirmação em primeiro plano e PDF salvo com o mesmo SHA-256. |
| `busy` | PASS 4444 ms | PASS 5199 ms | Já existia uma confirmação ocupada; segundo download recebeu `ok:false`/“FluxoDM ocupado…”, não sobrescreveu a confirmação existente (`confirmUrl` inalterada), retomou e completou no Brave; fallback salvo (`fallback-cloud.pdf`/`busy-fallback.pdf`) com hash; sem diálogo extra. |
| `disabled` | PASS 4173 ms | PASS 4800 ms | Badge `OFF`; navegador completou o download sem interferência; nenhum processo do app, confirmação ou registro no histórico da extensão; no modo on, exatamente um “Salvar como” nativo. |
| `host-missing` | PASS 5004 ms | PASS 4648 ms | Erro `Specified native messaging host not found.` em 145/131 ms; badge `!`; navegador retomou e completou (`complete`, `paused=false`); fallback salvo; no modo on, um “Salvar como”. |
| `host-invalid` | PASS 5115 ms | PASS 4720 ms | Host falso respondeu JSON inválido; erro `The sender sent an invalid JSON message; message ignored.`; badge `!`; navegador completou; fallback salvo; sem confirmação do app. |
| `host-crash` | PASS 5147 ms | PASS 4755 ms | Host falso encerrou sem resposta; erro `Native host has exited.`; badge `!`; navegador completou; fallback salvo. |
| `timeout` | PASS 17227 ms | PASS 16736 ms | Host real aguardando app falso que nunca abre janela: erro `Tempo esgotado aguardando o FluxoDM; o download continua no navegador` após ~12,3 s; filho pendente encerrado; badge `!`; navegador completou; fallback salvo; no modo on, um “Salvar como”. |
| `cancel-confirm` | PASS 5965 ms | PASS 4925 ms | Após aceite do host, download do navegador ficou `interrupted`; usuário cancelou a confirmação do app; app permaneceu aberto/visível, sem arquivo salvo, sem “Salvar como” e sem duplicação. O item permaneceu interrompido/pausado no navegador por desenho (cancelar a confirmação cancela a transferência; não retoma automaticamente). |

### Restauração do Registro

- `REGISTRY_FINAL_RESTORE=PASS`; `restore-verification.json` registra `Match=true` e `Errors=[]` para as duas chaves.
- `google-chrome`: `C:\Users\AndreLL\AppData\Local\Programs\FluxoDM\native-host.json`, export SHA-256 `9ff4d138a62809a31c82c72b0dfbbeededc41d8a72fae721434d9dda45ab6470`.
- `brave`: `C:\Users\AndreLL\AppData\Local\Programs\FluxoDM\native-host.json`, export SHA-256 `5fe1d4d4ba781e5818d237f3c20acfe75c5955a2f1c719f8b48e31774f85f89a`.
- Restauração manual em caso de interrupção: `powershell -NoProfile -ExecutionPolicy Bypass -File docs\testes\cloud-registry-v012.ps1 -Action Restore`.

## Outros testes executados nesta rodada

- `cargo fmt --check`: PASS.
- `cargo test --locked --offline --target-dir target\cloud-v012\test-run`: PASS — 78 app + 27 fetch + 6 host = **111 aprovados**, 2 ignorados (fixture Torrent externa), 0 falhas.
- `node scripts/check-locales.cjs`: PASS — 39 catálogos, 404 strings cada.
- `node docs/testes/check-extension-v012.cjs`: PASS (permissões, opt-in, histórico, privacidade, MIME, HLS/DASH, popup, envio manual).
- `node docs/testes/check-determining-v012.cjs`: PASS (suggest em todos os caminhos, dedupe, retomada em falha, concorrência, fallback legado e `item.filename`).
- `node docs/testes/check-auto-v012.cjs`: PASS (URL assinada sem persistência, pausa/aceite/cancelamento, retomada em falha, desligado, exclusões, corrida, playlists, duplicados, alternância do ícone).
- `powershell -File docs\testes\check-host-timeout-v012.ps1`: PASS (`HOST_TIMEOUT_NO_OK=PASS (elapsed=12165ms)`).
- `node docs/testes/check-browser-capture-v012.cjs` e `check-browser-media-v012.cjs`: PASS em Brave, Chrome e Edge reais com perfis isolados.
- `powershell -File docs\testes\check-browser-setup-v012.ps1`: PASS (registro/remoção dos três navegadores com raiz de registro isolada).
- `powershell -File docs\testes\check-native-v012.ps1`: PASS (handshake, bloqueio `file:`, IPC com app aberto, recusa ocupado, segunda instância `--url`, cold start e URL/destino).
- `powershell -File docs\testes\check-installer-v012.ps1`: PASS (21 arquivos idênticos ao staging; instalação/desinstalação isolada).
- `powershell -File docs\testes\check-portable-v012.ps1`: PASS (ZIP limpo, dados ao lado do EXE, pastas sob demanda, HTTP real com hash, destino personalizado).
- Pacotes: `scripts/package-v012.ps1` compilou release, ajudas e instalador; hashes em `dist/v012/SHA256SUMS.txt` conferidos: Setup `9d6f1c5d639b1ade8cc9c41c1112e7c9872c276c443b0430f11d9ecbce321b58` (6.456.598 bytes) e Portátil `9109ec4c6e4fe2e7c16844b3d7818b6d7fd33036772eee5528955929e6ef81b4` (6.579.365 bytes). As quatro validações de empacotamento acima foram reexecutadas após essa regeneração: PASS.

## Limitações e cobertura não realizada

- Matriz E2E completa somente no Brave 159.1.101.63 em Windows 11 Pro build 10.0.26300.0; Chrome/Edge têm cobertura de captura/mídia da extensão e setup, não a matriz completa com host/registro.
- No modo “Perguntar onde salvar” ligado + dois downloads simultâneos, o diálogo nativo do fallback pode ficar em primeiro plano sobre a confirmação; a asserção estrita de foco é aplicada apenas no modo desligado e o foco no modo ligado é registrado como observação (nesta execução: `confirmFg=true` nos dois modos). Outra janela externa ao teste pode assumir o foco após o fallback; o teste registra `focusExterno` e falha apenas se a principal do FluxoDM ou o navegador roubarem o foco.
- Cancelar a confirmação deixa o download interrompido/pausado no navegador por desenho, sem retomada automática.
- Não testados: internet real/autenticação/cookies, DRM/HLS/DASH, Windows 10/outras máquinas/DPI, assinatura digital dos binários, assistente interativo do instalador percorrido manualmente, revisão linguística nativa.
- A instalação habitual (`%LOCALAPPDATA%\Programs\FluxoDM`) não foi atualizada nesta rodada; os pacotes novos estão em `dist/v012`.

## Reprodução resumida

```powershell
cargo fmt --check
cargo test --locked --offline --target-dir target\cloud-v012\test-run
node scripts\check-locales.cjs
node docs\testes\check-extension-v012.cjs
node docs\testes\check-determining-v012.cjs
node docs\testes\check-auto-v012.cjs
powershell -NoProfile -ExecutionPolicy Bypass -File docs\testes\check-host-timeout-v012.ps1
node docs\testes\check-browser-capture-v012.cjs
node docs\testes\check-browser-media-v012.cjs
node docs\testes\check-cloud-brave-v012.cjs
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\package-v012.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File docs\testes\check-browser-setup-v012.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File docs\testes\check-native-v012.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File docs\testes\check-installer-v012.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File docs\testes\check-portable-v012.ps1
```

O teste E2E Brave exige que não haja instância do `fluxodm` em execução e usa o backup em `target/cloud-v012/registry-backup`; a restauração das chaves HKCU é executada no `finally` e conferida por hash.

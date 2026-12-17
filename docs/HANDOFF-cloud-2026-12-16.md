# FluxoDM 0.1.2 — Handoff atual (16/12/2026)

Este é o resumo atual e autoritativo. O histórico completo das etapas anteriores foi preservado em `docs/HANDOFF-historico.md`.

## Estado do repositório e pacotes

- Versão: **0.1.2 experimental**.
- Branch local: `opencode/portable-browser-0.1.2`, sem remoto configurado.
- Commit base desta cópia: `0f43645 docs: replace showcase images with recropped versions`.
- As correções da revisão Cloud e a documentação desta rodada foram consolidadas em **commit local** imediatamente posterior à base; conferir o hash atual com `git log -1 --oneline`. **Nenhum push, tag ou GitHub Release foi criado.**
- Pacotes regenerados em `dist/v012`:
  - `FluxoDM-Setup-0.1.2-x64.exe` (6.456.598 bytes) — SHA-256 `9d6f1c5d639b1ade8cc9c41c1112e7c9872c276c443b0430f11d9ecbce321b58`
  - `FluxoDM-Portable-0.1.2-x64.zip` (6.579.365 bytes) — SHA-256 `9109ec4c6e4fe2e7c16844b3d7818b6d7fd33036772eee5528955929e6ef81b4`
  - `SHA256SUMS.txt` confere com os dois arquivos.
- Build release usada nos testes e no empacotamento: `target/release-v012/release/fluxodm.exe` e `fluxodm-native-host.exe`.
- A instalação habitual em `%LOCALAPPDATA%\Programs\FluxoDM` **não foi alterada nesta rodada**. Os pacotes novos estão em `dist/v012`; o usuário decide quando reinstalar.
- Itens mantidos fora do commit, conforme instrução/decisão pendente: as quatro imagens soltas na raiz (`paypal_crop.png`, `pix_corrigido.png`, `Pay_Pal_Logo_wine_86248225b5.svg`, `Pix_(Brazil)_logo.svg`), `OPENCODE-INICIO.md` (instrução local da cópia) e `target-baseline-test.log` (log local). `target/` permanece ignorado.

## Revisão Cloud — itens encerrados

Checklist original: `docs/CORRECOES-CLOUD-0.1.2.md`. Relatório com evidências e matriz: `docs/testes/cloud-v012.md`.

1. **Download perdido com o app fechado**: host Native Messaging só responde `ok:true` após `forward_to_running` retornar `Delivered`; cold start inicia o app com `--host-spawn` (sem `--url`) e com stdio isolado, aguarda até 12 s, mata o filho pendente e devolve `ok:false` em timeout/saída/erro para o navegador retomar. A busca da janela usa classe `FluxoDM.Native` + prefixo `Flux Download Manager v` sem owner, aceitando versões anteriores. Segunda instância com `--url` apenas encaminha e encerra; cópia extra iniciada pelo host (`--host-spawn`) sem URL encerra em silêncio sem restaurar a janela; duplicata manual continua restaurando a principal.
2. **Diálogo “Salvar como” duplicado**: captura automática movida para `downloads.onDeterminingFilename`, retornando `true` e chamando `suggest()` em todos os caminhos; deduplicação por id e fallback legado em `onCreated` quando a API não existe; timeout de 15 s no envio ao host, com retomada do download no navegador em falha.
3. **Confirmação atrás do navegador**: `present_window` restaura janela minimizada e tenta `AttachThreadInput` + `BringWindowToTop` + `SetForegroundWindow` + `SetFocus`, com fallback `SetWindowPos` topmost/não-topmost + `FlashWindow`; `receive_browser_link` restaura a principal da bandeja/minimizada antes de mostrar a confirmação. Em dois downloads simultâneos com o app fechado, a cópia extra do app não traz mais a janela principal para frente.
4. **URLs sem extensão**: `capture.js` passa a considerar `item.filename` (inclusive caminhos Windows e nomes percent-encoded) em `downloadKind`/`mediaKind`, mantendo exclusão de playlists HLS/DASH.
5. **Organização do HANDOFF**: este resumo no topo; histórico movido para `docs/HANDOFF-historico.md`.

## Testes efetivamente executados em 16/12/2026

- `cargo fmt --check`: PASS.
- `cargo test --locked --offline --target-dir target\cloud-v012\test-run`: PASS — **78** testes do app + **27** fetch + **6** host = **111 aprovados**, **2 ignorados** (fixture Torrent externa), **0 falhas**.
- Node/regressão: `check-locales.cjs` (39 catálogos × 404 chaves), `check-extension-v012.cjs`, `check-determining-v012.cjs`, `check-auto-v012.cjs`: PASS.
- `docs/testes/check-host-timeout-v012.ps1`: PASS (`elapsed=12165 ms`).
- `check-browser-capture-v012.cjs` e `check-browser-media-v012.cjs`: PASS em Brave, Chrome e Edge reais, perfis isolados.
- **Matriz Brave E2E**: `docs/testes/check-cloud-brave-v012.cjs` — **24/24 PASS** (12 cenários × “Perguntar onde salvar” desligado/ligado): ISO sem extensão com app fechado, dois downloads simultâneos, bandeja, janela minimizada, versão antiga (título `v0.1.1`), app ocupado, integração desativada, host ausente, resposta inválida, host encerrado, timeout e cancelamento da confirmação. Relatório local: `target/cloud-v012/e2e/report.json` (gerado em `2026-12-16T19:08:46.214Z`); logs por caso em `target/cloud-v012/e2e/logs/`.
- Durante a validação, execuções repetidas de `two-simultaneous` revelaram que duas cópias do app iniciadas pelo host podiam trazer a janela principal para frente e roubar o foco da confirmação; corrigido com `--host-spawn`. O teste também passou a ativar cada aba antes do clique (evita artefato de clique em aba de fundo) e, após o fallback, tolera outra janela externa assumindo o foco (registrando `focusExterno`), falhando se a principal do FluxoDM ou o navegador roubarem o foco. Após as correções: 15/15 repetições de `two-simultaneous` PASS e matriz final 24/24 PASS.
- Override temporário das duas chaves HKCU (`Google\Chrome` e `BraveSoftware\Brave-Browser` `NativeMessagingHosts\br.com.fluxodm.bridge`) com backup, restauração automática e conferência final: **PASS** — valores restaurados para `C:\Users\AndreLL\AppData\Local\Programs\FluxoDM\native-host.json` e hashes dos exports iguais aos originais. HKLM, binários instalados e perfil habitual do Brave não foram alterados.
- Validações de empacotamento: `check-browser-setup-v012.ps1` (3 navegadores, raiz de registro isolada), `check-native-v012.ps1` (inclui segunda instância `--url`), `check-installer-v012.ps1` (21 arquivos idênticos, instalação/desinstalação isolada) e `check-portable-v012.ps1` (ZIP limpo, HTTP real, pastas sob demanda, hash): PASS.

## Limitações e o que não foi testado

- Matriz E2E completa executada somente no **Brave 159.1.101.63** (Windows 11 Pro, build 10.0.26300.0), com perfis isolados por caso. Chrome e Edge foram cobertos apenas por captura/mídia da extensão e pelo teste isolado do assistente; não declarar a matriz E2E completa aprovada nesses navegadores.
- No cenário de dois downloads simultâneos, a asserção estrita de foco da confirmação é aplicada com “Perguntar onde salvar” desligado; com ligado, o foco é registrado como observação (nesta execução: primeiro plano nos dois modos). O diálogo nativo “Salvar como” do download de fallback pode ficar em primeiro plano quando a preferência está ligada; o teste valida confirmação visível/URL, ausência de duplicação e dois arquivos finais corretos. Outra janela externa ao teste pode assumir o foco após o fallback (registrado em `focusExterno`); falha apenas se a janela principal do FluxoDM ou o navegador roubarem o foco.
- Cancelar a confirmação no FluxoDM deixa o download correspondente interrompido/pausado no navegador, sem arquivo salvo e sem retomada automática (comportamento intencional).
- Testes E2E usam servidor HTTP local com Range/ETag e payloads sintéticos; não cobrem internet real, autenticação/cookies, DRM, HLS/DASH, Windows 10, outras máquinas/DPI, assinatura digital dos binários nem revisão linguística nativa.
- O instalador foi validado silenciosamente em sandbox; o assistente interativo do instalador não foi percorrido manualmente nesta rodada.

## Próximos passos e proibições

- Usuário conferir a 0.1.2 e decidir o destino das quatro imagens da raiz antes de qualquer novo commit que as inclua.
- **Não fazer push, não criar GitHub Release, não adicionar remoto e não iniciar a 0.1.3.**
- Não alterar `C:\Users\AndreLL\Documents\FluxoDM-Chat`, outras cópias, HKLM, binários instalados nem o perfil habitual do Brave sem autorização explícita.
- Se uma execução de teste for interrompida abruptamente após o override, restaurar as chaves HKCU com:
  `powershell -NoProfile -ExecutionPolicy Bypass -File docs\testes\cloud-registry-v012.ps1 -Action Restore`

## Referências

- Checklist: `docs/CORRECOES-CLOUD-0.1.2.md`
- Relatório principal desta rodada: `docs/testes/cloud-v012.md`
- Relatórios históricos com notas de atualização: `docs/testes/automatic-v012.md`, `docs/testes/native-fix-v012.md`, `docs/testes/v0.1.2.md`
- Histórico completo do handoff: `docs/HANDOFF-historico.md`
- Pacotes: `dist/v012/`

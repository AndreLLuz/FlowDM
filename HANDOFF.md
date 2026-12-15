# HANDOFF.md — FluxoDM 0.1.0 concluída localmente; GitHub e etapa seguinte aguardam aprovação

**Atualização:** 14/12/2026. Este arquivo permite continuar no chat atual ou em novo chat se a conversa ficar lenta.

## 1. Regras de acesso, segurança e Git

- Projeto independente **FluxoDM**, gerenciador Rust + Win32 com identidade visual própria, inspirado em funcionalidades do IDM.
- **Única pasta de desenvolvimento autorizada:** `C:\Users\AndreLL\Documents\FluxoDM-Chat`. Não modificar o projeto original do Work nem outras cópias.
- **Remote Desktop Commander:** PC `DESKTOP-ANDRELL`, deviceId `74384fff-5c5d-4255-9a88-59fabc0a98f0`.
- Branch local `main`; remoto `https://github.com/AndreLLuz/FluxoDM.git`. A 0.0.9 terminou no commit `a5f610c`. Para o commit da 0.1.0, consultar `git log -1 --oneline` e garantir `git status --short` vazio após commit.
- **NÃO executar git push, GitHub Release, tornar repo público nem instalar extensão no perfil habitual sem autorização EXPRESSA do usuário.** Usuário quer analisar a 0.1.0 e decidir depois quando salvar no GitHub.
- Não alterar HKCU/HKLM, Defender/firewall/Portmaster, associações de arquivos/protocolos, início automático, políticas de navegador ou arquivos pessoais. O HKCU Native Messaging do usuário continua apontando para o **host v0.0.7** em Brave/Chrome/Edge (autorizado em etapa anterior). Os manifests v010 são gerados apenas localmente.
- Usuário vai mandar **prints das abas do IDM** para comparar funcionalidades e melhorar progressivamente; preservar estilo, cores e logo originais do FluxoDM. Nenhuma próxima versão deve iniciar sem pedido/autorização.

## 2. Versões anteriores (preservadas)

- **0.0.1–0.0.3:** interface Rust/Win32, motor HTTP, versão inicial de Magnet/Torrent e logo.
- **0.0.4:** HTTP/HTTPS até 8 conexões Range reais com ETag forte, fallback seguro, pausa/retomada.
- **0.0.5:** catálogo histórico `downloads-v1.dat` (SHA-256, gravação atômica, sem retomar rede automaticamente).
- **0.0.6:** filas, prioridades, categorias e pastas, horários de agendamento local, exclusões confirmadas e ícone próprio.
- **0.0.7:** extensão Chromium MV3 Brave/Chrome/Edge, envio manual de links via Rust Native Messaging e WM_COPYDATA com confirmação.
- **0.0.8:** observação opt-in dos downloads do navegador sem cancelamento, scanner manual de mídia direta sem DRM/HLS/DASH, lista de links até 35.
- **0.0.9:** vários torrents/magnets independentes na lista principal, seleção/velocidade individual, histórico `torrents-v1.dat` e retomada manual validada. Marcador `.fluxodm-torrent-v009` propositalmente preservado.

## 3. 0.1.0 — principais implementações

### a) **Janela de download completo solicitada no screenshot IDM**

Arquivo novo `src/ui_file_actions.rs`, incluído em `src/ui.rs`. Antes a janela de conclusão criava os botões **Abrir**, **Abrir com...** e **Abrir pasta** todos desabilitados. Agora os três são **habilitados somente quando** o registro realmente estiver concluído, for HTTP/HTTPS e o arquivo final existir no destino absoluto. **Abrir** usa `ShellExecuteW("open")` (app padrão Windows); **Abrir com...** usa `ShellExecuteW("openas")` (seletor de aplicativos); **Abrir pasta** usa `SHParseDisplayName`, `ILFindLastID` e `SHOpenFolderAndSelectItems` para abrir o Explorer com o arquivo selecionado. Os arquivos não são executados pelo cmd/shell de texto, e o usuário precisa clicar. A janela guarda o ID da tarefa `complete_download_id` para não abrir outro item após trocar a seleção. A ação aparece também no contexto da lista quando apropriada.

**Teste GUI:** `docs/testes/check-complete-v010.ps1` baixou PDF local de 8 MiB com 4 conexões reais, conferiu SHA-256, três botões habilitados, mesmo estado após reabrir. Testou o caso de arquivo removido **somente do sandbox**, restaurado como erro, sem popup de conclusão falso. Não automatizou clique em Abrir/Abrir com para não iniciar programas externos nem selecionar associações na área de trabalho habitual; teste visual real a realizar pelo usuário.

### b) **Conexões HTTP por download**

`src/model.rs`: `Download.connections:u8` validado em 1,2,4,8, padrão8. `src/transport_segmented.rs`: `run_transfer_auto_into_with_connections` faz streaming com 1 conexão, ou até N intervalos HTTP `Range` quando possível, usando `ETag` forte e fallback. A retomada mantém os segmentos anteriormente validados (protege .part). `src/engine.rs` passa seleção ao worker real. Na janela de confirmação `open_confirm`, `COMBOBOX` 316 permite 1,2,4,8 **por novo arquivo**. `src/ui_persistence.rs` evoluiu formato do catálogo `downloads-v1.dat` para versão2 adicionando byte de conexões; **leitura v1 permanece compatível e migra para 8 por padrão**, com testes de roundtrip e v1. Scripts 0.1.0 validaram os quatro modos com requisições HTTP reais e bytes exatos.

### c) **Opções avançadas e persistência**

Janela `Configuracoes do FluxoDM - Avancado` (intencionalmente sem acentos no **título** da janela para facilitar testes no Windows PowerShell 5), aberta pelo comando principal 106. Campos: combo 531 padrão1/2/4/8, checkbox 532 mostrar conclusão, 533 tema escuro, 534 lembrar pasta/categoria; botão535 Salvar,536 Cancelar. Removidas opções antigas não funcionais de inicialização automática/captura clipboard.

Novo `src/ui_settings.rs` salva `%LOCALAPPDATA%\FluxoDM-Chat\options-v1.dat` com JSON+SHA256, versão e tamanho limitado e MoveFileExW atômico. Erro/corrupção preserva arquivo e bloqueia escrita automática. Lê ao abrir, salva ao pressionar Salvar e ao encerrar; alterações de tema/aviso também salvam. Teste GUI `docs/testes/check-options-v010.ps1`: default8, Cancelar sem gravação, Salvar2, leitura de JSON e reabrir com2 restaurado: PASS.

### d) Arquivos, versões e scripts

- `Cargo.toml`, `Cargo.lock`, `src/browser_bridge.rs`, `src/browser_ipc.rs`, `src/ui.rs`, `src/ui_queues.rs`, `browser-extension/manifest.json`, `browser-extension/popup.html`: versão 0.1.0.
- Main title: `FluxoDM v0.1.0 - Downloads`. Torrent dialog: `FluxoDM 0.1.0 - Torrent / Magnet`. Filas: `FluxoDM 0.1.0 - Filas, categorias e agendamento`. Confirm download: `Informação do arquivo de download`, Complete: `Download completo`.
- Binários: `target\release-v010\release\fluxodm.exe`, `fluxodm-native-host.exe`; manifesto gerado `native-host.json` para ID de extensão dos **perfis de testes** `pnbiigcecedndhbepnobijmgnkhifmag` sem escrita HKCU.
- Scripts: `docs/testes/check-complete-v010.ps1`, `check-options-v010.ps1`, `check-native-v010.ps1`, `check-queue-integration-v010.ps1`, `check-default-folders-v010.ps1`, `check-delete-v010.ps1`, `check-scheduler-v010.ps1`, `check-torrent-gui-v010.ps1`; `check-extension-v010.cjs`, `check-browser-capture-v010.cjs`, `check-browser-media-v010.cjs`. Scripts `scripts/Prepare-NativeHost-v010.ps1` e `Register-NativeHost-v010.ps1` continuam **opt-in**, sem registro executado.
- Relatório `docs/testes/v0.1.0.md`, README, CHANGELOG, roadmap atualizados.

## 4. Testes realmente executados e aprovados

- `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `cargo build --release --locked --offline --target-dir target\release-v010`: PASS. **65 testes Rust do app + 27 transport +4 host = 96 execuções aprovadas**, **2 testes de fixture Torrent ignorados por padrão**, e executados explicitamente com fixture.
- Configurações de **1, 2, 4, 8 conexões HTTP**: localhost real, contagem de requests e bytes exatos; entradas inválidas rejeitadas. Erro de fixture WSAEWOULDBLOCK descoberto e corrigido no socket de servidor de teste (aceites bloqueantes).
- Teste GUI opções `check-options-v010.ps1`: **PASS**. Teste GUI arquivo completo `check-complete-v010.ps1`: **PASS** (PDF 8MiB, SHA256, botões ativos antes/após reiniciar; arquivo ausente reclassificado).
- `check-native-v010.ps1`: **PASS**: hello/invalid, cold/hot IPC e diálogo ocupado.
- `check-default-folders-v010.ps1`, `check-delete-v010.ps1`: **PASS**.
- `check-queue-integration-v010.ps1`: **PASS**, 3 downloads HTTP reais, prioridades, limites, pausa/reiniciar e SHA256 correto, histórico.
- `check-scheduler-v010.ps1`: **PASS**, início 14/12/2026 às **21:57:01**, parada às **21:58:00**.
- `check-torrent-gui-v010.ps1`: **PASS**, dois torrents simultâneos, duas pastas, pause/fechar/abrir, recuperar, 4 arquivos SHA256, excluir Sim/Não preservando arquivos, persistência.
- Dois testes `torrent::transfer_tests` com fixture loopback executados explicitamente: **PASS**. Fixture gerada `target/torrent-fixture-v010`; processo de fixture foi encerrado após testes.
- `node docs/testes/check-extension-v010.cjs` e `check-browser-capture-v010.cjs`, `check-browser-media-v010.cjs`: **PASS** com Brave, Chrome e Edge reais **em perfis isolados de teste**.
- Testes HTTP reais e opções usam perfis `target\...`, não arquivos do usuário.
- **Observação:** não há teste automatizado de clicar em Open/OpenWith (poderia abrir/executar aplicativo e alterar associação externa); usuário verificará manualmente com arquivo de confiança. Explorer folder selection implementado com APIs reais. Verificar manualmente antes de classificar pronto para distribuição pública.

## 5. Limitações e continuidade

- Versão 0.1.0 **experimental**, não estável para distribuição pública. Faltam testes Windows 10/11 em outras máquinas, DPI, downloads multi-GB externos, redirecionamentos 3xx e auth/cookies HTTP, auditoria transitiva e seleção visual de arquivos.
- A extensão MV3 não intercepta downloads automaticamente, apenas observa opt-in e oferece envio manual; DRM/HLS/DASH não suportados.
- Não alterar Windows registry ou políticas de segurança; **HKCU host v007 permanece registrado**, não migrar sem autorização.
- Git `main` commit final da v0.1.0 ainda deve ser conferido (`git log -1`); **não fazer git push sem aprovação explícita do usuário.**
- O próximo objetivo do usuário: **enviar prints de cada aba do IDM**, comparar passo a passo, ajustar funcionalidades e UI. Considerar backup em GitHub **somente mediante aprovação** e, preferencialmente, repositório privado enquanto experimental. Não iniciar nova versão/release até o usuário decidir.

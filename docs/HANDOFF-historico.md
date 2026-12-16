# Hist?rico do HANDOFF.md ? preservado em 16/12/2026

Este arquivo cont?m o hist?rico completo do HANDOFF anterior. O estado atual e autoritativo est? em `HANDOFF.md` (raiz). O conte?do abaixo foi movido sem edi??o de conte?do.

---

## Instrução prioritária para a próxima sessão — revisão Cloud da 0.1.2 (16/12/2026)

Antes de qualquer alteração de código, leia `docs/CORRECOES-CLOUD-0.1.2.md`. A revisão é estática e suas hipóteses ainda precisam ser confirmadas; compare-as com as correções Brave/captura registradas logo abaixo para não reintroduzir bugs nem repetir trabalho. Confira branch, HEAD, status, diffs e arquivos não rastreados. Antes do commit local sem push, peça ao usuário que decida o destino das quatro imagens soltas na raiz (`paypal_crop.png`, `pix_corrigido.png`, `Pay_Pal_Logo_wine_86248225b5.svg`, `Pix_(Brazil)_logo.svg`). Só então faça commit local seletivo. Execute a matriz de testes Brave descrita no checklist. Ao final, regenerar EXE e ZIP, atualizar relatórios e HANDOFF, declarar exatamente o que foi testado. **Sem push/GitHub e sem iniciar 0.1.3.**

## Extensão simplificada e captura automática — 16/12/2026

O usuário autorizou simplificar a extensão e assumir downloads automaticamente. Ícone alterna integração sem popup; OFF indica desligado. Botão direito > Opções e diagnóstico mantém controles avançados. Novas preferências padrão ativam detecção/captura. Downloads HTTP/HTTPS compatíveis são pausados, enviados ao app e cancelados no navegador após abertura da confirmação; falha de conexão retoma no navegador. URLs assinadas são encaminhadas sem registro na lista da extensão. Clique real no Brave -> app instalado -> download 262144 bytes com SHA-256 passou. Testes unitários e de regressão passaram. Ver docs/testes/automatic-v012.md para limites, especialmente cookies, DRM e cancelamento no diálogo.

Arquivos instalados e pacotes 0.1.2 atualizados. Recarregar a extensão no navegador. Esta atualização substitui os registros anteriores que diziam que não havia captura automática. Sem GitHub ou início da 0.1.3.
## Correção da integração no Brave — 16/12/2026

- Corrigido BrowserSetup.cs: Brave usa o registro Google/Chrome no Windows, compartilhado com Chrome. A chave antiga desse local apontava para release-v007 removida. A instalação atual já foi reparada.
- Popup usa a versão do manifest, sem título fixo 0.1.0. Assistente e popup instalados atualizados, com backup.
- Teste completo no Brave PASS: navegador real -> extensão instalada -> registro real -> host instalado -> confirmação -> download de PDF de 1024 bytes e SHA-256 correto. Teste em perfil isolado; detalhes/limites em docs/testes/native-fix-v012.md.
- Automação CDP adicional de Chrome/Edge não concluída; não declarar esses testes ponta a ponta aprovados. Registro Edge temporário foi restaurado.
- Pacotes 0.1.2 recompilados; permanece sem interceptação automática de cliques. Recarregar a extensão no Brave para atualizar o popup. Sem GitHub e sem iniciar 0.1.3.
# FluxoDM 0.1.2 — etapa local concluída em 15/12/2026

Este estado atual substitui as pendências históricas abaixo. Projeto ativo: C:\Users\AndreLL\Documents\FluxoDM-Chat, branch work/portable-browser-0.1.2.

- Correções da outra IA incorporadas (50 arquivos), com backup em target/merge-backup-20261215-220331.
- Portátil limpo com portable.flag e Data próprio; pastas sob demanda nos dois modos, incluindo Torrents; destinos personalizados preservados.
- Assistente FluxoDM-Browser.exe prepara a integração opcional de Brave/Chrome/Edge sem PowerShell manual. O usuário ainda carrega a extensão no navegador.
- 39 catálogos com 404 chaves, versões de diálogos e ajuda corrigidas.
- 107 testes Rust padrão aprovados e os 2 testes de torrent ignorados aprovados separadamente com fixture loopback. HTTP portátil, torrent/magnet GUI com pausa/reabertura/retomada e hashes, Native Messaging/IPC e captura/mídia nos três navegadores aprovados. Registro do assistente e instalação/desinstalação testados isoladamente.
- Evidências e limitações exatas: docs/testes/v0.1.2.md e target/v012-final-logs. Navegador/host/registro testados em camadas isoladas, sem teste ponta a ponta com o registro habitual. Instalador testado silenciosamente com identidade de teste. Windows 10 e outras máquinas ainda não homologados; dois warnings dead_code preexistentes.
- Pacotes locais: dist/v012/FluxoDM-Setup-0.1.2-x64.exe, FluxoDM-Portable-0.1.2-x64.zip e SHA256SUMS.txt. Build: target/release-v012/release.
- Nenhum push, commit, tag ou Release nesta retomada. Não publicar sem autorização. Não iniciar 0.1.3: aguardar telas e orientações do usuário.
- Próximo passo: usuário conferir visualmente a 0.1.2; depois discutir as telas da 0.1.3.

---
# HANDOFF.md — FluxoDM 0.1.0 concluída localmente; GitHub e etapa seguinte aguardam aprovação

## Atualização 15/12/2026 — correção do espelhamento e retorno dos 39 idiomas

- 39 idiomas ativos (15.717 entradas: 403 por catálogo). Árabe, persa e hebraico usam leitura RTL somente nos textos, sem espelhar a geometria, menus, ícones ou categorias. Os 37 índices anteriores foram preservados; persa e hebraico retornaram como 37/38 e mantêm a ordem de apresentação original.
- Menu: espaço reservado para indicadores e setas; Português (Portugal) e Português (Brasil) diferenciados. O catálogo PT-PT passou por revisão própria; não foi copiado do PT-BR. Revisados também dias da semana e rótulos centrais em persa/hebraico.
- Compilação de conferência: `target/i18n-unmirrored-v011/release/fluxodm.exe`. A compilação anterior foi preservada. Sem publicação ou push.
- Protocolo de conferência: `scripts/review-layout-invariance-v011.ps1` verifica geometria igual à inglesa, ausência de WS_EX_LAYOUTRTL/WS_EX_RIGHT, ordem dos menus, seleção de idioma, rótulos e capturas reais do menu e diálogos em perfil isolado.
- A cobertura completa não equivale a tradução homologada por falantes nativos; manual offline integral permanece PT-BR/EN. Não declarar qualidade linguística integral ou certificação Windows 10.

As seções anteriores são históricas.

**Atualização:** 14/12/2026. Este arquivo permite continuar no chat atual ou em novo chat se a conversa ficar lenta.

## Atualização 15/12/2026 — revisão visual e terminológica de 37 idiomas

- Executável atualizado: `target/i18n-work-v011/release/fluxodm.exe`. Não publicar sem autorização expressa.
- Revisão das telas principais e 48 capturas em 12 idiomas; ver `docs/i18n-v011-visual-review.md` para resultados, logs e pendências.
- Farsi e Hebraico inativos; índices v2 migrados para v3. Árabe ativo com limitações RTL; demais idiomas LTR.
- Correções na ajuda, nomes de fila padrão, dias da semana, retomada, alinhamento e escala. Testes são rodados em perfil isolado. Não considerar a revisão linguística integral concluída.

## Atualização 15/12/2026 — hover da barra (primeira etapa do plano 0.1.1)

- Inspeção inicial: branch `work/ui-refinement-0.1.1`, commit `60602e7`, árvore limpa antes das edições; `main` no baseline 0.1.0 `297eb0c`. Repositório `origin` privado mantido intacto; nenhum commit, push, merge, tag ou Release criado.
- `src/ui.rs`: preservado o sistema owner-draw/subclass Win32 já existente. Agora os botões da barra apresentam fundo suave e contorno discreto no hover, fundo mais firme quando pressionados e fundo normal quando desabilitados; estados claros/escuros e TrackMouseEvent de saída continuam ativos. Ações, ícones e cores existentes não foram alterados.
- Validação: `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `cargo build --release --locked --offline --target-dir target/hover-v011` e `git diff --check` passaram (100 testes aprovados no total, dois Torrent ignorados por fixture). Dois avisos `dead_code` preexistentes.
- Executável atualizado e aberto no Windows: `target/hover-v011/release/fluxodm.exe` (janela principal confirmada por processo). Conferência visual dos estados hover/pressionado/desabilitado permanece com o usuário; não há automação de ponteiro neste acesso remoto.
- Próxima etapa, somente após conferir este visual: tooltips traduzíveis nos 13 botões da barra, sem alterar as ações. Estado local atual: alteração não commitada em `src/ui.rs` e esta documentação.

## Atualização 15/12/2026 — Tooltips da barra (segunda etapa do plano 0.1.1)

- Implementados em `src/ui.rs` os Tooltips Win32 para todos os 13 botões da barra (incluindo Magnet, GitHub e Tema), com registro `TTF_IDISHWND | TTF_SUBCLASS`, atraso inicial 600 ms, auto-ocultação em 15 s e largura máxima escalada por DPI. Cada botão usa seu próprio HWND e o layout grande/pequeno não exige atualização de coordenadas.
- `src/ui_i18n.rs` contém os 13 textos em PT-BR aprovados pelo usuário, além dos correspondentes em inglês; atualização imediata do texto quando o idioma muda e teste de cobertura de todos os 13 IDs nos dois idiomas.
- Aparência: tooltip retangular nativo do Windows, cores claras e texto escuro configurados; o degradê exato da imagem do IDM NÃO foi considerado confirmado neste acesso. A aparência final depende de renderização/tema do Windows e deve ser revisada visualmente pelo usuário. A alternativa custom draw foi descartada para preservar a renderização e a compatibilidade do tooltip nativo.
- Validação local: `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `cargo build --release --locked --offline --target-dir target/tooltips-v011` e `git diff --check` concluídos sem erros. Verificação Win32 no desktop confirmou **13 ferramentas registradas** e exibição de popup (`IsWindowVisible`) ao simular hover nos botões Adicionar e Iniciar fila; o teste de mouse restaurou a posição original. A captura GDI da janela layered não mostrou o popup, portanto a aparência/texto visual precisa de confirmação humana.
- Executável iniciado no desktop: `target/tooltips-v011/release/fluxodm.exe`, janela principal `Flux Download Manager v0.1.1`. Não foi criado commit, merge, tag, push ou Release; a versão 0.1.0 continua intacta. Próxima etapa: revisão manual dos tooltips pelo usuário antes do menu Ajuda.

## Atualização 15/12/2026 — Menu Ajuda e manual offline (terceira etapa do plano 0.1.1)

- Branch mantida: `work/ui-refinement-0.1.1`; trabalho **apenas local**, ainda não commitado. Não executar push, merge, tag nem Release. `main`/v0.1.0 preservados.
- Referência inspecionada: na instalação existente do IDM foram identificados `idman.chm`, `tutor.chm`, `scheduler.chm` e `grabber.chm`; `hhc.exe` não está disponível. Tentativa de extração para pasta temporária em `target/help-inspection` não extraiu conteúdo. **Nada do IDM foi modificado, copiado para o FluxoDM ou redistribuído**.
- `src/ui_help.rs`: leitor **nativo Win32** (SysTreeView32+RICHEDIT50W) com capítulos, cabeçalhos azuis, fontes legíveis, índice recolhível, Voltar, Imprimir, Opções, janela Sobre com ícone/versão, Dica do dia, links fixos Github, verificação manual de Releases e copiar link por clique. A tentativa inicial de desenhar RTF por callback foi abandonada após falha Win32, substituída por `SetWindowTextW`/formatação segura `EM_SETCHARFORMAT`; a versão atual passou na validação visual.
- Catálogos originais `help/pt-BR/manual.txt` e `help/en-US/manual.txt` (19 capítulos por idioma) são incorporados ao executável por `include_str!`. `scripts/build-help-v011.cjs` gera os manuais `index.html` e copia `help/` ao lado do executável em `target/help-v011/release/help/`; funciona offline, sem instalar HTML Help Workshop.
- `src/ui.rs`: integração Menu Ajuda completo, navegação, eventos, localização dos controles, encerramento correto, atualização de idioma, nova janela Sobre; `src/ui_i18n.rs`: traduções PT/EN dos menus. `docs/help-v011.md`, `README.md` e `CHANGELOG.md` atualizados.
- Testes: `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `cargo build --release --locked --offline --target-dir target/help-v011`, `node scripts/build-help-v011.cjs --release-dir target/help-v011/release`, `git diff --check` aprovados. Visita Win32 comprovou 13 entradas (incluindo separadores) no Menu Ajuda, 19 tópicos, controle `RICHEDIT50W`, Tutoriais/Agendar/Torrent abrem capítulos corretos; janela Sobre e seu logotipo/versão verificados em captura real. O HTML offline foi gerado e empacotado, mas sua aparência/ impressão no navegador deverá ser conferida pelo usuário.
- `target/help-v011/release/fluxodm.exe` é o executável local para usuário testar. **Não foi criado `.chm`**; a ajuda integrada e HTML cumprem as funções offline sem compilador adicional. Próxima fase só depois do usuário aprovar visuais e fluxos: menu Registro/Apoie o FluxoDM.

## Atualização 15/12/2026 — 20 conexões reais e layout da ajuda (etapa adicional da v0.1.1)

- Usuário pediu corrigir faixa cinza truncada e margens/redimensionamento na Ajuda, revisar HTTP/HTTPS e ampliar conexões reais para 1–20 (8 padrão). Branch mantida: `work/ui-refinement-0.1.1`, sem publicações ou commits novos.
- `src/ui_help.rs`: `help_layout` agora converte corretamente coordenadas de cliente físicas para as unidades de posicionamento da janela compactada (85%); a árvore e o leitor acompanham largura/altura. Foi adicionada margem ao editor RichEdit.
- `src/ui.rs`: cabeçalho da Ajuda pintado usando largura real da área de cliente (sem a redução 85% que gerava a faixa branca à direita); combos de opções avançadas e novo download com todas as quantidades de 1 a 20; exibição de 20 segmentos de progresso reais; aviso de que HTTP não é criptografado e HTTPS utiliza certificados TLS validados pelo Windows.
- Motor `src/transport_segmented.rs`, `src/engine.rs`, `src/model.rs`: arrays e callbacks com 20 slots, limites de 1–20 threads para arquivos segmentáveis e tamanho mínimo proporcional. Sem ETag forte/Range ou arquivo pequeno, usa menos conexões ou 1. Comportamento de pausa/retomada e verificação de dados mantido. `src/transport_persistence.rs` valida checkpoints com até 20 segmentos.
- `src/ui_persistence.rs`: catálogo `downloads-v1.dat` **formato interno v3** com 20 slots e leitura compatível de v1/v2 com 8 slots (testes de migração e integridade); `src/ui_settings.rs`: formato de configurações mantém o v2, agora aceita 1–20 sem perder opções anteriores. `src/ui_torrent.rs`: inicialização de arrays ajustada, torrent continua independente.
- `help/pt-BR/manual.txt`, `help/en-US/manual.txt`, `README.md`, `CHANGELOG.md`: documentação do limite de 20 conexões, padrão 8, ressalvas de servidor/tamanho e diferença HTTP sem criptografia vs HTTPS/TLS.
- Testes locais: transferência HTTP por servidor de teste usando 1,2,3,4,6,8,10,12,16,20 conexões efetivas e comparação byte a byte; retomada após reabrir com **20 segmentos e ETag**; testes de recusa de contagem inválida; serialização e migração de histórico v1/v2/v3; complementado pelo conjunto geral. Verificar detalhes e resultado final do último processo de compilação antes de considerar etapa aprovada.
- Build isolada: `target/connections20-v011/release/fluxodm.exe` e pasta `help` correspondente. Depois de validação gráfica e sem instâncias antigas em execução, copiar a build para o caminho anteriormente fixado no Windows `target/disabled-tips-v011/release/fluxodm.exe`, sem alterar o atalho do usuário. **Não publicar Release nem fazer push sem autorização**.

### Validação final — 20 conexões e ajuda em 15/12/2026

- Compilação final concluída em `target/connections20-v011/release/fluxodm.exe` e ativos HTML PT/EN empacotados. `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `cargo build --release --locked --offline --target-dir target/connections20-v011` e `git diff --check` passaram. **105 testes aprovados** (74 no app, 27 no fetch, 4 no host), **2 ignorados** por dependerem de fixture Torrent; 2 avisos dead_code preexistentes.
- Validação real Win32: combobox em Opções avançadas apresenta **20 valores** (seleção inicial 8), janela de novo download também **20 valores**; manual com **19 tópicos**; após redimensionar o manual para 960×620, margens de tela à direita/baixo **9–10 px**, sem sobreposição. Captura de tela do manual comprovou faixa superior cinza até o limite direito, índice e conteúdo preenchendo largura. Screenshot em `target/connections20-v011/preview-help-20.png` (arquivo de teste local apenas).
- O executável do atalho fixado (`target/disabled-tips-v011/release/fluxodm.exe`) foi substituído pela compilação validada após fechar **normalmente** a instância temporária (nenhuma instância concorrente). Backup da cópia anterior em `target/connections20-v011/previous-pinned-fluxodm.exe`. Pasta `help` atualizada no mesmo local. Hash SHA-256 após copiar coincidiu com a build validada. Executável atual aberto por esse caminho, processando normalmente.
- Teste final da versão fixada: X oculta janela, relançamento do executável fixado termina silenciosamente sem criar segunda instância, restaura a janela original, mantém só um processo e mostra 20 valores nas opções. Verificado via Win32 e processo Windows.
- Atenção à migração: o novo programa lê históricos dos formatos v1/v2 e grava em v3; **executáveis antigos não compreendem catálogos v3**. Evitar abrir builds antigas no mesmo perfil após uso da v0.1.1. A versão v0.1.0 no GitHub não foi modificada. Não houve commit/push/merge/tag/Release. Próximo passo, somente após conferência do usuário, é a etapa 04 (Menu Registro/Apoie o FluxoDM).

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

## Atualização de continuidade — menu Tarefas 0.1.1 (em avaliação)

- O usuário autorizou iniciar o refinamento local e reservou GitHub para possível publicação/backup somente por volta da versão 2.0. Não fazer push nem Releases.
- Branch atual: work/ui-refinement-0.1.1. A branch main e a referência 0.1.0 não foram modificadas.
- A limpeza anterior removeu somente diretórios gerados de build/teste 0.0.3–0.0.9 dentro de target; fontes, scripts, relatórios, histórico Git e build release-v010 foram preservados.
- Alterado src/ui.rs nesta primeira etapa: menu Tarefas agora possui Adicionar novo download, Adicionar torrent/Magnet, comandos de lote (desabilitados), captura de site (desabilitada), coletor de links (desabilitado), submenus Exportar/Importar com opções desabilitadas e Sair. Os três comandos ativos continuam usando handlers existentes.
- Exportação/importação, lotes, Grabber e coletor ainda não foram implementados; estão desabilitados intencionalmente.
- Build local: target\release-v011\release\fluxodm.exe. cargo fmt --check, cargo check --locked --offline, cargo test --locked --offline (67 aprovados, 2 fixtures torrent ignoradas) e cargo build --release --locked --offline --target-dir target\release-v011 passaram. Permanecem dois avisos Rust dead_code preexistentes em engine.rs e transport_segmented.rs.
- Documentação atualizada em README, CHANGELOG, roadmap e docs/testes/v0.1.1.md.
- Pendente: usuário abrir o executável 0.1.1 e conferir visualmente o menu Tarefas e seus submenus. Não avançar para os outros menus nem ativar comandos desabilitados sem avaliação/aprovação.
- A versão de desenvolvimento desta branch é 0.1.1 em Cargo.toml, Cargo.lock, título da janela, diálogos, Native Messaging e manifesto da extensão. A referência 0.1.0 no Git permanece como backup intocado.

### Continuação 0.1.1 — menu Arquivo

- A pedido do usuário, o menu Arquivo foi ajustado para conter exatamente quatro itens: Parar download (ID 102), Apagar (ID 104), Baixar agora (ID 101), Baixar novamente (ID 144).
- O menu é habilitado dinamicamente conforme a tarefa selecionada: parar apenas em execução; apagar quando há seleção; baixar agora em pausado/na fila/cancelado/erro; baixar novamente em HTTP/HTTPS concluído.
- Baixar novamente abre a janela de confirmação existente com URL original e caminho novo numerado (por exemplo, nome (2).ext), verificando destino final e arquivo parcial para não sobrescrever dados.
- Arquivos de código alterados nesta etapa: src/ui.rs e src/win32.rs. Motores de transferência e torrent não foram modificados.
- Build Release recompilada em target\release-v011\release\fluxodm.exe. cargo fmt/check, cargo check, cargo test e cargo build passaram; 96 testes aprovados e 2 testes Torrent ignorados por exigirem fixture externa.
- Pendente: usuário validar visualmente o menu Arquivo e testar Baixar novamente com um download HTTP concluído. Não avançar para o próximo menu sem aprovação.

### Continuação 0.1.1 — menu Downloads

- Menu Downloads montado com os itens das capturas: Pausar todos (170), Parar todos (171), Apagar todos os completos (105), Localizar (Ctrl+F, 172), Localizar próxima (F3, 173), Agendar (107), submenus Iniciar fila (Principal ID 1 / Sincronização ID 2) e Parar fila (IDs 1/2), Limitador de Velocidade (Ligado 180, Desligado 181, Configurações 182) e Opções (106).
- Pausar todos preserva tarefas e parciais; Parar todos cancela HTTP/HTTPS preservando parciais e pausa torrents sem removê-los. Apagar todos os completos reutiliza o fluxo existente de remoção de concluídos.
- Busca procura nome, URL e descrição; F3 percorre os resultados. Ctrl+F abre a janela de busca.
- Limitador global HTTP/HTTPS: valor em KiB/s (1–102400), compartilhado entre as transferências ativas; respeita limites individuais mais restritivos. É temporário por sessão; torrents/Magnets não são limitados por esse controle.
- Estado habilitado dos comandos globais acompanha a lista; Ligado/Desligado é marcado como opção de rádio.
- A janela de configuração do limitador e a busca foram incluídas no tema e no roteamento de diálogos.
- Build/testes após a implementação devem ser registrados abaixo. Validação visual manual do menu no desktop permanece pendente.

- Resultado final da etapa Downloads: `cargo fmt --check`, `cargo check --offline`, `cargo test --offline`, build Release e `git diff --check` passaram; 96 testes aprovados, 2 ignorados por fixtures Torrent externas, 0 falhas. Executável em `target/release-v011/release/fluxodm.exe`. Nenhum commit ou push realizado. Teste visual/funcional manual ainda precisa ser feito no computador do usuário.


### Ajuste visual adicional — menu Downloads
- O limitador inicia desligado (`speed_limiter_enabled = false`) e a opção **Desligado** é marcada explicitamente ao montar o submenu, além da atualização dinâmica do estado.
- Ajustada a margem esquerda dos itens de popup que abrem submenus (Iniciar fila, Parar fila e Limitador de Velocidade) para usar a mesma margem dos demais comandos. A barra principal mantém sua margem própria.
- Validação após o ajuste: `cargo fmt`, `cargo check --offline`, `cargo test --offline` (96 aprovados, 2 ignorados, 0 falhas), build Release e `git diff --check` concluídos. Executável atualizado em `target/release-v011/release/fluxodm.exe`.


### Indicador de seleção do limitador — 0.1.1
- O submenu do Limitador de Velocidade agora define explicitamente **Desligado** como opção de rádio selecionada na criação do menu.
- O desenho owner-draw renderiza um marcador circular (•) na coluna à esquerda do texto sempre que o item está marcado; a seleção é atualizada para **Ligado** ou **Desligado** conforme o comando escolhido.
- Testes: 96 aprovados, 2 ignorados (fixtures externas), 0 falhas; `cargo check --offline`, build Release, `cargo fmt --check` e `git diff --check` concluídos.
- Executável atualizado: `target/release-v011/release/fluxodm.exe`.


## 0.1.1 — menu Visualizar (refinamento funcional)

- A aba **Visualizar** passou a oferecer **Ocultar categorias**, que recolhe/expande o painel lateral e redimensiona a lista principal.
- **Organizar arquivos por...** possui seleção por bolinha e ordena a lista ativa por data de início (ordem de criação/ID), nome, tamanho, progresso, tempo restante, taxa de transferência, descrição, caminho e URL (referência/página principal). A ordenação é apenas visual e não altera a prioridade das filas nem os dados persistidos.
- **Barra de ferramentas** permite alternar entre botões grandes e pequenos. O estado escolhido vale para a sessão atual.
- **Habilitar suporte para o Modo Escuro** agora aparece com tique quando ativo e alterna o tema já existente; não interfere nos motores, conexões ou segurança do Windows. A preferência do tema continua usando a persistência existente.
- Foram deliberadamente adiados: personalização individual/reordenação de botões, ícone de bandeja (o aplicativo ainda não tem integração de tray completa), lista personalizada de URLs (não há regras/coleção de URLs no modelo atual), seletor de fontes e troca de idioma (a interface ainda não tem catálogo de tradução). Não foram incluídos itens cenográficos sem função.
- Nenhum motor HTTP/HTTPS, Torrent/Magnet, fila, scheduler ou integração do navegador foi alterado.
- Build: cargo fmt, cargo check --offline, cargo test --offline e cargo build --release --offline --target-dir target\release-v011 concluídos. Testes: 65 app + 27 transporte + 4 host aprovados (96), 2 fixtures Torrent ignoradas no teste padrão, 0 falhas. cargo fmt --check e git diff --check passaram.
- Executável: target\release-v011\release\fluxodm.exe. Validação visual manual dos novos submenus e do comportamento de ordenar/ocultar/redimensionar ainda depende da conferência do usuário.
- Nenhum commit, push ou Release GitHub foi realizado.


## Refinamento de 14/12/2026 — bandeja do sistema e ícone Concluídos

- O botão **Concluídos** passou a usar a forma de lixeira com marca de confirmação fornecida pelo usuário; a cor continua sendo aplicada pela paleta original do botão (rosa/lilás), sem alteração da cor.
- Em **Visualizar**, foi adicionado o submenu **Ícone do FluxoDM na Área de Notificação**, com as opções **Estilo 3D**, **Estilo clássico** e **Não mostrar**. A preferência de estilo é persistida em `tray-style-v1.dat` dentro da pasta de dados do FluxoDM.
- Foi adicionado **Iniciar automaticamente com o Windows**. Quando habilitado, grava uma entrada `FluxoDM` em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, sem exigir privilégios de administrador; a inicialização usa `--tray`.
- Com um estilo de bandeja ativo, fechar/minimizar a janela principal a oculta em vez de encerrar o processo. Clique no ícone abre a janela; clique direito mostra **Abrir FluxoDM** e **Sair**. A opção **Não mostrar** remove o ícone e mantém o fechamento convencional.
- Limitação pendente: o mecanismo de bandeja está compilado, mas os dois arquivos ICO finais derivados dos logotipos enviados ainda precisam ser incorporados como recursos distintos. Nesta compilação, o estilo 3D usa o ícone de aplicativo já existente e o estilo clássico usa o ícone genérico do Windows. Portanto, a seleção e a mecânica da bandeja não devem ser consideradas visualmente aprovadas ainda.
- Build `target\release-v012\release\fluxodm.exe`: `cargo check --offline`, `cargo test --offline` (65 app + 27 transporte + 4 host aprovados; 2 testes Torrent ignorados), `cargo build --release --offline`, `cargo fmt --check` e `git diff --check` aprovados. Dois avisos de código não utilizado permanecem.
- Não houve commit, push ou publicação de Release. A versão continua 0.1.1 em desenvolvimento.


## Ajuste visual de 15/12/2026 — ação de excluir concluídos

- Substituído o ícone defeituoso do botão da barra de ferramentas pelo desenho do arquivo SVG reenviado pelo usuário (lixeira com marca de confirmação), vetorizado para o renderizador nativo da barra.
- Mantida a paleta original do botão: rosa/lilás.
- Texto do botão alterado de `Concluídos` para `Excluir...`, seguindo o padrão do IDM.
- O comando mantém a função de excluir todos os downloads concluídos; no menu Downloads, a ação aparece como `Excluir todos os concluídos`.
- Arquivo de origem atualizado: `assets/toolbar/07-concluidos.svg`.
- Verificação: `cargo check --offline`, `cargo test --offline` (65 + 27 + 4 testes aprovados; 2 testes Torrent ignorados), `cargo build --release --offline --target-dir target/release-v012`, `cargo fmt --check` e `git diff --check` aprovados.
- Executável atualizado: `target/release-v012/release/fluxodm.exe`. Versão continua 0.1.1; nenhuma publicação no GitHub foi feita.


## Ajuste da bandeja — ícone clássico em 15/12/2026

- Corrigida a opção `Visualizar > Ícone do FluxoDM na Área de Notificação > Estilo clássico` para usar o arquivo de imagem clássico enviado pelo usuário, em vez do ícone genérico do Windows.
- A imagem foi convertida para ICO com transparência e variantes 32×32 e 16×16, adequadas à bandeja do Windows: `assets/fluxodm-classic.ico`.
- O recurso Win32 `ICON` de ID 2 foi adicionado no `build.rs`; o estilo 3D permanece associado ao recurso de ID 1, sem alteração.
- O estilo `Não mostrar`, a persistência da preferência e a opção de inicialização com Windows não foram alterados.
- Verificação: `cargo check --offline`; `cargo test --offline` (65 + 27 + 4 testes aprovados; 2 testes Torrent ignorados); `cargo build --release --offline --target-dir target/tray-icon-fix`; `cargo fmt --check`; `git diff --check` — todos aprovados.
- Executável de teste: `target/tray-icon-fix/release/fluxodm.exe`. Versão permanece 0.1.1. Nenhum push ou release foi publicado.


## Personalizar lista de URLs / colunas — 15/12/2026

- Adicionado ao menu `Visualizar` o item `Personalizar lista de URLs...`, comando 669, que abre uma janela `Colunas` inspirada no diálogo de referência do IDM.
- A janela oferece 12 colunas: Nome de arquivo, Fila, Tamanho, Progresso, Tempo restante, Taxa de transferência, Data da última tentativa, Descrição, Data de início, Caminho, Referência e Página da web principal.
- Permite marcar/desmarcar colunas, selecionar uma coluna, mover para cima/baixo, Mostrar, Ocultar, Restaurar e ajustar a largura (24–1200 px). Mantém pelo menos uma coluna visível.
- A ordem, visibilidade e largura são aplicadas à lista principal e salvas localmente em `columns-v1.dat`, dentro da pasta de persistência do FluxoDM. Cancelar ou fechar a janela descarta alterações não confirmadas.
- Padrão inicial inspirado nos prints: as oito primeiras colunas visíveis; Data de início, Caminho, Referência e Página da web principal ocultas.
- Limitação de dados: Data de início, Referência e Página da web principal já estão disponíveis como colunas configuráveis, mas ficam vazias enquanto o modelo e a integração do navegador não coletarem esses metadados. Não preencher com dados inferidos ou incorretos.
- Verificação: `cargo check --offline`; `cargo test --offline` (65 + 27 + 4 aprovados; 2 testes Torrent ignorados); `cargo build --release --offline --target-dir target/columns-customization`; `cargo fmt --check`; `git diff --check` — aprovados.
- Executável compilado: `target/columns-customization/release/fluxodm.exe`. Versão continua 0.1.1; não houve commit, push ou release.


## Identidade da janela, remoção da barra inferior e acesso ao GitHub — 15/12/2026

- Título da janela principal atualizado para `Flux Download Manager v0.1.1`.
- Removido o rótulo/barra de status inferior que exibia texto técnico; a lista principal agora ocupa a área vertical liberada, sem a faixa inferior cinza.
- Adicionado botão `GitHub` ao final da barra de ferramentas, com ícone vetorial Octocat desenhado no mesmo sistema de ícones da interface. O botão abre o repositório configurado no Git: `https://github.com/AndreLLuz/FluxDM` (no momento privado; visitantes sem permissão podem não conseguir visualizar até a publicação).
- O novo botão acompanha a configuração de botões grandes/pequenos e usa a abertura padrão do navegador via ShellExecuteW. Se a abertura falhar, mostra aviso.
- Compilação e validação: `cargo check --offline`, `cargo test --offline` (65 + 27 + 4 aprovados; 2 testes Torrent ignorados), `cargo build --release --offline --target-dir target/branding-github`, `cargo fmt --check` e `git diff --check` — aprovados.
- Executável: `target/branding-github/release/fluxodm.exe`. Versão mantida em 0.1.1; sem commit, push ou publicação.


## Fonte personalizável, indicador do Modo Escuro e ícone GitHub — 15/12/2026

- O botão GitHub agora usa o desenho do SVG enviado pelo usuário (marca circular GitHub com o recorte interno do Octocat), convertido em contorno vetorial para a renderização nativa da barra de ferramentas. O SVG de referência foi incluído em `assets/toolbar/13-github.svg`.
- No menu Visualizar, o estado de `Habilitar suporte para o Modo Escuro` agora é marcado por ✓ somente quando o tema escuro está ativo; no tema claro, o indicador é removido. Corrigido o uso de `CheckMenuItem` para endereçar o comando pelo ID, em vez de posição.
- Adicionado submenu `Fonte` com `Escolher fonte...` e `Redefinir para fonte padrão`.
- `Escolher fonte...` abre o diálogo nativo de fontes do Windows (família, estilo, tamanho, efeitos e prévia), permitindo selecionar a tipografia. A escolha é aplicada às janelas e controles do FluxoDM.
- Preferências de fonte persistem separadamente em `font-v1.dat`, com validação e SHA-256; arquivo inválido é preservado e o aplicativo usa a fonte padrão.
- Fonte padrão: Segoe UI, 10 pt, regular. Faixa de seleção: 6 a 32 pt.
- Validação: `cargo check --offline`, `cargo test --offline` (67 testes da aplicação + 27 do fetch + 4 do host aprovados; 2 testes Torrent ignorados), `cargo build --release --offline --target-dir target/font-menu-github`, `cargo fmt --check` e `git diff --check` — aprovados.
- Executável: `target/font-menu-github/release/fluxodm.exe`. Versão mantida em 0.1.1; sem commit, push ou publicação.

## Continuação 15/12/2026 — idioma English (0.1.1)

- Branch local: work/ui-refinement-0.1.1. Repositório remoto origin aponta para https://github.com/AndreLLuz/FluxDM.git. A branch main/baseline 0.1.0 permanece separada.
- O usuário pediu que, se a implementação e os testes fossem concluídos com sucesso, o trabalho fosse enviado ao Git. Não foi feito push nesta etapa porque a tradução integral ainda tem pendências em diálogos secundários; não criar Release pública.
- Arquivo novo src/ui_i18n.rs: catálogo de 39 idiomas conforme referência do IDM. Apenas English (índice 0) e Português(Brasil) (índice 30) estão habilitados; os outros itens permanecem visíveis, porém desativados.
- Corrigido o erro de índice: a rotina de tradução agora reconhece English no índice 0. A seleção salva a preferência e recria os menus imediatamente.
- English já cobre menus principais e submenus, barra de ferramentas, categorias, cabeçalhos das colunas, status da lista e valores padrão Main/Synchronization/Unknown/Current session/Demonstration.
- Teste visual feito na janela real: comando English mudou a interface imediatamente; depois de encerrar e abrir novamente, o FluxoDM iniciou em inglês, confirmando persistência. A captura de validação está em target/language-en-v011-final/screen-startup2.png.
- Pendência obrigatória antes de chamar a tradução integral de concluída: localizar e traduzir os textos dos diálogos secundários (Adicionar/confirmar download, progresso/conclusão, Opções, Agendar/filas, Torrent/Magnet, mensagens de erro e janelas auxiliares), e validar cada um em English. Não habilitar outros idiomas até revisão completa de cada catálogo.
- Validação executada: cargo fmt --check, cargo check --locked --offline, cargo test --locked --offline: 69 testes do app + 27 fetch + 4 host aprovados; 2 testes Torrent ignorados no fluxo padrão por dependerem da fixture. Build Release: target/language-en-v011-final/release/fluxodm.exe. Dois avisos dead_code preexistentes em engine.rs e transport_segmented.rs.
- Próximo passo: concluir a internacionalização dos diálogos secundários, acrescentar testes de catálogo para as novas chaves, validar a troca e a persistência novamente, atualizar README/CHANGELOG/HANDOFF e então realizar o push da branch de trabalho após a validação final solicitada pelo usuário.

## Backup GitHub concluído — 15/12/2026

- O usuário autorizou o envio do estado 0.1.1 após os testes. A branch work/ui-refinement-0.1.1 foi enviada para origin no repositório privado AndreLLuz/FluxDM.
- Commit publicado na branch de trabalho: be8dc47 — Refina interface 0.1.1 e corrige idioma English.
- A branch main permanece sem alterações e continua apontando para o baseline 0.1.0. Não foi criado GitHub Release.
- O push automático também enviou um tag local antigo v1.0.0. Esse tag foi removido do remoto e da cópia local logo em seguida, para não apresentar a etapa experimental como versão 1.0.0. Os tags v0.0.3 e v0.1.0 continuam no remoto.
- O estado remoto é um backup de desenvolvimento, não uma versão pronta para distribuição. A tradução de diálogos secundários ainda precisa ser concluída antes de considerar o idioma English integralmente pronto.

## Retomada após Work — 15/12/2026 — Etapa 05 (localização)

- A conversa compartilhada em chatgpt.com/share não apresentou seu conteúdo na leitura automática, mas o estado efetivo do código foi recuperado nesta pasta autorizada. O Work já havia criado `locales/*.json` (39 arquivos), mudado grande parte da UI para `ui_text/ui_format`, preparado testes e `scripts/check-locales.cjs`, e habilitado o seletor 0..38. **O Work parou em um estado incompleto:** os catálogos árabe, tcheco, espanhol, estoniano, farsi e finlandês tinham chaves ausentes; 24 idiomas tinham o texto inglês copiado e ainda não traduzido. O teste `ui::localization_tests::all_embedded_catalogs_are_complete_and_preserve_parameters` falhava por faltar 82 chaves árabes.
- Esta retomada criou `scripts/fill-missing-locales.cjs` e completou os catálogos de forma segura, usando **fallback inglês explícito** somente para entradas ausentes ou inválidas, preservando traduções existentes. São agora 39 arquivos com **403 chaves cada**, compatíveis em parâmetros e atalhos. Isso torna a aplicação consistente mas **não significa tradução completa**.
- Revisados 73 textos adicionais de espanhol (incluindo strings de filas, Torrent, dicas e mensagens), corrigido rótulo espanhol `downloads` e corrigido botão alemão `add` para `Hinzufügen`. As traduções são rascunhos e ainda exigem revisão linguística. `scripts/complete-spanish-v011.cjs` registra essa correção.
- Removido um `rebuild_list()` duplicado na troca de idioma. Executados `cargo fmt`, `node scripts/check-locales.cjs`, `cargo test --locked --offline -- --test-threads=1` e `cargo build --release --locked --offline --target-dir target/i18n-work-v011` com sucesso antes da pequena correção de alemão. É necessário recompilar para incluir essa última correção.
- `scripts/smoke-i18n-v011.ps1` testa a troca real via Win32 em **perfil isolado sob `target/i18n-work-v011/smoke-profile`**, sem mudar as preferências habituais: seleciona English, Español, Deutsch, 中文, العربية e Português Brasil e confirma o botão principal. Passou, mas o texto em console PowerShell pode apresentar pontos de interrogação para Unicode, não necessariamente um defeito da UI.
- `scripts/locale-coverage.cjs` gera `docs/i18n-v011-status.md` com cobertura por idioma. **Ainda pendente:** tradução efetiva das línguas com fallback inglês, revisão de todas as 39 localizações, testes de UI/RTL, tradução da Ajuda (continua PT-BR/EN), conferência de mensagens e campos dinâmicos. **Não declarar Etapa 05 concluída.**
- GitHub `main`, tag/release e branch remoto permanecem intocados; não houve commit, push, merge nem publicação. As alterações estão somente no diretório autorizado `C:\Users\AndreLL\Documents\FluxoDM-Chat`.

### Progresso adicional da localização — 15/12/2026

- Espanhol `locales/es.json`: 397/403 valores diferem do inglês, com 6 coincidências técnicas/nomes; rascunho da interface de 403 chaves.
- Português de Portugal `locales/pt.json`: baseado no catálogo PT-BR integral, com adaptações a ficheiro, descarregar, guardar, definições etc.; 403 chaves (rascunho). Script `scripts/complete-portuguese-pt-v011.cjs`.
- Francês `locales/fr.json`: tradução inicial ampliada para 403 chaves; 394 valores diferem do inglês, 9 são termos/nomes coincidentes como GitHub, options, description. Scripts `scripts/complete-french-{core,progress,dialogs,final}-v011.cjs`; terminologia ainda requer revisão humana.
- Alemão: `add` corrigido de `Hinzugefügt` para `Hinzufügen`.
- `scripts/smoke-i18n-v011.ps1` agora testa English, Español, Français, Deutsch, 中文, العربية, Português europeu e brasileiro em perfil isolado. Executa somente quando não existe instância da build de teste, para não interromper tarefas.
- Scripts `scripts/check-locales.cjs`, `scripts/locale-coverage.cjs` e documentação `docs/i18n-v011-status.md` monitoram validação e cobertura. Os demais idiomas continuam parciais ou totalmente em inglês. **Não publicar nem indicar que os 39 foram traduzidos.**

### Validação final deste ciclo de retomada — 15/12/2026

- Adicionadas traduções preliminares de 23 conceitos centrais (Tarefas, Arquivo, Downloads, Visualizar, Ajuda, botões, fila, progresso etc.) em 22 catálogos anteriormente inteiramente ingleses: `scripts/seed-untranslated-ui-v011.cjs`. Complementados os rótulos de novo download e Apoie em cada um. Rascunhos precisam de revisão; demais textos permanecem em inglês como fallback.
- Corrigido botão Adicionar em `bs` (Dodaj) e `fa` (افزودن) após teste real ter detectado botão ainda em inglês.
- Após as correções: `cargo fmt --check`, `node scripts/check-locales.cjs`, `cargo test --locked --offline -- --test-threads=1` e `cargo build --release --locked --offline --target-dir target/i18n-work-v011` passaram. Suite Rust: 74 testes app aprovados, 2 ignorados, mais 27+4 aprovados nos outros alvos; 2 warnings dead_code anteriores.
- Teste de GUI Win32 de troca sequencial **0..38 (todos os 39 idiomas)** passou, confirmando botão principal atualizado e não vazio para cada idioma em perfil isolado `target/i18n-work-v011/smoke-profile`. `target/i18n-smoke-all39b.log` contém registros. Não é teste visual de layout/RTL, e PowerShell pode substituir glifos Unicode por `?` no console.
- Artefato local `target/i18n-work-v011/release/fluxodm.exe`, ajuda HTML offline com 19 capítulos PT-BR/EN copiada para `target/i18n-work-v011/release/help`. **Ainda não divulgar como tradução integral dos 39 idiomas**. Não publicar no GitHub sem autorização.

## Fechamento 0.1.1 — distribuição para testes (15/12/2026)

- Build Windows x64 completo com instalador Inno Setup (PT-BR/EN) e ZIP portátil; ambos incluem ajuda, extensão, host e scripts opt-in. O portátil usa o perfil Windows; nenhum registro de navegador é alterado automaticamente.
- Regenerar: cargo fmt --check; node scripts/check-locales.cjs; cargo test --locked --offline --target-dir target/i18n-work-v011; cargo build --release --locked --offline --target-dir target/i18n-unmirrored-v011; node scripts/build-help-v011.cjs --release-dir target/i18n-unmirrored-v011/release; powershell -NoProfile -File scripts/package-v011.ps1. Pacotes e SHA256SUMS em dist/.
- Testes finais: 107 aprovados, 2 ignorados, 0 falhas; 39 catálogos e 546 rótulos reais; geometria, menus, sem espelhamento. Instalação/desinstalação isolada: 22 arquivos idênticos ao ZIP; desinstalação limpa. Instalação silenciosa testada, assistente interativo não percorrido nesta rodada.
- Limitações: versão experimental, sem assinatura digital, loja de extensões ainda pendente, ajuda PT-BR/EN; revisão linguística por falantes nativos e teste em Windows 10 ainda pendentes. Branch de trabalho e tag 0.1.1, mantendo tag 0.1.0 e código main. Publicação autorizada pelo usuário.

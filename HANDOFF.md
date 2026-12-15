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

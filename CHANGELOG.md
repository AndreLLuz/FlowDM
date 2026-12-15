# Histórico

## 0.0.1 — 13/12/2026 — protótipo visual experimental

- Interface independente Rust/Win32, temas claro e escuro e ferramentas com ícones próprios.
- Categorias, tabela, menu contextual e redimensionamento do painel lateral.
- Confirmação, progresso em três abas e conclusão demonstrativa.
- Simulação segmentada com pausa, retomada, limitação de velocidade e animações vinculadas aos contadores simulados.
- Detalhes expansíveis e tabela das oito conexões.
- Prévias limitadas de opções e agendador.
- Quatro testes do modelo e documentação das diferenças visuais e limitações.

Não constitui versão funcional de gerenciador de downloads. A avaliação visual permanece pendente. Sem instalação, associação de protocolos ou alterações de segurança do Windows.

## Revisão após avaliação — 13/12/2026

- Mão de Parar tudo redesenhada; janelas secundárias 15% menores.
- Conexões numeradas de 1 a 20, com campos vazios nas inativas.
- Transporte experimental HTTP/HTTPS WinHTTP em utilitário separado; interface ainda simulada.
- Cinco testes novos de transporte e teste HTTPS real aprovado.

## 0.0.2 — 14/12/2026 — HTTP/HTTPS na interface
- Interface ligada a worker real; progresso, bytes e taxa derivados da transferência.
- Pausa, cancelamento, retomada validada com ETag/Range e limitador conectado ao transporte.
- Proteção contra sobrescrita; preservação de .part e encerramento coordenado dos workers.
- Tamanho desconhecido tratado sem porcentagens fictícias.
- Corrigida publicação após pausa no último byte.
- 18 testes distintos aprovados e teste visual de pausa/retomada/conclusão com SHA256 idêntico.
- Mantidas as janelas reduzidas, mão de Parar tudo própria e linhas 1–20.
- Torrent/magnet continua pendente; não houve associação de protocolos nem alteração do Windows.

## 0.0.3 - 14/12/2026 - Torrent/Magnet e acabamento visual

- Botão Magnet ao lado de Adicionar; janela experimental de BitTorrent com leitura de metadados, seleção de arquivos, limites e pausa/retomada.
- Recebimento por .torrent local ou link magnet; destino novo sem sobrescrever arquivos existentes; teste de transferência local com fixture isolada.
- Sugestão de nome de download HTTP/HTTPS a partir da URL, preservando nomes escolhidos manualmente.
- Ícones próprios aprovados na barra de ferramentas e nas categorias do painel esquerdo.
- Corrigida a utilização das cores do tema escuro para a lista de arquivos dos torrents.
- Mensagem Sobre e identificador do transporte atualizados para a versão 0.0.3.
- Limitações e avisos de dependências de terceiros documentados; não há suporte a múltiplos torrents nem extensão de navegador nesta versão.

## 0.0.4 — 14/12/2026 — HTTP/HTTPS segmentado real

- Novo motor de download com até oito conexões HTTP/HTTPS simultâneas para o mesmo arquivo, com faixas `Range` independentes.
- Teste inicial `Range: bytes=0-0` sem gravar bytes; só segmenta com `206`, `Content-Range` coerente, tamanho conhecido, ETag forte e codificação identidade.
- Servidores que ignoram Range e respondem `200` utilizam a própria resposta inicial em uma única conexão, sem baixar o arquivo duas vezes.
- Escrita concorrente em offsets explícitos (`seek_write`) do `.part` reservado, sem mistura de blocos; publicação por link exclusivo sem sobrescrever destino existente.
- Pausa, retomada e cancelamento individual com contadores independentes para cada faixa; retomada segura dentro da sessão atual.
- Limitador compartilhado por todas as faixas do mesmo arquivo; atualização das oito primeiras linhas de conexões e do mapa visual com progresso verdadeiro.
- Novos testes com servidor local: montagem exata de oito intervalos, pausa/retomada, rejeição de ETag divergente e proteção contra sobrescrita durante a publicação.
- Torrent/Magnet permanece experimental e isolado, sem mudanças funcionais; extensão de navegador e persistência ficam para versões seguintes.

Limitações conhecidas: o número de conexões ainda não é configurável pela interface, o estado não sobrevive ao encerramento do aplicativo, não há download via redirecionamentos ou `Content-Disposition` e permanece necessária uma auditoria de dependências para distribuição geral.

## 0.0.5 — 14/12/2026 — Persistência e recuperação local

- Histórico HTTP/HTTPS persistido por usuário em `%LOCALAPPDATA%\FluxoDM-Chat\downloads-v1.dat` com verificação SHA-256 e substituição atômica do arquivo.
- Downloads em andamento são pausados antes do encerramento normal; após reiniciar, tarefas recuperáveis aparecem na lista, aguardando o comando **Continuar**, sem acesso à rede automático.
- Metadados de retomada guardados em `.fluxresume` junto ao arquivo `.part`; a retomada valida tamanho, data de modificação, SHA-256 de **todos** os bytes recebidos e offsets individuais dos segmentos.
- Restauração do estado de faixas HTTP e retomada por `Range`/ETag forte, sem repetir os trechos já recebidos e validados.
- Tarefas novas na fila e transferências concluídas permanecem visíveis entre execuções.
- Arquivo parcial incompleto, ausente, modificado ou sem metadados seguros não é adivinhado nem sobrescrito; o motivo é mostrado na lista.
- Histórico inválido é preservado e bloqueia gravações posteriores; segunda instância da mesma cópia não pode modificar a mesma base de dados.
- Testes adicionais para round-trip do histórico, reabertura do estado HTTP de uma e oito conexões, corrupção de dados/metadados e interface Win32: tarefa criada na fila, aplicativo fechado/reaberto e linha restaurada.
- Mantidos o motor torrent experimental, os ícones aprovados e a política de não acessar o GitHub durante o desenvolvimento.

Limitação importante: encerramento forçado, queda de energia ou falha antes de salvar um checkpoint podem deixar o `.part` sem estado recuperável; recuperação persistente só é garantida após pausa/fechamento normal concluído. Ainda não há extensão do Brave nem filas/agendador funcionais.
## 0.0.6 — 14/12/2026 — Filas, categorias e agendamento (cópia para testes)

- Adicionadas filas HTTP/HTTPS reais com limites simultâneos por fila e global, prioridade por download e gerenciamento por interface.
- Adicionados horários locais de início/parada, seleção dos dias da semana, início automático opcional e tratamento de agendamentos que atravessam a meia-noite.
- Salvas filas, prioridades, pastas, agendas e limites em arquivo local versionado com checksum SHA-256 e substituição atômica; histórico de downloads da 0.0.5 é preservado.
- Criadas no primeiro uso as subpastas Compactados, Documentos, Música, Programas, Vídeos e Torrents dentro de Downloads, sem mover arquivos já existentes; novas tarefas são sugeridas por extensão.
- Preservadas configurações de pastas personalizadas; as antigas configurações padrão apontando somente para Downloads são migradas para as subpastas.
- Primeiro Excluir passa a perguntar Sim/Não com Não como padrão; a exclusão retira o registro da lista sem apagar arquivos. Concluídos remove todos os registros concluídos.
- Validação: cargo check/fmt/test (75 testes aprovados, um ignorado), build release e testes Win32 isolados de criação de pastas e confirmação de exclusão.
- Ícone original enviado pelo usuário convertido e incorporado ao recurso de aplicativo Windows (16–256 px); usuário conferiu sua presença na barra de título e na barra de tarefas.
- Testes integrados aprovados com três arquivos HTTP reais em loopback, fila reordenada colocando o terceiro como primeiro, limite de um download simultâneo, parar/iniciar fila, SHA-256 idêntico nos três arquivos e restauração do catálogo e limites após reinicialização.
- Agendamento testado em tempo real com arquivo PDF detectado e pasta Documentos sugerida: fila iniciada às 19:34:01 e parada às 19:35:01 (14/12/2026), sem intervenção manual.
- A limitação de nomes de arquivo por URLs opacas, de parcial sem checkpoint validado e do Torrent separado permanece documentada; não se declara o programa estável para distribuição em massa.
- Nenhum Release público criado; distribuição das versões de teste ficará para 1.0.0, conforme orientação do usuário.

## 0.0.7 — 14/12/2026 — Extensão MV3 e Native Messaging (prévia experimental local)

- Extensão original Chromium em `browser-extension/`, com menu de contexto **Baixar com FluxoDM**, popup de teste de conexão, envio manual de URL, chave para ativar/desativar e bloqueio de domínios individuais e padrões `*.dominio`.
- Ícones PNG 16/32/48/128 extraídos diretamente do `assets/fluxodm.ico` original aprovado, preservando identidade visual.
- Novo binário Rust `fluxodm-native-host.exe` para protocolo Native Messaging JSON length-prefixed, até 64 KiB por mensagem, rejeição de origem desconhecida, campos extras, URLs não HTTP/HTTPS, credenciais, controles e URLs acima de 8 KiB.
- Integração com a janela Win32 existente por WM_COPYDATA quando o FluxoDM já está aberto; se estiver fechado, abre o aplicativo com a URL informada; se o diálogo estiver ocupado, retorna erro sem alterar a escolha atual.
- Nenhum download é iniciado automaticamente pela extensão. Categoria, destino e fila seguem a janela existente, respeitando as proteções das versões 0.0.4–0.0.6. URL CLI inicial é consumida apenas uma vez, sem reaparecer em futuros downloads manuais.
- Scripts opcionais para preparar manifesto com IDs exatos, visualizar/registrar/desregistrar chaves próprias HKCU **somente por ação explícita do usuário**. Na validação final autorizada, o host foi registrado em HKCU para os três navegadores, sem alteração permanente de política PowerShell.
- Testes Rust, Node (MV3) e Win32 isolados, incluindo comunicação binária real, app aberto/fechado, recusa de diálogo ocupado; testes de regressão 0.0.6 preservados e adaptados para 0.0.7.
- Brave, Chrome (instalado pelo usuário) e Edge detectados. Extensão carregada nos três navegadores **em perfis isolados de teste**, usando mesmo ID. Handshake real, URL inválida, integração desativada, exceções, recusa de diálogo ocupado e confirmação de download foram testados; arquivos HTTP de 1024 bytes baixados e conferidos byte a byte nos três navegadores. O host foi registrado com autorização em HKCU; os perfis de uso cotidiano não tiveram extensões instaladas.
- **Sem push ou Release público**. Código 0.0.7 mantido somente no repositório local e considerado prévia experimental para continuidade, não pronto para distribuição geral. Teste E2E reproduzível em `docs/testes/check-browser-integration-v007.cjs` e relatório em `docs/testes/v0.0.7.md`.

## 0.0.8 — 14/12/2026 — Observação opt-in de downloads e mídia direta (prévia experimental local)

- Atualizado o Manifest V3 com permissões `downloads` e `scripting` (mantendo `activeTab`), sem acesso permanente a sites, cookies, `webRequest` ou interceptação de requisições. Opções de observação de downloads comuns e mídia diretas desativadas por padrão.
- A extensão observa `chrome.downloads.onCreated` sem pausar/cancelar o download original, classifica por extensão/MIME, aplica os filtros de host e preserva histórico local de até 35 links únicos com controle de limpeza.
- O popup inclui lista e botão individual **Enviar ao FluxoDM**, que utiliza o fluxo de confirmação já existente. O navegador continua baixando normalmente e não existe transferência automática silenciosa.
- Adicionada busca manual na aba ativa após clique do usuário, usando `chrome.scripting.executeScript` e `activeTab`. Detecta fontes diretas HTML5 de `video`, `audio`, `source` e links `a[href]` com extensões de mídia; até 40 URLs por consulta. Ignora fontes com EME ativo, esquemas `blob:`/`data:`, manifestos HLS/DASH e links com query/fragmento na coleta automática.
- Aplicação Win32, host Native Messaging e versão Rust atualizados para 0.0.8; protocolo Native Messaging versão 1 mantido compatível com o host 0.0.7. Criados scripts 0.0.8 de preparação/registro opt-in, sem sobrescrever as chaves HKCU existentes apontadas à 0.0.7.
- Testes Node de regras, privacidade e opt-in **PASS**. Testes em navegadores reais isolados Brave/Chrome/Edge **PASS**: observação de um download PDF real de 1024 bytes sem interrompê-lo; testes reais de execução do scanner DOM e exclusão de fontes blob/HLS em cópia local de teste com permissão restrita a 127.0.0.1; retrocompatibilidade de envio manual usando host/GUI registrados da 0.0.7.
- Build Rust 0.0.8 e testes de Native Messaging/GUI 0.0.8, pastas, exclusão e três downloads em fila com SHA-256 idêntico **PASS**. Teste do agendador em relógio real descrito em `docs/testes/v0.0.8.md`.
- Sem instalação nos perfis pessoais, sem alteração do Registro HKCU na migração, sem modificação da política de segurança permanente, sem push nem GitHub Release público. Motor HTTP sem redirects 3xx, cookies/autenticação ou Content-Disposition e streaming HLS/DASH/DRM fora do escopo.

## 0.0.9 — 14/12/2026 — Múltiplos Torrent/Magnet integrados à lista principal (prévia experimental local)

- Substituído o único painel Torrent por **múltiplas tarefas BitTorrent independentes**, cada uma com sessão `librqbit`, origem, destino, seleção de arquivos, progresso, velocidade, limites de download/upload e controles individuais.
- Tarefas .torrent e magnet passam a aparecer na **lista principal** ao ler metadados, com status e progresso reais. O botão **Nova tarefa** permite outras origens em paralelo, sem parar as sessões anteriores; a janela detalhada preserva seleções e campos editáveis entre atualizações.
- Botões iniciar, pausar, continuar, excluir e limpar concluídos operam sobre torrents na lista (sem apagar arquivos físicos). As filas HTTP, prioridades e agendador continuam dedicados a HTTP/HTTPS e não são contaminados por tarefas BitTorrent.
- Novo `src/torrent_registry.rs`, com catálogo separado `torrents-v1.dat` por usuário, verificação SHA-256, esquema estrito, limites de tamanho e contagem, gravação atômica, proteção contra corrupção e restauração após reiniciar **sem rede automática**.
- Retomada sob solicitação do usuário com marcador `.fluxodm-torrent-v009` associado à origem e aos bytes do arquivo `.torrent`; bloqueia marcadores ausentes ou alterados, symlinks/junctions/reparse points e pastas desconhecidas. O motor `librqbit` verifica peças ao reabrir os dados.
- Incrementadas versões Rust, GUI e extensão Chromium Manifest V3 para 0.0.9; protocolo Native Messaging versão 1 mantido; manifesto novo preparado em `target/release-v009/release/native-host.json`, **sem mudar o registro HKCU** dos navegadores apontado à 0.0.7.
- Testes Rust e fixture loopback: **PASS**, incluindo dois torrents simultâneos, pausa/retomada, verificação de arquivos exatos, rejeição de marcador alterado/catálogo inválido. GUI Win32 end-to-end: **PASS**, com dois downloads na lista, pausa, fechamento, reinício, restauração, conclusão e SHA-256 de quatro arquivos; exclusão confirmada de torrent remove apenas o registro e persiste após reiniciar, sem apagar arquivos.
- Regressões HTTP/HTTPS, pastas, exclusão e filas **PASS** (3 downloads reais com SHA-256/persistência), Native Messaging 0.0.9 **PASS**, extensões MV3 em Brave/Chrome/Edge reais com perfis isolados **PASS**. Agendador semanal verificado em relógio real no relatório `docs/testes/v0.0.9.md`.
- **Sem GitHub push, Release público, registro de novo host, instalação de extensão em perfil pessoal ou alteração de segurança/associação no Windows.** Próxima etapa planejada `0.1.0` somente mediante aprovação explícita.

## 0.1.0 — 14/12/2026 — Opções avançadas e janela de conclusão (prévia experimental local)

- **Correção solicitada do print do IDM:** a janela **Download completo** habilita **Abrir**, **Abrir com...** e **Abrir pasta** quando o arquivo HTTP/HTTPS final realmente existe e foi concluído; antes todos apareciam cinza. As ações usam `ShellExecuteW("open")`, `ShellExecuteW("openas")` e `SHOpenFolderAndSelectItems` para abrir com o programa padrão, o seletor de aplicativos do Windows ou o Explorador com o arquivo selecionado. Não são executadas por scripts; somente a pedido do usuário.
- As ações guardam o ID do download correspondente à janela, impedindo operar inadvertidamente no arquivo de outra linha após mudar a seleção. Ficam desabilitadas em demonstrações e não operam arquivos parciais ou ausentes. Se um arquivo concluído for removido e o programa reiniciado, o histórico o reclassifica como erro, sem exibir confirmação falsa.
- Adicionado **1/2/4/8 conexões HTTP reais** na janela de confirmação do novo download e como configuração padrão em **Opções avançadas**. A escolha é transmitida ao motor/worker e limita o número máximo de segmentos `Range` por arquivo elegível; seleção 1 usa um fluxo sem probe. Retomadas mantêm o layout de fragmentos previamente verificado.
- O diálogo de Opções foi reconstruído com escolhas implementadas (conexões, exibir janela de conclusão, tema escuro, lembrar pasta por categoria), **Salvar**/**Cancelar** reais. Removidos controles falsamente aparentando funcionalidade de inicialização automática/captura da área de transferência.
- Novo `src/ui_settings.rs`: configurações locais em `%LOCALAPPDATA%\FluxoDM-Chat\options-v1.dat` com validação rígida, SHA-256 e escrita atômica; arquivo corrompido preservado com bloqueio de gravação. `src/ui_file_actions.rs`: operações Shell seguras para arquivos realmente concluídos.
- Histórico HTTP `downloads-v1.dat` atualizado de formato v1 para **v2** com opção de conexões por download; compatível com leitura e migração de registros da v1 (8 conexões por padrão); sem sobrescrever arquivos parciais.
- Rust 0.1.0 e extensão MV3 v0.1.0. Manifesto Native Messaging opt-in preparado no build v010, sem escrita HKCU; o registro dos browsers continua apontando para o 0.0.7 previamente autorizado.
- **Testes:** Rust 96 execuções aprovadas (65 aplicativo, 27 HTTP, 4 host; 2 testes de fixture Torrent ignorados por padrão e executados explicitamente à parte), opções 1/2/4/8 com HTTP real e conteúdo idêntico, GUI Opções persistente e Cancelar, download PDF de 8 MiB em 4 segmentos com SHA-256 real, três botões da conclusão habilitados, após reiniciar e arquivo ausente, Native Messaging, 3 downloads HTTP em fila, agendador início/parada real, 2 Torrent/Magnet em paralelo, histórico/retomada e hashes de 4 arquivos, extensão MV3 no Brave/Chrome/Edge isolados: **PASS**. Scripts e detalhes em `docs/testes/v0.1.0.md`.
- **Não executado:** clique de abertura de programas externos pelo Windows durante teste automatizado; os comandos `open` e `openas` demandam teste visual voluntário do usuário. Nenhuma alteração de Defender/firewall/associação de arquivos, nenhum GitHub push ou Release público.

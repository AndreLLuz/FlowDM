## 0.2.3 - prévia experimental em preparação

- Organização interna do código em 14 itens de refatoração, com comportamento do programa preservado.
- Corrigida a duplicação dos botões “Ocultar aba” na janela de progresso.
- Corrigido o empacotamento da integração Firefox, cuja pasta de extensão faltava no instalador da 0.2.2 pública.
- FlowDM permanece gratuito, de código aberto sob licença MIT, para Windows 10 e 11 (x64), em caráter experimental e ainda sem assinatura digital.
- Integração com Brave, Chrome, Edge, Firefox e Opera. Chrome 0.2.2 publicada e aprovada; Edge 0.1.9 publicada e 0.2.0 em análise; Firefox e Opera 0.2.2 aguardando análise. A 0.2.3 das extensões será enviada conforme a situação de cada loja.
- Notas completas: [docs/release-v0.2.3.md](docs/release-v0.2.3.md).

## 0.2.2 - histórico de prévia experimental

- Firefox: captura antecipada de downloads, inclusive `.7z`. Magnet “Ler e iniciar” consulta os metadados e permite selecionar arquivos antes de iniciar.
- Retomada HTTP: captura de endereço renovado e validação da identidade e dos intervalos do recurso antes de continuar; o parcial é preservado quando a validação falha. Corrigido o flash de 99,99% ao excluir um torrent.
- Validação: 512 testes Cargo, verificações da extensão e do helper/instalador, e 39 catálogos com 677 chaves cada. A atualização de 0.2.1 para 0.2.2 foi aprovada na VM, preservando histórico e downloads pausados.
- Pacotes publicados: instalador x64, ZIP portátil e `SHA256SUMS.txt`. Estado registrado na época: as extensões Chrome, Edge, Firefox e Opera estavam em análise nas lojas, sem aprovação ou publicação confirmada.
- Notas completas: [docs/release-v0.2.2.md](docs/release-v0.2.2.md).

## 0.2.1 - prévia experimental

- Downloads do Google Drive com tratamento seguro de redirecionamentos; segmentação e retomada sob validadores compatíveis. Se a resposta a `If-Range` for HTTP 200, o download reinicia do byte zero.
- Uma segunda instância traz a janela existente para frente. A janela de atualização mostra progresso e estado pronto para reiniciar.
- Teclas especiais para impedir a captura configuráveis; a captura forçada não foi confirmada no Chrome e no Edge. Preferências das abas Salvar, Downloads, Conexão e Sons conferidas; controles sem integração em Proxy/Socks, Sites e Usuários e Dial Up/VPN ficam desativados com aviso.
- Validação: 465 testes Cargo, sem falhas ou ignorados; extensão, helper/instalador e catálogos passaram.
- Estado das extensões na época: Chrome/Brave 0.2.0 publicada; Edge 0.1.9 publicada e 0.2.0 em análise. O pacote 0.2.1 estava preparado, mas ainda não submetido. Firefox e Opera não eram suportados.
- Notas completas: [docs/release-v0.2.1.md](docs/release-v0.2.1.md).

## 0.2.0 - prévia experimental

- Instalador e desinstalador fecham o FlowDM na bandeja antes de alterar ou remover arquivos. A janela de atualização mostra o progresso do download do instalador e permite tentar novamente.
- A preparação da integração oferece os navegadores selecionados e abre a loja correspondente quando a extensão está ausente.
- Validação: 442 testes Cargo, sem falhas ou ignorados; extensão, helper/instalador e catálogos passaram. Foram disponibilizados instalador e ZIP portátil.
- Estado das extensões na época: Chrome/Brave 0.1.7 e Edge 0.1.8 publicadas. Os pacotes 0.2.0 estavam preparados para envio; Firefox e Opera não eram suportados.
- Notas completas: [docs/release-v0.2.0.md](docs/release-v0.2.0.md).

## 0.1.9 - prévia experimental

- Opção para iniciar com o Windows na bandeja; árvore de arquivos de torrents, seleção parcial e progresso por arquivo. Prioridade individual por arquivo não disponível na API pública do librqbit 9.1.0.
- Captura opcional de links da área de transferência com confirmação; atualização do registro da integração com navegadores ao iniciar; ajustes na janela de colunas e na janela de progresso; correções de estabilidade e de pastas de torrents.
- Validação: 441 testes Cargo em duas execuções; extensão, helper/instalador e 39 catálogos passaram. A atualização de 0.1.8 para 0.1.9 foi validada na VM, preservando uma tarefa pausada.
- Estado das extensões na época: Chrome/Brave 0.1.7 e Edge 0.1.8 publicadas. Os pacotes 0.1.9 estavam anexados para envio às lojas; Firefox e Opera não eram suportados.
- O instalador não fechava automaticamente o FlowDM na bandeja; era necessário fechá-lo manualmente. Instalação limpa não validada.
- Notas completas: [docs/release-v0.1.9.md](docs/release-v0.1.9.md).

## 0.1.8 - prévia experimental

- Torrent/Magnet: limite de buscas simultâneas de metadados, abertura fria coordenada, rateio global de velocidade desde o início e teto agregado de peers.
- Privacidade e interface: passkeys de trackers ocultas, status de tracker indicado como indisponível quando não é fornecido pelo motor, WEBP nos tipos padrão, seleção múltipla com ações em lote e melhor contraste na aba Conteúdo.
- Atualização automática ao iniciar com opção persistida; integração do instalador com a extensão oficial da Chrome Web Store.
- A extensão oficial está em análise na Chrome Web Store; ficará disponível na loja após aprovação do Google. O carregamento manual sem compactação continua funcionando enquanto isso. Firefox e Opera não têm suporte.
- Suíte completa: 417 testes aprovados, nenhuma falha. Prévia experimental para Windows 10/11 x64, sem assinatura digital; Linux e macOS são planos futuros.
- Instalação da 0.1.8 por cima da 0.1.7 aprovada em máquina virtual, preservando uma tarefa pausada e confirmando a opção de procurar atualizações no instalador e em Opções. A publicação na Microsoft Edge Add-ons continua pendente.
- Notas completas: [docs/release-v0.1.8.md](docs/release-v0.1.8.md).

## 0.1.7 — prévia experimental

- Compatibilidade, performance e segurança: velocidade do torrent estável, exclusão segura dos arquivos do torrent, janela Torrent e Colunas estilo IDM, limitador redesenhado, tema escuro sem flash branco, menos CPU parado e catálogos de idiomas completos.
- Notas completas: [docs/release-v0.1.7.md](docs/release-v0.1.7.md).

## 0.1.6 — prévia experimental

- Torrent/Magnet aperfeiçoado: adicionar por arquivo `.torrent` ou magnet com seleção de arquivos e aviso de duplicidade; janela de tarefas com tabela e abas Geral, Trackers, Peers, Conteúdo e Velocidade.
- Pausar, continuar e remover torrents preservando progresso e seleção ao fechar e reabrir o programa.
- Torrents nas mesmas filas dos downloads HTTP/HTTPS e no limitador global de velocidade, com limites de velocidade e de peers por torrent.
- Estabilidade: espera de metadados com aviso e erro claro, estados de sem peers/sem progresso, recuperação automática de rede e DHT também para arquivo `.torrent`.
- Privacidade: anúncio sem a versão do programa, dicas de peer do magnet removidas ao cadastrar e seção de privacidade na Ajuda.
- Validação automatizada: 403 aprovados, 0 falhas e 0 ignorados. Regressão manual de combinações aprovada em 7 casos. Prévia experimental sem assinatura digital; Windows 10/11 x64. Linux e macOS são planos futuros.
- Notas completas: [docs/release-v0.1.6.md](docs/release-v0.1.6.md).

## 0.1.5 — prévia experimental

- Integração opcional aperfeiçoada e validada manualmente no Brave, Chrome e Microsoft Edge, com captura automática, confirmação e devolução ao navegador em falha.
- Tamanho mínimo, tipos de arquivos, regras e exceções de captura editáveis e compartilhados entre FlowDM e extensão.
- Validação reforçada de origens, mensagens, URLs e nomes; URLs assinadas não são incluídas em diagnósticos.
- Extensão ainda carregada manualmente, sem compactação; Firefox e Opera não têm suporte nesta versão.
- Validação automatizada: 376 aprovados, 0 falhas e 2 ignorados de fixtures locais de Torrent. Captura e cancelamento aprovados manualmente nos três navegadores; cold start e tamanho mínimo aprovados no Brave.
- Instalação por cima da 0.1.4 em máquina virtual ainda pendente. Prévia experimental sem assinatura digital; Windows 10/11 x64. Linux e macOS são planos futuros.
- Notas completas: [docs/release-v0.1.5.md](docs/release-v0.1.5.md).

## 0.1.4 — prévia experimental

- Motor HTTP/HTTPS revisado: conexões 1/2/4/8/16/32 (padrão 8), exceções por servidor, limites de velocidade global e por tarefa, respostas validadas e retry limitado de falhas transitórias.
- Pausa e retomada verificadas byte a byte; reabertura preserva tarefas e motivo da pausa. Velocidade e tempo restante mais estáveis.
- Filas com limites simultâneos por fila e global; cota de volume por janela deslizante com pausa e retomada automáticas.
- Marca FlowDM, links internos e metadados de versão do executável atualizados.
- Validação: suíte completa com 338 aprovados, 0 falhas e 2 testes ignorados de fixtures de Torrent; instalação manual da 0.1.4 por cima da 0.1.3 em máquina virtual preservou uma tarefa pausada.
- Notas completas: [docs/release-v0.1.4.md](docs/release-v0.1.4.md). Prévia experimental, sem assinatura digital; Windows 10/11 x64. Linux e macOS são planos futuros.

## Candidato final de empacotamento 0.1.2 (18/12/2026)

- Empacotador alinhado ao build canônico `target/dpi-fix-v012` e com comparação SHA-256 entre executáveis de origem e de estágio. Corrigido LF antes do BOM no arquivo `.iss` que bloqueava a compilação Inno Setup.
- Instalador e assistente de integração limitados ao Brave; Chrome/Edge não são anunciados como validados na 0.1.2. Workflow de release preparado localmente para v0.1.2 e notas de lançamento criadas, sem publicação.
- Rust fmt/test/build PASS (127 testes aprovados/2 ignorados na execução padrão); 39 idiomas × 424 textos e regressões Node PASS. ZIP com 21 arquivos conferidos por SHA-256 e instalador compilado, instalado/desinstalado **em ambiente isolado**, sem alterar instalação habitual.
- Pacotes candidatos no `target/dpi-fix-v012/package`, hashes em `SHA256SUMS.txt`; `dist/v012` preservado. Pendente revisão integral dos diffs, decisão sobre imagens soltas e autorização do usuário para commit/publicação.

## Revalidação local da 0.1.2 — DPI, regressões e pacote candidato (17/12/2026)

- Corrigido o encaixe da janela principal e de janelas secundárias em áreas úteis menores, mantendo o fator de 85% das secundárias; a janela Ajuda teve largura/controles ajustados para 100% DPI.
- Matriz pós-correção: 22 combinações resolução × escala oferecidas pelo Windows, 0 falhas; 14 combinações indisponíveis foram registradas sem forçar modos. Nenhuma janela fora da área útil ou controle fora da área cliente. Capturas visuais confirmaram Ajuda legível em resoluções baixas. Relatório: `docs/testes/dpi-v012.md`.
- Testes: `cargo fmt --check`; `cargo test --locked --offline` (127 aprovados, 2 ignorados no conjunto padrão; as duas fixtures torrent ignoradas passaram separadamente); validações Node de localização, extensão e captura automática; GUI de regressão; torrent local; capturas claro/escuro; pacote portátil extraído em sandbox — PASS.
- Build release, ajuda offline, ZIP portátil e instalador candidatos gerados em `target/dpi-fix-v012`; ZIP validado com downloads HTTP locais e perfil isolado. Instalador apenas compilado; não instalado, conforme preferência do usuário. `dist/v012` não foi alterado.
- Limitações: apenas Windows 11 e um monitor; transição real entre DPIs e Windows 10 não testados. Integração Brave/Chrome/Edge ainda requer fechamento da matriz E2E. Nenhum commit, push, tag ou release.

## Revisão Cloud da 0.1.2 — correções e validação E2E (16/12/2026)

- Host Native Messaging só responde `ok` após `forward_to_running` retornar `Delivered`; cold start inicia o app com `--host-spawn` (sem `--url`), aguarda até 12 s, encerra filho pendente em timeout e devolve `ok:false` para o navegador retomar. A janela é localizada por classe + prefixo do título (aceita versão anterior); segunda instância com `--url` apenas encaminha e encerra; cópia extra iniciada pelo host (`--host-spawn`) sem URL encerra em silêncio, sem trazer a janela principal para frente; duplicata manual continua restaurando a principal.
- Extensão captura em `downloads.onDeterminingFilename`, retorna `true`, chama `suggest()` em todos os caminhos, deduplica por id e mantém fallback legado em `onCreated`; timeout de 15 s no envio ao host, com retomada em falha. Classificação de URL sem extensão considera `item.filename`.
- Confirmação restaura janela da bandeja/minimizada e é trazida à frente com `AttachThreadInput`/`SetForegroundWindow`/`SetFocus`, com fallback `SetWindowPos` topmost + `FlashWindow`.
- Matriz Brave real **24/24 PASS** (12 cenários × “Perguntar onde salvar” ligado/desligado), perfis isolados, override temporário das duas chaves HKCU restaurado e conferido por hash. Testes Rust (111 aprovados, 2 ignorados), Node e empacotamento isolado PASS. Detalhes/limitações em `docs/testes/cloud-v012.md`.
- `HANDOFF.md` reorganizado com resumo atual no topo; histórico em `docs/HANDOFF-historico.md`.
- Pacotes regenerados: `dist/v012/FluxoDM-Setup-0.1.2-x64.exe` (SHA-256 `9d6f1c5d639b1ade8cc9c41c1112e7c9872c276c443b0430f11d9ecbce321b58`) e `dist/v012/FluxoDM-Portable-0.1.2-x64.zip` (SHA-256 `9109ec4c6e4fe2e7c16844b3d7818b6d7fd33036772eee5528955929e6ef81b4`), com `SHA256SUMS.txt` conferido.
- Commit local sem push; quatro imagens da raiz mantidas fora do commit; instalação habitual não alterada; 0.1.3 não iniciada.

## Extensão simplificada e captura automática — 16/12/2026

O usuário autorizou simplificar a extensão e assumir downloads automaticamente. Ícone alterna integração sem popup; OFF indica desligado. Botão direito > Opções e diagnóstico mantém controles avançados. Novas preferências padrão ativam detecção/captura. Downloads HTTP/HTTPS compatíveis são pausados, enviados ao app e cancelados no navegador após abertura da confirmação; falha de conexão retoma no navegador. URLs assinadas são encaminhadas sem registro na lista da extensão. Clique real no Brave -> app instalado -> download 262144 bytes com SHA-256 passou. Testes unitários e de regressão passaram. Ver docs/testes/automatic-v012.md para limites, especialmente cookies, DRM e cancelamento no diálogo.

Arquivos instalados e pacotes 0.1.2 atualizados. Recarregar a extensão no navegador. Esta atualização substitui os registros anteriores que diziam que não havia captura automática. Sem GitHub ou início da 0.1.3.
## Correção da integração no Brave — 16/12/2026

- Corrigido BrowserSetup.cs: Brave usa o registro Google/Chrome no Windows, compartilhado com Chrome. A chave antiga desse local apontava para release-v007 removida. A instalação atual já foi reparada.
- Popup usa a versão do manifest, sem título fixo 0.1.0. Assistente e popup instalados atualizados, com backup.
- Teste completo no Brave PASS: navegador real -> extensão instalada -> registro real -> host instalado -> confirmação -> download de PDF de 1024 bytes e SHA-256 correto. Teste em perfil isolado; detalhes/limites em docs/testes/native-fix-v012.md.
- Automação CDP adicional de Chrome/Edge não concluída; não declarar esses testes ponta a ponta aprovados. Registro Edge temporário foi restaurado.
- Pacotes 0.1.2 recompilados; permanece sem interceptação automática de cliques. Recarregar a extensão no Brave para atualizar o popup. Sem GitHub e sem iniciar 0.1.3.
# Histórico

## 0.1.2 — validação local concluída (15/12/2026)

- Portátil com dados em Data ao lado do EXE e pacote sem resíduos de testes.
- Categorias criadas sob demanda em ambos os modos; Torrents usa sua pasta própria.
- Assistente opcional para registrar Native Messaging de Brave, Chrome e Edge; extensão carregada manualmente.
- 39 catálogos com 404 textos e identificação 0.1.2 nos diálogos e ajuda.
- Empacotamento recompila, atualiza ajuda e audita ZIP e hashes.
- 107 testes padrão e 2 de torrent aprovados, mais testes de interface, HTTP, navegadores, host e instalação isolada. Ver docs/testes/v0.1.2.md para escopo e limites.
- Pacotes locais experimentais, sem publicação no GitHub.

## 0.1.1 — correção de idiomas RTL (15/12/2026)

- 39 idiomas ativos (15.717 entradas: 403 por catálogo). Árabe, persa e hebraico usam leitura RTL somente nos textos, sem espelhar a geometria, menus, ícones ou categorias. Os 37 índices anteriores foram preservados; persa e hebraico retornaram como 37/38 e mantêm a ordem de apresentação original.
- Menu: espaço reservado para indicadores e setas; Português (Portugal) e Português (Brasil) diferenciados. O catálogo PT-PT passou por revisão própria; não foi copiado do PT-BR. Revisados também dias da semana e rótulos centrais em persa/hebraico.
- Compilação de conferência: `target/i18n-unmirrored-v011/release/fluxodm.exe`. A compilação anterior foi preservada. Sem publicação ou push.
- Protocolo de conferência: `scripts/review-layout-invariance-v011.ps1` verifica geometria igual à inglesa, ausência de WS_EX_LAYOUTRTL/WS_EX_RIGHT, ordem dos menus, seleção de idioma, rótulos e capturas reais do menu e diálogos em perfil isolado.
- A cobertura completa não equivale a tradução homologada por falantes nativos; manual offline integral permanece PT-BR/EN. Não declarar qualidade linguística integral ou certificação Windows 10.

## 0.1.1 — 15/12/2026 — conferência de idiomas no Windows (local, para revisão)

- Revisão visual da janela principal dos 37 idiomas e capturas dos quatro diálogos principais em 12 idiomas; revisão terminológica, dias da semana, filas padrão e retomada.
- Correções de alinhamento ao sair do RTL, campos de URL/caminho LTR, escala compacta e código de idioma da Ajuda.
- Teste segmentado corrigido para evitar colisões de diretórios temporários geradas por testes paralelos.
- Evidências e limites da revisão: `docs/i18n-v011-visual-review.md`. Sem publicação no GitHub.

## 0.1.1 — 15/12/2026 — revisão dos idiomas e alfabetos (local, para revisão)

- Catálogo ativo reduzido de 39 para 37 idiomas, retirando temporariamente Farsi e Hebraico após a revisão visual identificar problemas de direção/alinhamento RTL. Os arquivos de tradução foram preservados no repositório para uma possível correção futura.
- Árabe permanece disponível; a configuração RTL da interface fica restrita a esse idioma.
- Migração das preferências antigas: índices de idioma foram remapeados sem alterar as demais opções. Seleções antigas de Farsi/Hebraico retornam ao Português (Brasil).
- Validação offline dos 37 catálogos, placeholders, atalhos de teclado e referências de interface; 75 testes principais, 27 testes do utilitário e 4 testes adicionais aprovados; build release concluído.

## 0.1.1 — 15/12/2026 — conexões configuráveis e refinamento do manual (local, para revisão)

- Faixa superior da janela Ajuda corrigida para ocupar toda a largura, inclusive com escala DPI e janela maximizada. Índice e conteúdo readequados ao redimensionamento e margens internas do leitor.
- Download HTTP/HTTPS permite 1 a 20 conexões reais por arquivo, valor padrão 8, configurável por download ou em Opções avançadas. A quantidade efetiva depende de Range, ETag forte, tamanho e limites do servidor. Vinte linhas de progresso agora refletem segmentos efetivos.
- Persistência do histórico de downloads atualizada para formato v3, com migração de registros v1/v2, ampliando os arrays de progresso e recuperação para 20 segmentos sem perder dados de versões anteriores.
- Revisão de segurança: WinHTTP com validação TLS do Windows em HTTPS preservada, sem fallback inseguro; interface e manual alertam que HTTP não é criptografado.
- Testes de requisições locais 1, 2, 3, 4, 6, 8, 10, 12, 16 e 20 conexões, comparação binária, retomada após reabertura com 20 segmentos e migração dos históricos.

## 0.1.1 — 15/12/2026 — refinamento do Menu Ajuda (local, para revisão)

- Menu Ajuda organizado em seções similares à referência enviada, com dez comandos próprios: Índice da ajuda, Tutoriais, Agendar filas, Torrent/Magnet, Dica do dia, Site do FluxoDM, Entrar em contato, Verificar atualizações, Sobre e Indique a um amigo.
- Leitor de ajuda **offline, nativo Win32**, com árvore de 19 capítulos por idioma, conteúdo original PT-BR/EN-US, botão de voltar, ocultar índice e acesso à impressão.
- Gerador de manual HTML offline com índice, pesquisa, navegação, troca de idioma e impressão no navegador; acompanha o executável na pasta `help` e não depende de instalação de compilador CHM.
- Janela Sobre com logotipo original, versão obtida do `Cargo.toml` e informações de projeto. Dica do dia local; contatos/atualizações via links oficiais; sem instalador nem atualizador automático.
- Regressão de Rust, build release e verificações de janelas reais em Windows; fonte e arte proprietárias do IDM não foram copiadas. A versão v0.1.0 e o Git remoto permanecem intactos.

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

## 0.1.1 — em desenvolvimento — primeira etapa do menu Tarefas

- Reorganizado o menu Tarefas com hierarquia inspirada na referência visual do IDM, preservando o comando próprio Adicionar torrent / Magnet do FluxoDM.
- Adicionados os comandos ativos Adicionar novo download e Sair, reutilizando os fluxos existentes.
- Criados separadores e submenus Exportar e Importar, com opções para arquivo próprio do FluxoDM e arquivo de texto.
- Comandos de lote, captura de site, coletor de links e importação/exportação aparecem desabilitados nesta etapa, pois ainda não possuem implementação funcional. Nenhum comando fictício inicia operações.
- Motores HTTP/HTTPS, filas, Torrent/Magnet, persistência e integração de navegadores permanecem inalterados.
- Validação: cargo fmt --check, cargo check --locked --offline, cargo test --locked --offline (67 testes aprovados; 2 testes de fixture Torrent ignorados por exigirem fixture externa) e cargo build --release --locked --offline --target-dir target\release-v011.
- Executável de avaliação: target\release-v011\release\fluxodm.exe. A versão do pacote, da interface e da extensão acompanha 0.1.1 nesta branch de desenvolvimento.

- Ajustado o menu **Arquivo** para os quatro comandos da referência IDM: **Parar download**, **Apagar**, **Baixar agora** e **Baixar novamente**.
- Os quatro comandos acompanham o estado da seleção e ficam desabilitados quando não há uma tarefa compatível.
- **Baixar novamente** para downloads HTTP/HTTPS concluídos abre a confirmação existente com a mesma URL e um novo nome de destino numerado, sem sobrescrever o arquivo original.

- Menu **Downloads** reorganizado conforme as referências: Pausar todos, Parar todos, Apagar todos os completos, Localizar (Ctrl+F), Localizar próxima (F3), Agendar, submenus para iniciar/parar as filas Principal e Sincronização, Limitador de Velocidade e Opções.
- Implementados localizar por nome/URL/descrição, ações globais de pausa/parada, seleção de fila Principal/Sincronização e limitador global de velocidade HTTP/HTTPS com limite dividido entre transferências ativas.
- Os comandos globais são habilitados/desabilitados conforme existam tarefas ativas/em fila ou concluídas. A opção atual do limitador é marcada no submenu.
- Configuração do limitador é mantida durante a sessão atual; torrents não são incluídos no limite global.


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

## Idioma inglês — 15/12/2026 — etapa funcional 0.1.1

- Corrigido o índice interno de idioma: English usa o índice 0 do catálogo (Português(Brasil) permanece no índice 30). Antes, a rotina de tradução tratava o índice 1 como inglês, impedindo que a seleção English ativasse as traduções.
- A seleção English agora salva a preferência e reconstrói os menus imediatamente; a escolha permanece após fechar e reabrir o FluxoDM.
- Traduzidos os menus principais, comandos da barra de ferramentas, categorias, cabeçalhos das colunas, estados principais da lista e valores padrão das filas Principal/Sincronização, tamanho desconhecido e sessão/demonstração.
- Traduzidos os itens dos submenus Tarefas, Arquivo, Downloads e Visualizar, incluindo ordenação, barra de ferramentas, ícone da bandeja, fonte e idioma.
- O catálogo continua exibindo os 39 idiomas de referência, mas apenas English e Português(Brasil) ficam habilitados enquanto os demais não tiverem traduções revisadas.
- Validação: cargo fmt --check, cargo check --locked --offline e cargo test --locked --offline aprovados: 69 testes da aplicação + 27 do fetch + 4 do host (100 aprovados; 2 testes Torrent ignorados por dependerem da fixture).
- Build Release concluído em target/language-en-v011-final/release/fluxodm.exe. Teste visual confirmou troca imediata para English e persistência após reabrir.
- Pendência conhecida: algumas janelas secundárias e mensagens de erro ainda contêm textos em português. English está funcional na interface principal e menus, mas não deve ser considerado tradução integral de todos os diálogos. Não criar Release pública; a conclusão da tradução integral permanece pendente.
- Nenhum push foi realizado nesta etapa, pois a tradução integral ainda precisa ser concluída.

## Backup GitHub da etapa 0.1.1 — 15/12/2026

- A pedido do usuário, o estado experimental foi enviado para a branch work/ui-refinement-0.1.1 do repositório privado AndreLLuz/FluxDM.
- Commit enviado: be8dc47 — Refina interface 0.1.1 e corrige idioma English.
- A branch main e a referência v0.1.0 permaneceram intactas. Nenhum GitHub Release foi criado.
- Um tag local antigo v1.0.0 foi enviado automaticamente pela configuração de push-follow-tags; como era um marco experimental com rótulo incompatível, foi removido imediatamente do remoto e local. Permanecem os tags v0.0.3 e v0.1.0.

## Fechamento 0.1.1 — distribuição para testes (15/12/2026)

- Build Windows x64 completo com instalador Inno Setup (PT-BR/EN) e ZIP portátil; ambos incluem ajuda, extensão, host e scripts opt-in. O portátil usa o perfil Windows; nenhum registro de navegador é alterado automaticamente.
- Regenerar: cargo fmt --check; node scripts/check-locales.cjs; cargo test --locked --offline --target-dir target/i18n-work-v011; cargo build --release --locked --offline --target-dir target/i18n-unmirrored-v011; node scripts/build-help-v011.cjs --release-dir target/i18n-unmirrored-v011/release; powershell -NoProfile -File scripts/package-v011.ps1. Pacotes e SHA256SUMS em dist/.
- Testes finais: 107 aprovados, 2 ignorados, 0 falhas; 39 catálogos e 546 rótulos reais; geometria, menus, sem espelhamento. Instalação/desinstalação isolada: 22 arquivos idênticos ao ZIP; desinstalação limpa. Instalação silenciosa testada, assistente interativo não percorrido nesta rodada.
- Limitações: versão experimental, sem assinatura digital, loja de extensões ainda pendente, ajuda PT-BR/EN; revisão linguística por falantes nativos e teste em Windows 10 ainda pendentes. Branch de trabalho e tag 0.1.1, mantendo tag 0.1.0 e código main. Publicação autorizada pelo usuário.

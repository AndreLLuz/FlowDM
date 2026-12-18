# Pendências — FluxoDM 0.1.2

> **Estado atualizado em 18/12/2026:** captura de dois links seguidos passou em E2E isolado no Brave, com “Perguntar onde salvar” ligado e desligado, duas confirmações no FluxoDM e SHA-256 dos dois arquivos conferido. Evidência mais recente: `docs/testes/browser-captura-simultanea-2026-12-17.md`. Fallback por host ausente e cancelamento passaram em E2E focal no Brave com a preferência ligada/desligada. O usuário definiu Brave como navegador único de validação da 0.1.2; Chrome/Edge ficam fora do escopo e seguem sem compatibilidade comprovada. Faltam conferir diffs e fechar os pacotes candidatos. Estados abaixo são históricos, exceto onde uma atualização posterior os substitui.
Atualizado em 18/12/2026. Trabalhar em etapas pequenas, registrar evidências e atualizar este arquivo após cada etapa. PASS anterior não equivale a regressão final aprovada.

## Organização
- [x] 01. Pasta oficial FluxoDM-Chat; cópias Work/OpenCode removidas manualmente pelo usuário; conferência de Documentos e Git realizada.
- [x] 02. Consolidar HANDOFF e checklist; preservar relatórios históricos e retorno Codex.
- [x] 03. Corrigir somente valores pt-BR.json conforme target/scan-acentos.cjs; preservar chaves, placeholders, UTF-8 e outros idiomas.
  - Evidência 16/12/2026 (Cajú): 20 valores corrigidos (16 do scan, exceto o falso positivo "puderam", mais conclusão, Índices, indisponível e peças da revisão manual); 404 chaves/ordem, placeholders, UTF-8 sem BOM e CRLF preservados; arquivo aprovado pelo usuário e substituído, com releitura byte a byte idêntica (SHA-256 1c599f3377878ecbf28ee0668ad8717d3f9502ffb99d1e40e815cf4a698119f6, 28.350 bytes); rescan sinaliza somente "puderam".
- [x] 04. Validar JSON, check-locales e git diff; falso positivo "puderam" não deve ser alterado.
  - Evidência 16/12/2026 (Cajú): JSON válido; check-locales inicialmente reprovou por problema preexistente (literais Cancelado/Sim/Não sem chave nos catálogos, caindo para português em todos os idiomas). Correção aprovada e aplicada: src/ui.rs passou a usar a chave existente "cancelled" e as chaves Sim/Não traduzidas foram adicionadas aos 39 catálogos (404 para 406 strings), com cópia de segurança em target/backup-check-locales-20261216. Revalidação após a aplicação: check-locales PASS integral (39 idiomas, 406 strings cada, placeholders, atalhos e literais da UI OK); arquivos relidos idênticos aos aprovados.
  - Conferência independente ChatGPT: check-locales PASS; 39 catálogos UTF-8, 406 chaves cada; Git HEAD confirma 20 valores pt-BR alterados somente por acentos e duas chaves novas por catálogo. Diff contra backup de ui.rs confirma somente troca Cancelado por cancelled. Scan restante: apenas puderam (falso positivo). Diff --check dos catálogos e ui.rs sem erros; três avisos de linha vazia no EOF em arquivos anteriores, revisar na etapa 18. Sem build/commit/push.
- [ ] 04.1. Observação registrada em 16/12/2026, sem correção por decisão do usuário: nos catálogos zh-CN e zh-TW, a chave "Sim (simulado)" está traduzida como 有（模拟）/有（模擬）, que não significa "sim"; revisar a tradução chinesa em etapa própria.

## Interface
- [x] ComboBoxes claro/escuro: Codex registrou CAPTURAS=OK e CHAT_REVIEW_GUI=PASS a 225%.
- [x] 05. DPI: corrigido e revalidado na matriz final; ver fechamento desta retomada e `docs/testes/dpi-v012.md`. Limitações de Windows 10/multimonitor permanecem explícitas.
  - Em andamento 16/12/2026: instrumentação `docs/testes/check-dpi-v012.ps1`, executável isolado `target\dpi-v012\release\fluxodm.exe` (SHA-256 `7A2961945CD9BAE6AD9BCAC8CCA80A335A5A7195C121BDFB92B730A4055ED644`; anterior preservado) e relatório `docs/testes/dpi-v012.md`. Linha de base inicial somente em 3840x2160 a 225% (216 DPI, área útil 3840x2052), perfil isolado: 14 janelas abertas e conferidas (principal, confirmação, Opções, Agendador, Colunas, Localizar, Limitador, Sobre, Apoio, Ajuda, Progresso com detalhes/resumido, exclusão e conclusão), 0 fora da área útil, 0 controles fora da cliente/zerados/truncados; 85% das secundárias preservado. Capturas em `docs/testes/capturas-dpi-v012`; bruto em `target\dpi-v012\baseline\inspect.txt`. Nenhum defeito comprovado nesse cenário; nenhum código-fonte alterado e nenhuma configuração de tela mudada. Faltam 100/125/150%, resoluções menores e transição entre monitores; aguardando autorização para troca supervisionada de escala.
  - Testes de resolução 16/12/2026 (autorizados): scripts `docs/testes/display-mode-v012.ps1`, `guard-display-v012.ps1`, `restore-display-v012.ps1` e `check-dpi-resolutions-v012.ps1`; backup `target/dpi-v012/display-original.json`; guard independente por batimento/prazo e logs em `target/dpi-v012/resolution-tests`; restauração final conferida em 3840x2160@60Hz, 225% (216 DPI). **2560x1440@100Hz a 225%** (`target/dpi-v012/2560x1440/inspect.txt`; 14 capturas em `docs/testes/capturas-dpi-v012/2560x1440`): 5 janelas com problema comprovado — Principal (moldura 170 px fora à direita e 120 px abaixo da tela; cliente limitada a 2564x1349; botão `Apoie` cortado 32 px), Agendador (153 px abaixo da área útil/45 px fora da tela), Ajuda (173/65 px), Progresso com detalhes (153/45 px) e Apoio (38 px sob a barra de tarefas); as outras 9 couberam. **1920x1080@60Hz**: 225% indisponível no Windows nesta máquina (faixa 100–175%); executado cenário suplementar a 100% (`target/dpi-v012/1920x1080-dpi100/inspect.txt`; capturas em `docs/testes/capturas-dpi-v012/1920x1080-dpi100`): todas as 14 janelas couberam, mas houve indicador de texto truncado em 18 controles de 11 janelas, com corte visual confirmado em Ajuda; aguardando decisão sobre 1920x1080 em 100%/175% e autorização para escalas 100/125/150%. Nenhum código-fonte alterado; nenhum commit/push/tag/release.
  - Matriz ampliada 16/12/2026 (critérios atualizados: foco em Windows 10/11 Full HD/2K/4K, não apenas TV 4K): `docs/testes/check-dpi-matrix-v012.ps1`; 33 execuções PASS (22 combinações resolução×escala + 11 de frequência), 462 capturas em `docs/testes/capturas-dpi-v012/matrix`, brutos/resumo em `target/dpi-v012/matrix` e `target/dpi-v012/matrix-analysis.txt`. Limitações `WINDOWS_UNSUPPORTED` registradas: 1280x720 só 100%; 1366x768 100–125%; 1600x900 100–150%; 1920x1080 100–175%; 2560x1440 100–225%; 3840x2160 100–350% (testado até 225%). **3840x2160** sem problemas em 100–225% e 120/144 Hz; **2560x1440** limpo até 150%, Principal fora em 175/200% e 5 janelas fora em 225% (Principal com `Apoie` cortado, Agendador, Ajuda, Progresso detalhes, Apoio); **1920x1080** Principal em 125%, 4 janelas em 150%, 6 janelas + `Apoie` em 175%; **1600x900** Principal em 100%, 4 janelas em 125%, 6 janelas + `GitHub`/`Apoie` e rodapé do Progresso detalhes fora da cliente em 150%; **1366x768** Principal/Ajuda em 100%, 6 janelas + `Apoie` em 125%; **1280x720** 4 janelas fora em 100%. Em 100%, detector sinalizou 18 controles em 11 janelas em todas as resoluções; revisão visual confirmou corte real em Ajuda; em 125% 3 sinalizações não confirmadas visualmente; 150–225% sem sinalizações. Frequências extras idênticas à base; 2560x1440@120 Hz → 119 Hz (`REFRESH_MODE_FAIL`), 119 Hz testado PASS. Restauração final conferida 3840x2160@60Hz/225%/216 DPI. Multi-monitor e Windows 10 não testáveis neste ambiente. Nenhum código-fonte alterado; aguardando decisão do usuário antes de propor correções.
- [ ] 06. Inicialização em tema claro e troca de tema com diálogo aberto.
- [ ] 07. Conferir progresso, conclusão e exclusão nos dois temas; manter faixa cinza sem texto técnico.
- [ ] 08. Bandeja: minimizar janela de download sem interromper transferência, tooltip "Minimizar para a bandeja", restaurar, selecionar múltiplos downloads e remover ícone quando não houver downloads minimizados.

## Downloads
- [x] Teste GUI anterior: destinos, nomes duplicados, conclusão, controles de exclusão, pausa preservando .part, retomada com Range e SHA256, cancelamento sem publicar arquivo final.
- [x] 09. Exclusão física, confirmação e preservação de arquivos preexistentes revalidadas no teste GUI isolado; ver `docs/testes/check-chat-review-final-v012.ps1` e auditoria Chat 06.
- [x] 10. Pausa, retomada com Range/hash, cancelamento e avisos revalidados no GUI isolado; casos sem ETag cobertos pelo teste Node `check-auto-v012.cjs`. Ver fechamento abaixo.
- [~] 11. Reclassificação de ISO/IMG/BIN conforme plano do usuário ficou para a 0.1.3; não alterar este comportamento durante o fechamento da 0.1.2.
- [ ] 12. Nome provisório .bin, nome/extensão final após redirecionamento, colisões _2/_3 e correspondência entre disco e interface.
- [~] 13. Bandeira/localização do servidor pertence aos ajustes planejados da 0.1.3; deferido, sem implementação nesta versão.

## Navegadores e revisão Cloud
- [x] Cloud: cinco pontos corrigidos/documentados; Brave E2E anterior 24/24, simultâneos 15/15; captura/mídia e setup Chrome/Edge anteriores PASS.
- [x] 14. Brave: dois links seguidos com preferência ligada/desligada e SHA-256 dos dois arquivos PASS; fallback com host ausente 2/2; cancelamento com aviso 2/2. A janela principal permaneceu oculta. Evidência: `docs/testes/browser-captura-simultanea-2026-12-17.md`.
- [~] 15. Escopo definido pelo usuário: validar somente Brave na 0.1.2. Chrome/Edge não foram testados integralmente e ficam fora do critério de fechamento desta versão; compatibilidade permanece não verificada.
- [ ] 16. Conferir integralmente docs/CORRECOES-CLOUD-0.1.2.md e limitações de docs/testes/cloud-v012.md; testar internet real quando viável.

## Fechamento
- [~] 17. Windows 11 validado; Windows 10 não está disponível neste ambiente, portanto sua compatibilidade permanece não verificada.
- [x] 18. Regressões Rust, Node, GUI, torrent local e portátil executadas em rodadas anteriores; instalador recompilado e instalação/desinstalação isolada PASS em 18/12. Assistente interativo Brave e Windows 10 não verificados nesta rodada; consultar relatórios de fechamento.
- [~] 19. Revisão seletiva do Git realizada em 18/12: quatro imagens da raiz identificadas (sem referências literais no código de produção) e preservadas fora da seleção sugerida; capturas de testes devem ser triadas por privacidade. Os dois HANDOFFs históricos removidos foram reconhecidos pelo usuário como substituídos pelo `HANDOFF.md` oficial; referências foram corrigidas e suas versões antigas seguem acessíveis pelo Git. Não adicionar nada automaticamente. Relatório `docs/testes/revisao-git-pre-release-2026-12-18.md`; faltam reconciliação e revisão completa antes do commit.
- [x] 20. CHANGELOG, HANDOFF, checklist, relatório DPI e README atualizados. README destaca a candidata 0.1.2/Brave e preserva versão pública 0.1.1. Notas de release v0.1.2 preparadas, sem publicação.
- [x] 21. EXE, ZIP e Setup candidatos regenerados em `target/dpi-fix-v012/package`; ZIP conferido arquivo a arquivo por SHA-256 (21/21) e instalador instalado/desinstalado **somente em sandbox com AppId isolado**, sem alterar a instalação habitual. `dist/v012` preservado; publicar/mover só com autorização. Evidência: `docs/testes/ajuste-empacotador-brave-2026-12-18.md`.
- [x] 22. Revisão técnica final: diff de `src/ui.rs`, módulos duplicatas/Brave e auxiliar C# de teste analisados; rótulo `Integrar com Brave` alinhado. Repetidos Rust fmt/test/build (127 PASS, 2 ignorados), Node, idiomas, verificação integral do ZIP e instalação/desinstalação isolada (21 arquivos PASS). Staging seletivo preparado sem capturas/recursos avulsos/auxiliar C#; commit e publicação tratados em etapas separadas.
- [ ] 23. Publicação GitHub somente com autorização explícita; não iniciar 0.1.3.

Nota histórica de 16/12: o DPI ainda aparecia como próxima tarefa antes da correção e revalidação registradas no fechamento abaixo. A etapa 05 está concluída no escopo testável. Não modificar instalação habitual, downloads pessoais, perfis reais dos navegadores ou configurações permanentes do Windows. Não fazer push, tag ou release.
## Validação restrita solicitada nesta retomada
- [x] Quatro correções: nomes/extensões recebidos do navegador; EXE em Programas; confirmação sem restaurar a principal; repetidos _2/_3 sem sobrescrita. Relatório: docs/testes/four-fixes-v012.md. Corrigida prioridade da categoria pelo nome real quando a URL possui extensão conflitante.
- Item 12 possui evidência para captura com nome informado pelo navegador; não generalizar para resolução de metadados de qualquer URL colada manualmente.
- DPI, demais funcionalidades e fechamento de pacotes não fazem parte desta rodada. Itens 14–18 não podem ser marcados integralmente com estes testes. Checkpoints e backup externo preservados.

## Retomada de auditoria — 17/12/2026
- Download completo (Abrir/Abrir com/Abrir pasta/Fechar) e exclusão (cancelar, somente lista, lista + disco, lista vazia) passaram em perfis isolados. Evidências e ressalva do harness remoto: docs/testes/auditoria-retomada-chat06-2026-12-17.md.
- Regressão Rust: fmt PASS; cargo test PASS (125 aprovados, 2 ignorados, 0 falhas); catálogos PASS (39 × 407 strings); extensão Node PASS; diff --check PASS; build Release isolado PASS com avisos de código não utilizado.
- Torrent GUI: teste parcial bloqueado porque o magnet de fixture aponta para tracker local 127.0.0.1:61395 sem serviço escutando. Não tratar como falha do motor nem como aprovação; repetir com tracker/seeder controlados ativos.
- Nenhuma alteração de produção, commit, push, tag, release ou atualização de pacotes nesta retomada. Próxima prioridade: reparar/validar fixture torrent e continuar a matriz E2E/portátil/instalador.


## Torrent/Magnet — 17/12/2026 (após a auditoria)
- [x] Teste GUI torrent + magnet em loopback, com tracker e seeder ativos: PASS. Evidência: docs/testes/torrent-magnet-chat07-2026-12-17.md. Não encerra o item 18.
- [x] 2 testes Rust de torrent ignorados executados com a fixture ativa: PASS (2/0).
- [x] Estado funcional do botão Excluir validado no build canônico pela API Win32: desativado sem seleção; habilitado com uma linha; desativado ao limpar a seleção; comando ignorado sem seleção. Sem captura visual manual. Evidência em `docs/testes/fechamento-v012-2026-12-17.md`.


## Fechamento da retomada final — 17/12/2026
Relatório detalhado: `docs/testes/fechamento-v012-2026-12-17.md`. Este status é a referência atual; resultados antigos mantidos acima são históricos.

- DPI (05): concluído no escopo testável; matriz pós-correções 22/22, 0 falhas, 14 modos indisponíveis, sem janelas/controles fora dos limites. Windows 10 e multi-monitor permanecem não verificados.
- Downloads (09/10): exclusão, pausa, retomada, Range/hash e cancelamento passaram em GUI isolada; simulações Node de captura automática passaram. Torrent/Magnet local e duas fixtures Rust passaram.
- Temas (06/07): capturas de confirmação, Opções, Agendador e ComboBoxes em claro/escuro passaram; não foi provada a troca de tema com diálogo já aberto nem a matriz visual completa de progresso/conclusão/exclusão nos dois temas.
- Bandeja (08): foco automatizado anterior reportou os casos de minimização/restauração PASS; evidência depende do harness do navegador e não substitui a matriz browser atual.
- Navegadores (14/15): ainda pendentes. A execução Brave mais recente deu 1/4; cancelamento requer atualizar o roteiro para responder à janela nova, e o cenário de downloads simultâneos com prompt desligado precisa ser revalidado. Chrome/Edge sem matriz integral atual. A tentativa foi parada pelo bloqueio do Remote Desktop Commander ao comando `reg`; não usar outra ferramenta/caminho para contornar.
- Itens planejados para 0.1.3: categoria Geral/ISO e identificação de localização/bandeira do servidor. Revisão zh-CN/zh-TW permanece adiada conforme decisão do usuário.
- Regressões: `cargo fmt --check`; 127 testes Rust passaram, 2 ignorados padrão; fixtures torrent executadas separadamente 2/2; Node, GUI e portátil passaram. O instalador foi compilado, mas não instalado. Artefatos candidatos somente em `target/dpi-fix-v012/package`; `dist/v012` intacto.
- Ainda não abrir a 0.1.3. Permanece a validação E2E Brave/Chrome/Edge. O estado funcional do botão Excluir passou; não foi feita captura visual manual. Também faltam decisão sobre as quatro imagens soltas, revisão dos diffs e aprovação de commit. Publicação exige autorização específica.

## Baseline único e regressão confirmada pelo Codex — 17/12/2026
- Árvore editável única: `C:\Users\AndreLL\Documents\FluxoDM-Chat`. Build de teste canônico atual: `target\dpi-fix-v012\release\fluxodm.exe` (SHA-256 `24C0D9C75EF69A4258B47FA28027CD05A50DAB6D9F18EABC123FCB7D4A200D4A`; validado no relatório `docs/testes/browser-captura-simultanea-2026-12-17.md`). O hash é identificador do build e muda após alterações; registrar sempre o hash junto dos testes. O executável `target\release-v011\release\fluxodm.exe` fica apenas como referência 0.1.1.
- Revalidação no alvo canônico: `cargo fmt --check --all` PASS; `cargo test --locked --offline` PASS (127 aprovados, 2 ignorados no conjunto padrão); fixtures torrent executadas separadamente PASS (2/2); `scripts/check-locales.cjs` PASS (39 catálogos, 407 textos); `check-extension-v012.cjs` e `check-auto-v012.cjs` PASS; `check-chat-review-final-v012.ps1` PASS (categorias, nomes `_2/_3`, conclusão/exclusão, pausa, retomada Range/SHA-256 e cancelamento); teste adicional de estado do botão Excluir PASS (desabilitado sem seleção, habilitado com seleção e novamente desabilitado ao limpar); `node --check` do roteiro Brave PASS; `git diff --check` PASS.
- Não houve edição de código de produção, build de distribuição, instalação, alteração do Registro, commit, push, tag ou release nesta revalidação. A matriz atual de integração E2E dos navegadores continua pendente. O estado do botão Excluir foi verificado via Win32, sem captura visual manual.


## Atualização após teste manual no Brave — 17/12/2026

- [x] Captura de dois links em sequência com confirmações independentes; nenhuma janela do Explorer apareceu.
- [x] A janela principal ficou oculta enquanto as confirmações do FluxoDM apareceram em primeiro plano.
- Código e evidências: `src/ui.rs` e `docs/testes/browser-captura-simultanea-2026-12-17.md`. Build canônico atual: `target/dpi-fix-v012/release/fluxodm.exe`, SHA-256 `24C0D9C75EF69A4258B47FA28027CD05A50DAB6D9F18EABC123FCB7D4A200D4A`.
- Esta validação manual fecha apenas a reprodução simultânea e a visibilidade da janela principal. Não marca a matriz E2E Brave completa como aprovada.
- **Próxima etapa:** atualizar/executar o roteiro E2E do Brave nos casos ainda pendentes: prompt para salvar ligado e desligado, fallback e cancelamento com o aviso atual. Preservar os resultados anteriores e não contornar bloqueios de Registro.
- Depois da matriz: revisar visualmente o estado do botão Excluir, regenerar os candidatos EXE/ZIP/instalador em `target/dpi-fix-v012/package` com o build final, conferir os quatro arquivos de imagem soltos e revisar os diffs locais.
- Chrome/Edge permanecem sem matriz integral atual; definir se ficam fora do escopo de validação desta 0.1.2. Sem instalação, commit, push, tag ou publicação até decisão/autorização própria.


## Atualização da regressão Brave — 17/12/2026

- [x] Smoke E2E sem alteração no Registro: extensão-fonte, Native Messaging, observação de download do navegador, filtragem de URL privada e transferência de fixture ao FluxoDM com SHA-256 correto. Evidência em `docs/testes/browser-captura-simultanea-2026-12-17.md`.
- [ ] Regressão ampliada: preferências “Perguntar onde salvar” ligadas/desligadas, fallback e cancelamento. O roteiro legado que cobre esses casos alterna o Registro; não foi executado.


## Atualização da regressão Brave — rodada E2E
- [x] Falhas simuladas do host com fallback do navegador: 8/8 (prompt ligado/desligado).
- [x] Cancelamento da confirmação e resposta ao aviso: 2/2; download fica interrompido e janela principal oculta.
- [x] Restauração/verificação do Registro nas duas chaves: PASS; valor original canônico restaurado.
- [ ] Downloads simultâneos seguem inconclusivos: o harness legado espera fallback/diálogo “Salvar como” incompatível com a captura paralela atual. Atualizar o auxiliar para localizar duas confirmações por URL, aceitar cada uma e conferir hashes. Não marcar integração browser como concluída ainda.
- Chrome/Edge sem matriz integral nesta rodada. Nenhum código de produção foi alterado; sem instalação, commit, push ou publicação.
- Evidência detalhada: `docs/testes/browser-captura-simultanea-2026-12-17.md`.


## Reteste de capturas paralelas — resultado histórico
- As primeiras tentativas foram inconclusivas por falhas no harness (codificação do título e URLs duplicadas). O resultado abaixo as substitui para o cenário testado.

## Atualização E2E — captura sequencial no Brave (17/12/2026)
- [x] Dois links consecutivos, duas confirmações independentes e SHA-256 dos dois arquivos verificados: PASS com “Perguntar onde salvar” ligado e desligado.
- Evidência/hashes: `docs/testes/browser-captura-simultanea-2026-12-17.md`. Harness executado em perfil temporário; removido após sucesso.
- [ ] Permanecem: decidir cobertura Chrome/Edge, revisar integralmente a matriz de erros de host (resposta inválida/crash/timeout; há evidência anterior 8/8), conferir diffs e validar os pacotes candidatos. Não fechar a 0.1.2 ainda.
- Esta rodada não alterou código de produção, Registro, instalação, build oficial, Git staging, commit, push ou publicação.\n\n## Atualização de fechamento — 18/12/2026

- [x] Revisar respostas inválidas, encerramento e timeout do Native Messaging no Brave: 6/6 PASS, prompt ligado/desligado; fallback do navegador concluiu. Registro restaurado e verificado.
- [x] Conferir visualmente Excluir sem seleção: observado desativado. Não foi retida captura, pois a tela exibia dados pessoais de downloads. Teste funcional anterior já cobria ausência/presença/limpeza da seleção.
- [x] Regressões atuais: fmt PASS; Rust 127 PASS/2 ignorados; extensão, captura, fallback e determinação de nome Node PASS; 39 catálogos × 407 strings PASS; diff check PASS (avisos de LF/CRLF apenas).
- [x] Gerar e validar candidatos em `target/dpi-fix-v012/package`: ZIP portátil com 22 entradas, extensão 0.1.2 e payloads app/host correspondentes ao build canônico; Setup compilado; SHA-256 conferidos por `SHA256SUMS.txt`.
- [ ] Revisar integralmente todos os diffs locais e decidir o destino das quatro imagens soltas. Git staging vazio; não houve commit/push.
- [ ] Instalação de validação do Setup não executada. `dist/v012` não foi alterado. Não publicar sem autorização específica.
- Chrome e Edge permanecem fora do escopo 0.1.2, por decisão do usuário.
- Um comando PowerShell de captura visual foi bloqueado pelo Defender e removido. Não permitir/restaurar nem adicionar exclusão.

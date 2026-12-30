# Handoff — estado atual do FlowDM (preparação da 0.2.3)

## Estado vigente

- **FlowDM 0.2.3 está em preparação para publicação** como prévia experimental, gratuita, de código aberto sob licença MIT e sem assinatura digital, para Windows 10 e 11 (x64). A 0.2.2 permanece a última versão pública até a publicação da 0.2.3.
- A release 0.2.2 inclui instalador x64, ZIP portátil e `SHA256SUMS.txt`. O teste de atualização da 0.2.1 para a 0.2.2 na VM foi aprovado, preservando histórico e downloads pausados. Detalhes e validação: [docs/release-v0.2.2.md](docs/release-v0.2.2.md).
- Integração com Brave, Chrome, Edge, Firefox e Opera. Situação confirmada pelo responsável: Chrome 0.2.2 publicada e aprovada (também utilizada no Brave), Edge 0.1.9 publicada e 0.2.0 em análise, Firefox e Opera 0.2.2 aguardando análise. A 0.2.3 das extensões será enviada a cada loja conforme a situação dela, sem prazo anunciado.
- A refatoração 0.2.3 foi concluída com os 14 itens aprovados e commitados localmente. Preservou o comportamento do programa e incluiu as correções dos botões duplicados “Ocultar aba” e do empacotamento da integração Firefox no instalador. No item 14, a regressão completa passou (513 testes Rust, 13 Node, integração, 39 catálogos e sete novas verificações do pacote real), com build Release. A atualização por cima da 0.2.1 foi aprovada em uma VM nova do Hyper-V; histórico e download pausado foram preservados, captura Firefox de `.exe`, `.7z` e `.msi` funcionou e “Testar conexão” concluiu. O executável instalado teve o SHA-256 esperado. Essa validação ocorreu com a build de teste ainda numerada 0.2.2.
- O item 13 documenta a [arquitetura após a refatoração](docs/ARQUITETURA-0.2.3.md). O [cronograma](docs/CRONOGRAMA-0.2.3.md) registra o progresso, as validações e o escopo de cada etapa.
- A preparação da publicação avançou pelos itens 01 a 10. A regressão completa passou, os quatro binários Release e os pacotes 0.2.3 foram gerados e validados, e a atualização por cima da 0.2.1 foi aprovada na VM, preservando histórico e download pausado. O item 11 concluiu a auditoria final dos diffs, documentos e artefatos; não houve stage, commit, push ou publicação. Os pacotes históricos 0.2.2 continuam na pasta original.
- A conferência final encontrou um ajuste textual pendente no About: o rótulo atual da 0.2.3 diz “Prévia experimental publicada”, embora a versão ainda esteja em preparação e a 0.2.2 continue sendo a última pública. Corrigir esse rótulo antes de considerar pronta a build final de publicação.
- Observações do teste da VM para tratar depois da publicação: (1) a árvore do manual de ajuda tem letras muito pequenas no painel esquerdo; (2) no Brave, em algumas capturas, a janela do Explorador de Arquivos aparece junto com a tela do FlowDM, enquanto no Chrome e no Edge o download ocorre normalmente; (3) as pastas das categorias só são criadas no primeiro download de cada categoria, e o desejado é criá-las durante a instalação.
- **Próximo passo:** corrigir o rótulo do About e repetir as conferências afetadas antes do fechamento final. Commit, push, publicação da [release v0.2.3](https://github.com/AndreLLuz/FlowDM/releases/tag/v0.2.3) e envio das extensões às lojas continuam dependendo de autorizações separadas.
- Linux e macOS continuam como planos futuros, sem prazo anunciado. O projeto permanece sob licença MIT.

O restante deste arquivo é histórico de etapas e sessões anteriores, incluindo registros de 18/12/2026. Esses registros foram mantidos para continuidade e não descrevem a versão atual quando divergirem desta seção.

## Histórico legado — registros anteriores (inclui 18/12/2026)

## Licença e inscrição — 21/12/2026

- O FlowDM/FluxoDM adotou a licença MIT; `LICENSE` foi publicado na `main` no commit `9019bed840801526042dae3844f5d69784538d2f`.
- André Luz enviou a inscrição no Codex for Open Source nesta data e viu a confirmação na página; não foi exibido número de confirmação. Não enviar inscrição duplicada.

## FlowDM 0.1.3 — item 18 (21/12/2026)

- Marca revisada na interface, nos 39 catálogos, extensão e ajuda offline (19 capítulos em português e inglês). A identidade interna de instalação, a pasta de dados, o nome dos binários, a chave da extensão e o host Native Messaging foram preservados para atualização da 0.1.2.
- Empacotamento local da candidata 0.1.3 concluído: scripts/package-v013.ps1, packaging/FlowDM-v013.iss e fluxo manual de release preparados. Setup e ZIP em target/flowdm-v013/package, com LICENSE MIT e SHA256SUMS.txt.
- Compilação Rust offline (aplicativo e host) e Inno Setup bem-sucedidas. Instalação e desinstalação validadas pelo usuário na VM (item 17 concluído). Item 18 em andamento: 217 testes passaram, 2 ignorados, leitura do catálogo v3 e filas v1 verificada; resta atualização real da 0.1.2 na VM. Autenticação HTTP Basic será validada posteriormente por decisão do usuário. A versão pública segue FluxoDM 0.1.2.

## Estado atual para continuação no Codex (Chat 09 — 20/12/2026)

- A etapa atual foi o refinamento das telas **Opções > Tipos de arquivos**, **Lista de exceções** e **Salvar**. Resumo, build oficial, limitações verificadas e preservação de arquivos estão em [docs/RETOMADA-CHAT09-OPCOES.md](docs/RETOMADA-CHAT09-OPCOES.md).
- O executável oficial desta revisão está em `target\release\fluxodm.exe`. Não usar as pastas `target\item*` como a revisão atual.
- Próximo passo: abrir a pasta oficial no Codex, conferir `git status --short` e o diff, retomar os pontos ainda pendentes no documento Chat 09 e, depois, continuar em **Opções > Downloads**.
- Não reaplicar mudanças de Chat 09 sem antes conferir o código atual. Preservar alterações locais e backups restantes; não usar reset/clean ou publicar alterações.
- O README permanece voltado ao uso do programa. Este handoff e o documento Chat 09 são a referência de desenvolvimento atual.


## Integração oficial - etapa 1 e fase 2A rev5 (19/12/2026)

- Patch cumulativo rev5 validado na cópia isolada FluxoDM-OpenCode-0.1.3 (baseline f20f31b); SHA-256 FBB5631CA7E65D4B6EC2926A320FD5FC02584D2F606427EE3584562C899E1163. Aplicado seletivamente à branch work/ui-polish-0.1.3, HEAD 3666e9d, sem aplicar rev4 separadamente.
- HANDOFF.md conciliado sem substituir o histórico local. Os relatórios importados em docs/testes preservam a etapa 1 e as revisões anteriores; rev5 substitui o watchdog por operações WinHTTP assíncronas com dono único, callbacks por ID e cancelamento após retorno da chamada nativa.
- Validacao na copia isolada e no projeto oficial: 206 aprovados (168 app + 28 fetch + 10 host), 2 ignorados preexistentes, 0 falhas. No oficial: cargo fmt --all -- --check, cargo test --offline --locked, cargo check --offline --locked --all-targets e cargo build --offline --locked --release --bin fluxodm: PASS. Executavel oficial target/release/fluxodm.exe SHA-256 4952EA4BB24A17EBCE2DB8FBE5445DAA2CBCACAE0C4520427FBA471C60682DE9. Backup do executavel anterior no diretorio de backup; comparacao de certificados antes/depois sem diferencas. Nenhum navegador ou FluxoDM foi fechado.
- Item 10 concluído na pasta oficial em 20/12/2026: integração das fases 2B (UI) e 2C (transporte/extensão/E2E) confirmada no código. A UI consulta o serviço de metadados e valida chave/job/URL/prazo; o transporte trata redirecionamentos com as restrições documentadas no relatório 2C; a extensão filtra nomes temporários e mantém `.bin` legítimo. Validação atual: `cargo fmt --all -- --check`, `cargo test --offline --locked` (216 aprovados, 2 ignorados, 0 falhas), `cargo check --offline --locked --all-targets`, `node --check` em `capture.js` e `background.js`, e build Release isolado dos binários `fluxodm` e `fluxodm-fetch`: PASS. SHA-256 do `fluxodm.exe` de revisão: `BA3287D1DA35F098A4C5A812D7200EE31DB529BEFEDC5C8E46DA3DC6B46F983A`. Evidência detalhada das fases 2B/2C continua em `docs/testes/nomes-provisorios-bin-v013-fase2b-2026-12-19.md` e `...fase2c-2026-12-19.md`; esses relatórios foram originalmente gerados na cópia isolada, e a revisão de 20/12 confirmou a integração e revalidou o checkout oficial. A exceção TLS é exclusiva dos testes; nenhum certificado foi instalado nem a confiança do Windows alterada.
- Backup pré-integração: C:\Users\AndreLL\Documents\FluxoDM-backup-rev5-20261219-201936. Sem commit, push, tag ou publicação.


> **Estado atual:** início autorizado pelo usuário. Trabalhar em tarefas pequenas e de baixo risco enquanto houver disponibilidade; não criar alterações artificiais apenas para consumir cota. Priorizar qualidade, preservar o estado local e parar em um checkpoint limpo se a cota acabar.

## Base e segurança do trabalho

- Pasta oficial: C:\Users\AndreLL\Documents\FluxoDM-Chat.
- Branch de trabalho criada: work/ui-polish-0.1.3.
- Base: tag v0.1.2, commit 3666e9d. A branch anterior foi preservada.
- GitHub Release v0.1.2 conferido após publicação: não é draft, está marcado como pre-release e contém Setup, ZIP portátil e SHA256SUMS.txt.
- README.md foi sincronizado com origin/main e ajustado localmente para refletir o Release 0.1.2 já disponível; essa atualização local ainda não foi commitada nem enviada.
- Antes desta etapa já existiam alterações locais não relacionadas: docs/testes/cloud-win-help-v012.cs, quatro imagens avulsas e pastas de capturas. Foram preservadas; não adicionar, apagar ou sobrescrever automaticamente.
- Não fazer commit, push, tag, Release, atualização do instalador ou publicação sem autorização explícita.
- O índice Graphify consultado está no commit 21f294b, anterior à base local 3666e9d; usar apenas como orientação e confirmar sempre no checkout local.

## Versão 0.1.3 — primeira intervenção

- Cronograma completo: docs/CRONOGRAMA-0.1.3.md.
- Roadmap até 1.0.0: docs/ROADMAP-0.1.2-a-1.0.0.md.
- Relatório da primeira alteração: docs/testes/faixa-inferior-v013-2026-12-18.md.
- Item 03 (remover texto técnico do rodapé): já estava atendido na base 0.1.2; conferido em create_main().
- Item 04 (preservar faixa cinza inferior): implementado em src/ui.rs. Faixa vazia de 24 unidades lógicas, separador superior; claro #E8E8E8, escuro #303030. A lista principal reserva espaço acima dela.
- Validação: cargo fmt --check --all PASS; cargo test --offline PASS (127 aprovados, 2 ignorados, 0 falhas); build Release isolado PASS em target/ui-footer-v013; git diff --check PASS.
- Executável de teste: target/ui-footer-v013/release/fluxodm.exe. SHA-256 3043263DAE81DD580A9144EB3DE7996EC9E929F3BE8A7663DA1ECD7EA5BD5757.
- **Pendente:** conferência visual em tema claro/escuro, redimensionamento e DPI. Não marcar item 04 como concluído antes dessa validação.
- Categoria Geral/ISO implementada: árvore principal mantém Todos os downloads como raiz; Geral é a primeira categoria filha e primeira opção da janela de confirmação. Índices 0–6 preservados; Geral usa a raiz Downloads (sem subpasta); ISO classificado explicitamente como Geral. A seleção manual de categoria é respeitada e impede reclassificação automática. Chave general adicionada aos 39 catálogos (425 chaves cada). Relatório: docs/testes/categoria-geral-iso-v013-2026-12-18.md.
- Validação após a mudança: cargo fmt/check PASS; cargo test --offline PASS (93 testes do app: 91 aprovados/2 ignorados; 28 testes do host e 10 do fixture Torrent aprovados; 129 aprovados no total, zero falhas); build Release isolado PASS. Executável target/general-category-v013/release/fluxodm.exe; SHA-256 0A4F62AA715BFA10D58D7A3D21880803C2AD28E312872E7FA793A19D824E6201.
- **Pendente:** teste visual/funcional manual da categoria Geral, ISO e escolha manual de Geral para EXE. Não publicar nem substituir os pacotes 0.1.2.
- Auditoria adicional sem alteração de código: os diálogos de duplicidade e cancelamento usam ui_text()/ui_format(); 8 mensagens foram encontradas nos 39 catálogos. Relatório: docs/testes/auditoria-dialogos-localizados-v013-2026-12-18.md.
- Auditoria 08/09 concluída e implementada: Todos os downloads permanece como filtro virtual -1; Geral é a categoria real de índice 0, visível no combo e como primeira categoria filha; ISO é classificado em Geral. Os índices foram preservados. Relatório final: docs/testes/categoria-geral-iso-v013-2026-12-18.md.

## Próxima sequência recomendada

1. Conferir visualmente a faixa inferior com o usuário; ajustar somente se houver diferença.
2. Continuar pelos refinamentos visuais de baixo risco do cronograma (alinhamentos/dimensões e pequenos acabamentos), antes de mexer em bandeja, localização do servidor, classificação de arquivos ou controles de transferência.
   - Auditoria inicial encontrou possível corte dos botões GitHub/Apoio quando a janela fica abaixo de 1154 unidades lógicas (mínimo atual 970); não corrigido ainda por exigir decisão de comportamento responsivo. Relatório: docs/testes/auditoria-toolbar-min-width-v013-2026-12-18.md.
3. Para cada etapa: inspecionar, explicar risco, alterar em escopo pequeno, testar, registrar evidências e atualizar este HANDOFF.
4. No fim de cada sessão, registrar arquivos alterados, comandos/testes, resultados, hash do build e pendências. Não criar commit ou publicar sem autorização.

---
# FluxoDM 0.1.2 — Estado oficial (18/12/2026)

> **Organização Git pré-lançamento:** README atualizado para diferenciar 0.1.1 pública e candidata 0.1.2 com Brave. Staging seletivo de 89 arquivos (66 modificados, 21 adicionados, 2 históricos removidos com anuência), sem commit; `git diff --cached --check` PASS. Capturas (540), quatro imagens avulsas e alteração preexistente em `docs/testes/cloud-win-help-v012.cs` ficaram fora da seleção. Relatório `docs/testes/revisao-git-pre-release-2026-12-18.md`. **Ainda há revisão final antes de commit/push/tag/release.**

> **Revisão Git pré-lançamento (histórico):** realizada inspeção seletiva dos diffs, novos arquivos essenciais, capturas de teste e imagens da raiz. Relatório: `docs/testes/revisao-git-pre-release-2026-12-18.md`. Não há staging, commit ou publicação. Os dois HANDOFFs históricos removidos foram considerados dispensáveis pelo usuário, por já estarem substituídos por este HANDOFF oficial; referências corrigidas e versões anteriores recuperáveis no histórico Git. Suas exclusões podem entrar no futuro commit após revisão seletiva. Capturas não rastreadas e quatro imagens soltas permanecem fora da seleção proposta.

> **Atualização de fechamento (18/12/2026, mais recente):** os pacotes candidatos Setup/ZIP 0.1.2 foram **regenerados em `target/dpi-fix-v012/package`** sem desativar a política restritiva do PowerShell. `cargo fmt`, testes Rust (127 PASS / 2 ignorados), build Release, 39 catálogos × 424 textos, Node e comparação SHA-256 do ZIP (21 arquivos) PASS. Instalação/desinstalação isolada (AppId diferente, sem substituir instalação habitual) PASS, arquivos instalados idênticos por hash. O Inno Setup inicialmente falhou devido a LF antes do BOM no `.iss`; cabeçalho corrigido e compilação repetida PASS. Workflow **local** preparado para v0.1.2, sem acionamento. Hashes e limites em `docs/testes/ajuste-empacotador-brave-2026-12-18.md`. **Pendências:** revisão integral dos diffs e não rastreados, decisão sobre quatro imagens da raiz e aprovação do usuário para commit/push/tag/release. `dist/v012` intacto; Chrome/Edge fora do escopo E2E 0.1.2; sem 0.1.3.

> **Histórico anterior de 18/12/2026 (substituído pela atualização acima):** no Brave, passaram E2E dois links consecutivos (prompt ligado/desligado, dois hashes), fallback por host ausente (2/2) e cancelamento com aviso (2/2); a janela principal ficou oculta e o Registro foi restaurado/verificado. Evidências: `docs/testes/browser-captura-simultanea-2026-12-17.md` e logs isolados em `target`. Permanecem a revisão integral das respostas inválidas/crash/timeout do host, conferência visual de Excluir, revisão dos diffs e pacote final. Chrome/Edge ficam fora do escopo 0.1.2 por decisão do usuário e sem validação comprovada. Sem instalação, commit ou publicação.


## Base única de trabalho definida — 17/12/2026

- Árvore de fontes editável: `C:\Users\AndreLL\Documents\FluxoDM-Chat`. Todas as edições futuras devem ocorrer somente nela; o executável não é editável.
- Build canônico final refeito em 18/12/2026: `target\dpi-fix-v012\release\fluxodm.exe`, SHA-256 `D4A33D1EB718C5A6268473312D63ECD2FE340CDE84AB8C5D0026B081D41012F5`; host SHA-256 `1BCEAB67284D137863E5BAEB27051BCD77B7F979476C1652A3DD62855E831F8C`. Os hashes anteriores, inclusive `045302...` e `24C0D9C...`, são históricos. Pacotes finais: Setup SHA-256 `daffe450f7a3318d76f855d4456bf63893227ac44eab431ee9b6f1f38798dfe0`, ZIP SHA-256 `c46ffbd33208827284279a262611e4c121bf4323e30b694bfed2f28c857467ab`.
- Recompilar no mesmo alvo (`target\dpi-fix-v012`) após mudanças. O hash muda quando o conteúdo muda; registrar o hash de cada build junto da validação correspondente.
- `target\release-v011\release\fluxodm.exe` é somente referência histórica da 0.1.1. Não usar para validar a 0.1.2. Builds antigos permanecem preservados até a conclusão; nenhum foi apagado.
- Regressões conferidas nesta retomada, no mesmo alvo: `cargo fmt --check --all`; Rust (127 aprovados, 2 ignorados no conjunto padrão); fixtures torrent ignoradas executadas separadamente (2/2); 39 catálogos × 407 textos; testes Node da extensão e captura automática; `check-chat-review-final-v012.ps1` PASS (categorias, nomes `_2/_3`, conclusão/exclusão, pausa, retomada Range/SHA-256 e cancelamento); teste adicional do estado do botão Excluir PASS (desativado sem seleção, habilitado com seleção, desativado ao limpar seleção); `node --check` do roteiro Brave corrigido; `git diff --check`.
- A matriz browser atual segue pendente. Não alterar o Registro nem contornar o bloqueio do Remote Desktop Commander.

## Retomada restrita às quatro correções — concluída com escopo delimitado

Estado Git conferido em HEAD `25fd441`; checkpoints `f43c50f` e `781cf1f`, stash, capturas e backup externo `FluxoDM-Chat-Backup-20261216-2252` preservados. O HEAD citado nas notas históricas abaixo não representa mais o estado atual.

Nome/extensão, EXE em Programas, captura sem restaurar a principal e repetidos `_2`/`_3` foram verificados com testes funcionais. Corrigida uma falha residual de categoria quando o nome real `.exe` contradiz a extensão `.zip` da URL final. Única mudança de produção desta rodada: três linhas em `src/ui.rs`. Não alterar DPI nesta etapa.

Evidências, limites e executável isolado: `docs/testes/four-fixes-v012.md`. Rust: 116 PASS, 2 ignorados; GUI e host reais PASS; regressões Node e observação em Brave/Chrome/Edge PASS. A matriz E2E completa dos navegadores não foi repetida. Pacotes e instalação habitual não atualizados; sem commit/push/tag/release. Outras pendências abaixo permanecem com seu estado anterior.

Pasta única autorizada: C:\Users\AndreLL\Documents\FluxoDM-Chat. Branch work/portable-browser-0.1.2; HEAD d2b80b5; origin https://github.com/AndreLLuz/FluxoDM.git. Existem alterações locais não publicadas; conferir git status e diffs antes de editar. Work e OpenCode antigos foram removidos manualmente pelo usuário; em Documentos só foi encontrada a pasta FluxoDM-Chat.

**Continuação obrigatória:** ler PENDENCIAS-0.1.2.md e executar a primeira tarefa pendente em etapas pequenas. Não publicar, criar tag/release, iniciar 0.1.3 ou alterar instalação habitual. Preservar trabalho local.

## Evidências e estado
- Revisão Cloud anterior: 111 testes Rust aprovados, 2 ignorados; Brave E2E 24/24 e simultâneos 15/15. Chrome/Edge captura/mídia/setup, não matriz E2E integral.
- Retorno Codex: ComboBoxes DarkMode_CFD no escuro, Explorer no claro; build release e GUI PASS, capturas OK a 225%; cargo test não repetido após mudanças.
- Executável de teste: target/release-v012/release/fluxodm.exe. Hash registrado pelo Codex: 5A67CA4B4E3C4910FA23A7BDAC275B8B014031B3A21F7CEBA40B524DEA75C72D. Pacotes dist/v012 anteriores às últimas mudanças; regenerar no fechamento.
- Teste GUI anterior cobre nomes/destinos, exclusão, pausa/retomada/cancelamento e faixa técnica; ISO ainda esperado na raiz pelo teste, reconciliar com Geral.
- Acentuação pt-BR e validação dos 39 catálogos concluídas (20 valores corrigidos, Sim/Não adicionados, cancelled reutilizada; conferência Git independente PASS). Próxima etapa 05 DPI; revisão chinesa 04.1 adiada. Outras escalas, telas menores, bandeja múltipla e regressão final pendentes.
- Etapa 05 em andamento (16/12/2026): criados `docs/testes/check-dpi-v012.ps1` e o relatório `docs/testes/dpi-v012.md`; build isolado em `target/dpi-v012/release/fluxodm.exe` (14.433.792 bytes, SHA-256 `7A2961945CD9BAE6AD9BCAC8CCA80A335A5A7195C121BDFB92B730A4055ED644`), sem alterar o executável anterior. Linha de base 3840x2160 a 225% (216 DPI, área útil 3840x2052): 14 janelas medidas e capturadas em `docs/testes/capturas-dpi-v012`, todas dentro da área útil, 0 controles fora/zerados/truncados; 85% das secundárias preservado. Nenhum defeito comprovado nesse cenário. 100/125/150%, resoluções menores e troca dinâmica entre monitores ainda não testadas; etapa 05 segue desmarcada e aguarda autorização do usuário para a troca supervisionada de escala.
- Etapa 05 — testes de resolução (16/12/2026): adicionados `docs/testes/display-mode-v012.ps1`, `guard-display-v012.ps1`, `restore-display-v012.ps1` e `check-dpi-resolutions-v012.ps1`. Original registrado em `target/dpi-v012/display-original.json` (3840x2160@60Hz, 225%/216 DPI); guard independente por batimento/prazo e restauração manual preservados; estado final restaurado e conferido (`3840x2160@60Hz`, 225%, `AppliedDPI` 216, `DpiValue=5`). Windows alterou a escala automaticamente ao trocar de resolução (150% em 2560x1440; 100% em 1920x1080); em 2560x1440 a escala foi reaplicada para 225% via API de exibição. Resultado 2560x1440@100Hz a 225% (`target/dpi-v012/2560x1440/inspect.txt`, 14 capturas em `docs/testes/capturas-dpi-v012/2560x1440`): 5 janelas com problema comprovado — Principal (limitada pelo tamanho máximo da tela para cliente 2564x1349; moldura 170 px além à direita e 120 px além da tela; botão `Apoie` 32 px fora da cliente), Agendador (153 px abaixo da área útil/45 px fora da tela), Ajuda (173/65 px), Progresso com detalhes (153/45 px) e Apoio (38 px sob a barra de tarefas). Em 1920x1080@60Hz, 225% não é suportado pelo Windows nesta máquina (faixa 100–175%); executado cenário suplementar a 100% (`docs/testes/capturas-dpi-v012/1920x1080-dpi100`): todas as janelas couberam, mas o medidor apontou texto possivelmente truncado em 18 controles de 11 janelas, com corte visual confirmado em Ajuda. Nenhum código-fonte alterado; detalhes em `docs/testes/dpi-v012.md`. Em seguida, matriz ampliada concluída (ver próximo item).
- Etapa 05 — matriz ampliada (16/12/2026): executada sem alterar código-fonte com `docs/testes/check-dpi-matrix-v012.ps1` (6 resoluções × escalas 100–225% + 11 combinações de frequência; 33 execuções PASS, 462 capturas em `docs/testes/capturas-dpi-v012/matrix`, brutos em `target/dpi-v012/matrix`, resumo em `target/dpi-v012/matrix-analysis.txt`). Limitações registradas como `WINDOWS_UNSUPPORTED`: 1280x720 só 100%; 1366x768 100–125%; 1600x900 100–150%; 1920x1080 100–175%; 2560x1440 100–225%; 3840x2160 oferece 100–350% (testado até 225%). **3840x2160** passou em 100/125/150/175/200/225% e em 120/144 Hz; **2560x1440** ficou limpo até 150%, com Principal fora da área útil em 175/200% e 5 janelas fora em 225% (Principal com `Apoie` cortado, Agendador, Ajuda, Progresso detalhes, Apoio); **1920x1080** com Principal em 125%, 4 janelas em 150% e 6 janelas + `Apoie` cortado em 175%; **1600x900** com Principal em 100%, 4 janelas em 125% e 6 janelas + `GitHub`/`Apoie` e rodapé do Progresso detalhes fora da cliente em 150%; **1366x768** com Principal/Ajuda em 100% e 6 janelas + `Apoie` em 125%; **1280x720** com 4 janelas fora em 100%. Em 100% o detector sinalizou 18 controles em 11 janelas em todas as resoluções; a revisão visual confirmou corte real apenas em Ajuda (botões superiores e árvore lateral). Em 125%, 3 sinalizações não confirmadas visualmente; em 150–225%, nenhuma. Frequências extras (120/144 Hz etc.) reproduziram as mesmas medidas da frequência base; 2560x1440@120 Hz resultou em 119 Hz (`REFRESH_MODE_FAIL`), com 119 Hz testado PASS. Restauração final confirmada em 3840x2160@60Hz, 225%/216 DPI. Multi-monitor e Windows 10 não testáveis neste ambiente. Nenhum código-fonte alterado; aguardando decisão do usuário antes de propor correções.
- Quatro imagens soltas preservadas, destino a decidir com usuário.

## Referências atuais e histórico
- `HANDOFF.md` — referência oficial e autoritativa para continuar o projeto.
- `PENDENCIAS-0.1.2.md` — checklist atual.
- `docs/CORRECOES-CLOUD-0.1.2.md` e `docs/testes/cloud-v012.md` — auditoria e evidências históricas ainda disponíveis.
- `docs/HANDOFF-historico.md` — histórico consolidado anterior.
- `HANDOFF-RETORNO-CODEX.md` e `docs/HANDOFF-cloud-2026-12-16.md` foram substituídos pelo HANDOFF oficial, não são necessários no estado atual e permanecem recuperáveis no histórico Git anterior à exclusão. Não restaurá-los nem usá-los como instrução vigente.

## Retomada de auditoria — 17/12/2026
- Download completo (Abrir/Abrir com/Abrir pasta/Fechar) e exclusão (cancelar, somente lista, lista + disco, lista vazia) passaram em perfis isolados. Evidências e ressalva do harness remoto: docs/testes/auditoria-retomada-chat06-2026-12-17.md.
- Regressão Rust: fmt PASS; cargo test PASS (125 aprovados, 2 ignorados, 0 falhas); catálogos PASS (39 × 407 strings); extensão Node PASS; diff --check PASS; build Release isolado PASS com avisos de código não utilizado.
- Torrent GUI: teste parcial bloqueado porque o magnet de fixture aponta para tracker local 127.0.0.1:61395 sem serviço escutando. Não tratar como falha do motor nem como aprovação; repetir com tracker/seeder controlados ativos.
- Nenhuma alteração de produção, commit, push, tag, release ou atualização de pacotes nesta retomada. Próxima prioridade: reparar/validar fixture torrent e continuar a matriz E2E/portátil/instalador.


## Torrent/Magnet — 17/12/2026 (após a auditoria)
- Bloqueio da fixture resolvido. Teste GUI torrent + magnet PASS em loopback com target/debug recompilado (SHA-256 D0136329...). Relatório: docs/testes/torrent-magnet-chat07-2026-12-17.md.
- Script antigo esperava a MessageBox de exclusão; corrigido apenas na cópia docs/testes/check-torrent-gui-chat07.ps1.
- 2 testes Rust de torrent antes ignorados: PASS. Pendentes: internet real e confirmação visual do botão Excluir pelo André. Item 18 continua aberto. Sem alteração de produção, commit ou publicação.


## Estado consolidado após correções DPI — 17/12/2026
Leia `docs/testes/fechamento-v012-2026-12-17.md` para o resumo completo. A etapa 05 de DPI foi concluída no escopo testável (22 combinações suportadas passaram); Windows 10 e vários monitores não puderam ser testados. Regressões de Rust, Node, GUI, torrent local e ZIP portátil passaram. Os pacotes candidatos estão apenas em `target/dpi-fix-v012/package`, o instalador não foi instalado e `dist/v012` não foi alterado.

A versão 0.1.2 ainda não está liberada para a 0.1.3: a última rodada E2E do Brave ficou inconclusiva nos dois downloads simultâneos com “Perguntar onde salvar” desligado; o cancelamento falhou no harness desatualizado por não responder à janela “Cancelando um download”. Chrome/Edge ainda precisam da matriz integral atual. O Remote Desktop Commander bloqueou o acesso ao Registro; não contorne por outro caminho. O estado funcional do botão Excluir foi validado; não houve captura visual manual.

Sem staging, commit, instalação, push, tag, release ou alteração em `dist/v012`. Preserve o estado local, stash, backup externo e as quatro imagens da raiz. HEAD permanece `25fd441` na branch `work/portable-browser-0.1.2`.


## Regressão Brave — atualização de 17/12/2026

O smoke E2E de `docs/testes/check-browser-e2e-v012.cjs` passou em cópia temporária, usando a extensão da árvore-fonte e saída isolada em `target`: handshake do host, observação sem interromper o download do Brave, filtragem de URL com query privada e envio de fixture ao FluxoDM com hash conferido (exit 0). Sem alteração do Registro ou da instalação. A matriz ampliada de preferências de salvar, fallback e cancelamento continua pendente; veja `docs/testes/browser-captura-simultanea-2026-12-17.md`.


## Regressão E2E Brave — resultado mais recente

- Falhas simuladas do Native Messaging e fallback do navegador: 8/8 PASS; cancelamento com aviso: 2/2 PASS.
- Registro temporário restaurado e conferido nas duas chaves ao fim dos testes; valor original canônico preservado.
- Downloads simultâneos continuam inconclusivos: o roteiro legado passou sem prompt e falhou com prompt ao esperar um diálogo “Salvar como” que não é a expectativa da captura múltipla atual. Atualizar o auxiliar para enumerar e aceitar as duas confirmações por URL e comparar hashes antes de marcar a integração E2E como concluída.
- Sem mudanças de produção, instalação, commit ou publicação nesta validação. Relatório: `docs/testes/browser-captura-simultanea-2026-12-17.md`.


## Reteste E2E de capturas paralelas — resultado bloqueador

O roteiro temporário passou a contar janelas de confirmação por URL. Em repetições com ambos os modos de “Perguntar onde salvar”, só uma confirmação apareceu; o segundo item foi concluído pelo Brave ou não chegou como segundo download no perfil de teste. A URL capturada alternou nas repetições. Isso confirma que a integração múltipla ainda não está demonstrada e corresponde ao sintoma manual relatado pelo usuário.

Foram tentadas duas alterações pequenas na extensão para eliminar a corrida, mas não passaram e foram revertidas. O código de produção ficou no estado anterior. Registro restaurado/verificado; artefatos temporários removidos; checks de sintaxe da extensão e diff passaram. **Status histórico substituído:** a regressão E2E de 17/12/2026 confirmou duas capturas com hashes em ambos os modos de salvar; ver a atualização final do relatório abaixo.

## E2E Brave — dois links consecutivos aprovado (17/12/2026)

O roteiro atualizado passou com “Perguntar onde salvar” ligado e desligado. Em cada modo, dois cliques reais em links únicos produziram duas confirmações independentes no FluxoDM e ambos os arquivos tiveram SHA-256 validado. Resultado e hashes: `docs/testes/browser-captura-simultanea-2026-12-17.md`. Os resultados inconclusivos anteriores foram causados por problemas no harness (codificação da busca do título e URLs duplicadas) e permanecem como histórico. A regressão de fallback/cancelamento passou depois em 18/12/2026: host ausente 2/2 e cancelamento com aviso 2/2. Permanecem a revisão integral de respostas inválidas/crash/timeout do host, decisão Chrome/Edge, conferência visual de Excluir, revisão final e pacotes. Sem edição de produção, Registro, instalação, commit ou publicação nesta rodada.
\n\n## Fechamento adicional — 18/12/2026

- Matriz do host no Brave concluída: resposta inválida, host encerrado e timeout, com preferência de salvar ligada/desligada: 6/6 PASS. Fallback do navegador validado; restauração do Registro confirmada. Logs em `target/host-failure-v012-20261218-0105/e2e`; perfis/binários auxiliares temporários foram removidos, logs e relatório permanecem.
- Estado visual do Excluir sem seleção: botão observado desativado; não há captura guardada por conter downloads pessoais. Teste funcional anterior também cobre estados sem/com seleção.
- Regressões de formatação, Rust (127 PASS/2 ignorados), extensão/captura/fallback, idiomas (39 × 407) e diff check passaram.
- Candidatos ZIP e Setup foram gerados/conferidos em `target/dpi-fix-v012/package`; hashes e detalhes em `SHA256SUMS.txt` e relatório E2E. App SHA-256 `24C0D9C75EF69A4258B47FA28027CD05A50DAB6D9F18EABC123FCB7D4A200D4A`; host `1BCEAB67284D137863E5BAEB27051BCD77B7F979476C1652A3DD62855E831F8C`. ZIP/instalador ainda não foram instalados nem publicados; `dist/v012` intocado.
- Chrome/Edge excluídos conforme decisão do usuário. Staging Git vazio; nenhuma alteração foi commitada ou enviada. Quatro imagens soltas continuam preservadas.
- Atenção ao Defender: a automação de captura de janela foi bloqueada/removida. Não restaurar, permitir nem criar exceção para ela.
- Estado de fechamento: validação técnica desta rodada concluída; antes de chamar a versão de pronta para distribuição, revisar os diffs integrais e decidir se as imagens soltas entram no pacote/repositório; instalar o candidato é uma validação separada ainda não executada.

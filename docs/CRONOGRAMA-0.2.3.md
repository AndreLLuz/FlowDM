# Cronograma de refatoração 0.2.3

Objetivo: organizar internamente o FlowDM — gerenciador de downloads, antes de iniciar novas funcionalidades. A referência pública é a prévia experimental 0.2.2 para Windows 10 e 11 (x64).

| Nº | Trabalho | Risco | Situação |
| -- | --- | --- | --- |
| 01 | Registrar a base de referência da 0.2.2, testes e estado do Git | Baixo | 🟢 Concluído |
| 02 | Mapear responsabilidades e dependências entre módulos | Baixo | 🟢 Concluído |
| 03 | Padronizar a formatação do código Rust | Baixo | 🟢 Concluído |
| 04 | Dividir `ui.rs` por responsabilidade | Médio | 🟢 Concluído |
| 05 | Organizar janelas, diálogos, temas, DPI e controles compartilhados | Médio | 🟢 Concluído |
| 06 | Organizar filas e persistência | Alto | 🟢 Concluído |
| 07 | Organizar metadados HTTP e segurança de rede | Alto | 🟢 Concluído |
| 08 | Organizar o motor de downloads HTTP/HTTPS | Alto | 🟢 Concluído |
| 09 | Organizar o motor e a interface Torrent/Magnet | Alto | 🟢 Concluído |
| 10 | Revisar extensões e Native Messaging | Médio | 🟢 Concluído |
| 11 | Organizar scripts, empacotamento e testes automatizados | Médio | 🟢 Concluído |
| 12 | Identificar código duplicado e comprovadamente inutilizado | Médio | 🟢 Concluído |
| 13 | Revisar documentação técnica e descrever a arquitetura | Baixo | 🟢 Concluído |
| 14 | Regressão completa e validação de atualização na VM | Alto | 🟢 Concluído |

## Regras e critérios de aceitação

- Executar um item de cada vez e apresentar o diff, resultados e riscos antes da aprovação e do commit seletivo. Push e publicação dependem de autorização.
- Preservar os arquivos locais preexistentes, pacotes históricos, identificadores internos, interfaces externas, formatos persistidos, histórico, configurações e downloads parciais.
- Manter dependências e funcionalidades da 0.2.2 durante a refatoração. Quando faltar cobertura para um comportamento relevante, registrar um teste de caracterização antes de alterar sua implementação.
- Usar a suíte completa como referência e repetir as verificações pertinentes em cada etapa, incluindo compilação Release. Nos itens de maior risco, repetir também a suíte completa. No fechamento, repetir toda a matriz e validar atualização sobre 0.2.2 na VM com o usuário.
- Comparar resultados, dados e SHA-256 dos arquivos transferidos, comportamento das filas, limites, retomada, erros, segurança e fluxo de captura. Diferenças de hash do executável recompilado são esperadas e não substituem a comparação funcional.
- Para interface, preservar controles, textos, mensagens, IDs e comportamento Win32; validar temas, DPI e redimensionamento na avaliação manual pelo usuário. Para persistência, testar leitura e retomada de dados antigos. Para extensões, preservar contratos de mensagens, permissões e IDs.
- Registrar limitações e avisos preexistentes, investigar regressões e interromper a etapa antes de commit se aparecer uma divergência funcional não explicada. Avisar o responsável antes de encerrar qualquer processo.

## Item 01 — base de referência (29/12/2026)

### Estado da árvore e dos artefatos

- Pasta oficial: `C:\Users\AndreLL\Documents\FluxoDM-Chat`. Branch `work/estabilizacao-0.2.2`, HEAD `82846e08ca432d1c5749032e1ab95b137f06dee7`, alinhado a `origin/main`. A tag `v0.2.2` aponta para `3f8ec66bb4a4e84d1d1e9054177f528d710e74cc`. Entre a tag e HEAD existem apenas alterações de documentação.
- `Cargo.toml` permanece em 0.2.2. Rust/Cargo 1.100.1 e Node v24.23.0.
- Alterações locais anteriores: `docs/ROADMAP-0.1.2-a-1.0.0.md`, `docs/testes/cloud-win-help-v012.cs`, além dos estados modificados reportados pelo Git em `src/http_base64.rs` e `src/server_location.rs` (sem diff textual; índice LF e cópia CRLF). Arquivos não rastreados anteriores, incluindo AGENTS.md, imagens, capturas, relatórios e scripts auxiliares, permanecem locais. Índice Git vazio antes do item.
- Executável oficial existente `target/release/fluxodm.exe`, versão 0.2.2, 33.110.528 bytes, SHA-256 `CA25301C0004A7A8A838F76FC8F3F751C18B9EA31EC6F427866360CC45EC332D`.
- Host existente `target/release/fluxodm-native-host.exe`, versão 0.2.2, SHA-256 `D0A1F8C9559FF2097B142732B12D329D683FACD665025E740D33875F76A59FA8`. Os hashes identificam os binários locais de referência; não são hashes dos pacotes da release.

### Validação executada

| Comando ou verificação | Resultado |
| --- | --- |
| `cargo test --offline --locked` | PASS — 512 aprovados (392 app + 84 fetch + 36 host), 0 falhas, 0 ignorados |
| `node --test tests/browser-extension-context-menu.test.cjs tests/browser-extension-panel.test.cjs tests/firefox-extension.test.cjs` | PASS — 13 aprovados, 0 falhas |
| `node scripts/test-browser-capture-rules.cjs` | PASS — regras e exceções |
| `node scripts/test-browser-download-races.cjs` | PASS — concorrência, URLs assinadas e captura |
| `node scripts/test-firefox-host.cjs` | PASS — host Release existente, protocolo e lista de IDs permitidos |
| `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-browser-registration.ps1` | PASS — 68 verificações de registro e testes da integração |
| `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-installer-store-v019.ps1` | PASS — 68 verificações de registro (mesma suíte), compilação do helper e verificações estáticas dos instaladores históricos 0.1.9/0.2.0 |
| `node scripts/check-locales.cjs` | PASS — 39 catálogos, 677 chaves cada, parâmetros, atalhos e referências de interface |
| `cargo fmt --all -- --check` | Diferenças preexistentes em 17 arquivos; código não formatado nesta etapa |

Os testes Rust e as verificações automatizadas complementares foram executados fora do sandbox. A formatação foi somente conferida. A compilação de testes emitiu avisos preexistentes (imports, funções e campos sem uso e variável mutável desnecessária); serão avaliados no escopo apropriado. Nenhuma correção de código foi aplicada.

O item 01 registra o resultado da base local. A aprovação manual de atualização da 0.2.1 para 0.2.2 e os resultados históricos da publicação constam em [CRONOGRAMA-0.2.2.md](CRONOGRAMA-0.2.2.md) e [release-v0.2.2.md](release-v0.2.2.md). Nenhuma nova instalação, avaliação manual da interface ou recompilação Release foi necessária para registrar a base neste item. A atualização para a futura 0.2.3 será validada no item 14.

Próximo item após aprovação: mapear responsabilidades e dependências entre módulos, especialmente `ui.rs` e `http_metadata.rs`, antes de iniciar movimentações de código.

## Item 02 — mapa de responsabilidades e dependências

Inventário das entradas e módulos Rust, relações com os binários auxiliares, fronteiras de `ui.rs` e `http_metadata.rs`, extensões e empacotamento documentado em [ARQUITETURA-0.2.2-REFATORACAO.md](ARQUITETURA-0.2.2-REFATORACAO.md). A análise estática identificou a composição por `include!` e `#[path]`, dependências compartilhadas e pontos de validação para os itens seguintes. Nenhuma alteração de código ou de comportamento foi realizada. Próximo item após aprovação: padronização da formatação Rust (03).

## Item 03 — formatação Rust

- `cargo fmt --all` normalizou os 17 arquivos apontados na base do item 01. `cargo fmt --all -- --check` passou. O escopo segue os módulos descobertos pelo Cargo/Rustfmt; arquivos de inclusão textual que o Cargo fmt não percorre permanecem como estavam para os itens de organização correspondentes.
- Conferência independente: exportação de `HEAD` (`840685f`) em diretório exclusivo de `target`, seguida do mesmo `cargo fmt --all`. Os 46 arquivos Rust sob `src/` e `build.rs` da árvore de trabalho coincidem com a saída do formatador na cópia, após normalização de CRLF/LF. Assim, o diff Rust corresponde ao resultado reproduzível do formatador, inclusive a ordenação de imports, módulos e pontuação que ele aplica. Os dois arquivos com CRLF local preexistente mantiveram CRLF. Nenhuma mudança de lógica foi aplicada manualmente.
- Suíte completa fora do sandbox: `cargo test --offline --locked` passou (512 testes, 392 + 84 + 36; zero falhas/ignorados). Também passaram os 13 testes Node, regras e concorrência de captura, host Firefox com o novo binário Release, helper/registro (68 verificações), testes estáticos de instalador e os 39 catálogos com 677 chaves cada.
- Build Release fora do sandbox: `cargo build --offline --locked --release --bin fluxodm --bin fluxodm-native-host` passou, com os avisos de código sem uso preexistentes. A versão dos binários continua 0.2.2 neste ciclo de refatoração.
- `target/release/fluxodm.exe` — SHA-256 `56C6C4DE7E7C989A0C1B4133C61F6AAFDB6C6BCAB73EE61B0E88E816AC491DA2`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `1D2B4ED131AE27153D8FBDF9035A199C409447E65D31335B1B78B938A4CF4D40`.
- Sem validação manual da interface nesta etapa. Os resultados automatizados coincidem com a base do item 01. Próximo item após aprovação: dividir `ui.rs` por responsabilidade (04).

## Item 04 — divisão física de `ui.rs`

O arquivo principal passou de 13.059 para 1.505 linhas físicas (redução aproximada de 88,5%). Foram extraídos 23 arquivos de responsabilidade definida, incluídos por `include!` no mesmo módulo Rust, seguindo a arquitetura já existente. `App`, `APP`, `proc`, `run`, FFI compartilhada e o ciclo de vida continuam em `ui.rs`. As extrações mantêm os corpos de funções, declarações, testes, IDs, caminhos de recursos, ordem e escopo originais. A futura organização interna dos controles, da persistência e do motor HTTP fica nos respectivos itens.

| Área | Novos arquivos |
| --- | --- |
| Categorias e tabela | `ui_categories.rs`, `ui_column_sort.rs`, `ui_columns.rs`, `ui_main_list.rs` |
| Controles, bandeja e menus | `ui_controls.rs`, `ui_tray.rs`, `ui_main_menu.rs` |
| Propriedades, progresso e confirmação | `ui_properties.rs`, `ui_progress.rs`, `ui_download_dialogs.rs`, `ui_confirmation_metadata.rs` |
| Configuração | `ui_options_browser.rs`, `ui_options_storage.rs`, `ui_options_transfer.rs`, `ui_options_window.rs` |
| Apresentação e diálogos auxiliares | `ui_drawing.rs`, `ui_find_speed.rs`, `ui_paint.rs`, `ui_subclasses.rs`, `ui_localized_dialogs.rs` |
| Ações e coordenação HTTP | `ui_main_actions.rs`, `ui_commands.rs`, `ui_http_jobs.rs` |

- Conferência estrutural: a concatenação de cada fragmento em sua posição original reproduziu exatamente o conteúdo anterior antes da gravação de `ui.rs`. Uma segunda verificação independente expandiu os 23 novos `include!` e comparou o resultado ao `ui.rs` de `HEAD` (`1018255`), com igualdade de conteúdo após normalizar LF/CRLF e a quebra final de linha. Os caminhos/linhas dos diagnósticos Rust mudam com a divisão.
- `scripts/test-browser-capture-rules.cjs` foi ajustado para ler `ui.rs`, `ui_commands.rs` e `ui_options_window.rs` de forma conjunta; as asserções foram mantidas. `scripts/check-locales.cjs` já descobre os novos `ui*.rs` na mesma pasta. O verificador histórico específico da 0.1.4 `scripts/check-item11-metadata.cjs` permanece histórico, fora da suíte 0.2.2.
- `cargo fmt --all -- --check` passou. Suíte fora do sandbox: `cargo test --offline --locked` com 512 aprovados (392 + 84 + 36), zero falhas/ignorados. Os 13 testes Node, regras de captura, concorrência, host real Firefox após o build, helper/registro (68 verificações), testes estáticos do instalador e 39 catálogos × 677 chaves também passaram.
- Build fora do sandbox `cargo build --offline --locked --release --bin fluxodm --bin fluxodm-native-host` passou, com avisos de código sem uso preexistentes. Binários continuam identificados como 0.2.2.
- `target/release/fluxodm.exe` — SHA-256 `D6070C34F2AA4A40A930840AAEFDBA18346D44D468B6711D5034864BBD5DB5D1`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `1D2B4ED131AE27153D8FBDF9035A199C409447E65D31335B1B78B938A4CF4D40` (mesmo hash do item 03).
- Validação manual da interface fica com o responsável: abrir a build, conferir a lista e colunas, menu de contexto, opções, confirmação, progresso, bandeja e Torrent/Magnet. Próximo item após aprovação: 05 — controles compartilhados, janelas, temas e DPI.

## Item 05 — organização dos componentes compartilhados da interface

Após a divisão do item 04, os componentes transversais foram agrupados por responsabilidade, mantendo o mesmo módulo Rust e as mesmas entradas por `include!`. `ui_controls.rs` passou de 928 para 117 linhas físicas e `ui.rs` de 1.505 para 1.361. A criação e mutação de `App`, o dispatcher `proc` e a sequência de `run` permanecem no núcleo.

| Arquivo novo | Responsabilidade |
| --- | --- |
| `ui_bidi.rs` | Direção do texto e manutenção do layout físico LTR |
| `ui_dpi.rs` | Escala, área de trabalho, posicionamento, dimensionamento e reação à mudança de DPI |
| `ui_fonts.rs` | Fontes, pesos, preferências, aplicação e seletor de fonte |
| `ui_tooltips.rs` | Tooltips da barra, inclusive controles desabilitados |
| `ui_theme.rs` | Paleta, brushes, aplicação do tema e atualização das janelas |
| `ui_windows.rs` | Criação, apresentação, foco e fechamento de janelas |
| `ui_native_dialogs.rs` | Declarações FFI dos seletores nativos e seletor compartilhado de pastas |
| `ui_menu_style.rs` | Construção de menus e desenho de itens, com destaque e tema |
| `ui_completion_dialog.rs` | Diálogo de download completo |

`ui_controls.rs` reúne criação, leitura, escrita, habilitação e visibilidade de controles. A apresentação de estado da tarefa foi reunida em `ui_main_list.rs`. Os arquivos de bandeja, opções de armazenamento, subclassing e diálogos de download passaram a usar as mesmas funções compartilhadas em suas novas localizações. Não houve unificação de funções de seleção de arquivos com contratos diferentes.

- Conferência estrutural em relação a `9c11994`: os 22 blocos deslocados foram copiados integralmente e todas as demais linhas dos sete arquivos modificados foram preservadas. Comparação independente entre o commit anterior e os 16 arquivos da etapa confirmou as 4.823 linhas não vazias, inclusive comentários, com a exclusão apenas das nove novas diretivas `include!` e das mudanças de separadores de linhas. A ordem de declarações por arquivo mudou, mantendo a sequência de chamadas e lógica. `cargo fmt --all -- --check` e `git diff --check` passaram.
- Suíte completa fora do sandbox: `cargo test --offline --locked --quiet` passou (512 aprovados, 392 + 84 + 36; zero falhas/ignorados). Também passaram os 13 testes Node, regras e concorrência de captura, host real Firefox, helper/registro (68 verificações), verificações estáticas de instalador e 39 catálogos com 677 chaves cada.
- Build Release fora do sandbox: `cargo build --offline --locked --release --bin fluxodm --bin fluxodm-native-host` passou, com os avisos preexistentes. A versão de referência permanece 0.2.2 durante a refatoração.
- `target/release/fluxodm.exe` — SHA-256 `95F46E2E5752953DABCFBEE8D5CE8F4D9959646B4F80C322399F2509CD046BBD`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `1D2B4ED131AE27153D8FBDF9035A199C409447E65D31335B1B78B938A4CF4D40` (mesmo hash do item 04).
- Validação visual manual pelo responsável: conferir temas claro/escuro, fontes, tooltips, menus, janela principal e diálogos de confirmação/progresso/conclusão, selecionar pastas e redimensionar janelas na escala habitual; se houver outro DPI/monitor disponível, conferir também o redimensionamento ao mover a janela. Nenhuma avaliação visual automatizada em perfil real ou mudança de escala do sistema foi feita. Próximo item após aprovação: filas e persistência (06).

## Item 06 — filas e persistência

Foram separados 15 arquivos por responsabilidade, mantendo os módulos, as entradas públicas, os tipos e os testes no mesmo escopo Rust. Os cinco arquivos principais agora concentram modelo, coordenação e operações de nível superior, com inclusão explícita dos demais componentes.

| Arquivo principal | Linhas antes / depois | Novos arquivos |
| --- | --- | --- |
| `queues.rs` | 1.275 / 418 | `queues_persistence.rs`, `queues_schedule.rs`, `queues_tests.rs` |
| `ui_queues.rs` | 886 / 635 | `ui_queue_persistence.rs`, `ui_queue_dispatch.rs` |
| `ui_persistence.rs` | 1.480 / 114 | `ui_single_instance.rs`, `ui_catalog_codec.rs`, `ui_catalog_file.rs`, `ui_catalog_restore.rs`, `ui_catalog_tests.rs` |
| `transport_persistence.rs` | 388 / 73 | `transport_recovery_validation.rs`, `transport_recovery_codec.rs`, `transport_recovery_state.rs` |
| `torrent_registry.rs` | 519 / 83 | `torrent_registry_codec.rs`, `torrent_registry_tests.rs` |

### Compatibilidade persistida

| Dados | Contrato preservado |
| --- | --- |
| Filas | `queues-v1.dat`, magic `FLUXQ006`, versão escrita 2, leitor aceita versões 1 e 2. |
| Catálogo HTTP | `downloads-v1.dat`, magic `FLUXCA05`, versão escrita 8, leitor aceita versões 1 a 8. |
| Descritor HTTP de recuperação | Magic `FLUXRS05`, versão escrita 2, leitor aceita versões 1 e 2. Fingerprints, intervalos e validadores preservados. |
| Registro Torrent | `torrents-v1.dat`, magic `FLUXTO09`, formato JSON e checksum com campos opcionais antigos e padrões preservados. |

- Conferência estrutural independente: ao expandir os 15 novos `include!`, os cinco arquivos originais são reproduzidos integralmente conforme o commit `c81dad2`, com ordem e conteúdo iguais após normalização LF/CRLF e quebra final. Não foram feitas mudanças nos algoritmos, formatos, versões, arquivos temporários, política de substituição de arquivos, ordem/limites das filas ou decisões de recuperação. Os testes foram movidos junto com sua responsabilidade, mantendo os nomes e asserções.
- Evidência de compatibilidade na suíte: `reads_v1_queue_plan_and_preserves_assignments`; leitura/migração dos catálogos v1–v6, catálogo v7 com 32 segmentos e roundtrip da versão atual; retomada exata de catálogo legado com 20 segmentos, leitura de parciais e preservação diante de corrupção; motivos legados de pausa, endereço renovado e registros Torrent legados com valores padrão de hash, pausa e peers. Os testes de limites, prioridade, promoção, agendamento, quotas e filas HTTP/Torrent também continuam ativos.
- `cargo fmt --all -- --check` e `git diff --check` passaram. Suíte completa fora do sandbox: `cargo test --offline --locked --quiet`, 512 aprovados (392 + 84 + 36), zero falhas/ignorados. Os 13 testes Node, verificações de regras e concorrência, host real Firefox, helper/registro (68 verificações), verificações estáticas do instalador e 39 catálogos com 677 chaves cada também passaram.
- Build Release fora do sandbox: `cargo build --offline --locked --release --bin fluxodm --bin fluxodm-native-host` passou, com avisos preexistentes. A versão permanece 0.2.2 nesta fase.
- `target/release/fluxodm.exe` — SHA-256 `35CA3762B1EE144AEA55A47B23BE2E3B6602E6BB3AF032C140AEDD231B546C91`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `1D2B4ED131AE27153D8FBDF9035A199C409447E65D31335B1B78B938A4CF4D40`.
- Teste manual pelo responsável: abrir a build com o histórico existente, conferir fila, ordem, limites e tarefas pausadas; em dados de teste, pausar um download, fechar normalmente e reabrir para conferir progresso e retomada. A atualização completa em VM permanece no item 14. Nenhum perfil habitual foi aberto para testar esta etapa. Próximo item após aprovação: metadados HTTP e segurança de rede (07).

## Item 07 — metadados HTTP e segurança de rede

Foram extraídos 22 arquivos mantendo o mesmo escopo Rust, a ordem das declarações, os contratos públicos e todos os corpos das funções de produção. Os três módulos principais mantêm suas entradas, tipos e composição explícita.

| Arquivo principal | Linhas antes / depois | Novos componentes |
| --- | --- | --- |
| `http_metadata.rs` | 5.254 / 181 | `http_metadata_winhttp_ffi.rs`, `http_metadata_handles.rs`, `http_metadata_url.rs`, `http_metadata_dns.rs`, `http_metadata_origin.rs`, `http_metadata_headers.rs`, `http_metadata_async.rs`, `http_metadata_proxy_auth.rs`, `http_metadata_proxy_io.rs`, `http_metadata_winsock.rs`, `http_metadata_proxy.rs`, `http_metadata_request.rs`, `http_metadata_probe.rs`, `http_metadata_names.rs`, `http_metadata_tests.rs` |
| `metadata_service.rs` | 1.396 / 298 | `metadata_worker.rs`, `metadata_scheduler.rs`, `metadata_service_tests.rs` |
| `http_filename.rs` | 1.135 / 159 | `http_filename_disposition.rs`, `http_filename_mime.rs`, `http_filename_sanitize.rs`, `http_filename_tests.rs` |

### Preservação da segurança

- A verificação independente expandiu os 22 novos `include!` e reproduziu os três arquivos de `HEAD` (`2e882c9`), após normalização de LF/CRLF e da quebra final. A única diferença além da extração física é o leitor de código-fonte dos dois testes estáticos de segurança TLS e retornos WinHTTP. Não houve alterações nos corpos de produção, limites, configurações TLS, resolução DNS, classificação de endereços, redirecionamentos, autenticação do proxy, cancelamento, propriedade e fechamento de handles/sockets, cache ou sanitização de nomes.
- Os dois testes estáticos `production_tls_policy_never_disables_verification_checks` e `production_timeout_configuration_checks_winhttp_returns` passaram a consultar todos os 14 fragmentos produtivos da sonda, o arquivo principal e `http_base64.rs`; as mesmas asserções foram mantidas. Uma inclusão direta de produção desconhecida na raiz provoca falha, evitando que novos fragmentos escapem silenciosamente dessa inspeção. O arquivo rev4 e os demais testes de rede originais continuam ativos.
- A suíte confirma bloqueio de redirecionamentos de origem pública para endereços internos ou não verificáveis, rejeição de downgrade e credenciais, DNS misto e limitado, conexão fixada ao IP validado sem segunda resolução, rejeição de certificado não confiável e hostname incorreto, token efêmero e remoção de cabeçalhos do proxy, limites de timeout, callbacks tardios e cancelamento. A exceção de CA existente continua exclusiva dos testes; não se alterou a política de confiança do Windows.

### Validação

- `cargo fmt --all -- --check` e `git diff --check` passaram. Suíte completa fora do sandbox: `cargo test --offline --locked --quiet` passou com 512 aprovados (392 + 84 + 36), zero falhas/ignorados. Os 13 testes Node, regras e concorrência de captura, host Firefox real após build, helper/registro (68 verificações), verificações estáticas de instalador e 39 catálogos com 677 chaves cada passaram.
- Build Release fora do sandbox: `cargo build --offline --locked --release --bin fluxodm --bin fluxodm-native-host` passou com avisos preexistentes. A versão permanece 0.2.2 nesta fase.
- `target/release/fluxodm.exe` — SHA-256 `E334F582BA11E3F12EEDDCF0711AB364110BE27F6C17E0CCFB9417E0F02493EB`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `1D2B4ED131AE27153D8FBDF9035A199C409447E65D31335B1B78B938A4CF4D40`.
- Teste manual pelo responsável: usar links HTTP/HTTPS confiáveis, incluindo um link com redirecionamento, verificar nome e destino sugeridos, editar manualmente o destino e confirmar que a consulta tardia respeita a edição. Conferir captura do navegador e download normal. A validação de segurança foi automatizada, sem usar certificados ou sites externos de teste no perfil habitual. Próximo item após aprovação: motor de downloads HTTP/HTTPS (08).

## Item 08 — motor de downloads HTTP/HTTPS

Foram extraídos 20 arquivos mantendo o mesmo escopo Rust, as entradas públicas, os tipos, a ordem das declarações e os testes. O transporte continua compartilhado pelo aplicativo e pelo executável auxiliar `fluxodm-fetch`.

| Arquivo principal | Linhas antes / depois | Novos componentes |
| --- | --- | --- |
| `transport.rs` | 2.814 / 109 | `transport_winhttp.rs`, `transport_validators.rs`, `transport_paths.rs`, `transport_redirects.rs`, `transport_request_options.rs`, `transport_request.rs`, `transport_state.rs`, `transport_publish.rs`, `transport_control.rs`, `transport_stream.rs`, `transport_legacy_download.rs`, `transport_tests.rs` |
| `transport_segmented.rs` | 489 / 217 | `transport_range_probe.rs`, `transport_range_worker.rs`, `transport_renewed_link.rs` |
| `engine.rs` | 649 / 287 | `engine_worker.rs`, `engine_tests.rs` |
| `ui_http_jobs.rs` | 672 / 330 | `ui_transfer_limits.rs`, `ui_http_poll.rs`, `ui_shutdown_startup.rs` |

### Preservação de pausa, retomada e integridade

- Conferência independente: expandindo os 20 novos `include!`, os quatro arquivos reproduzem integralmente seu conteúdo em `HEAD` (`603429c`) após normalizar LF/CRLF e quebra final. Nenhum corpo de função, contrato de mensagens, teste ou declaração de produção foi alterado; apenas a localização física das declarações mudou.
- A sonda de Range, a leitura de cada segmento, o fallback para fluxo único e a verificação de todos os prefixos salvos para o endereço renovado foram isolados mantendo a mesma sequência de validação. Estado e parciais continuam protegidos pelos validadores, descritores, checks de tamanho e intervalos originais. Preservados os limites de conexão e velocidade, política de retry, retenção/exclusão dos parciais, publicação final, controles de pausa/cancelamento e decisões da UI, inclusive o desligamento e a retomada futura. Os módulos de recuperação extraídos no item 06 permanecem intactos.
- A suíte verifica reconstituição exata de arquivos com 8 e 32 intervalos, múltiplos ciclos de pausa/retomada em fluxo único e segmentado, pausa antes do primeiro byte, pausa durante espera de limite, reabertura de descritores antigos e retomada de intervalos, endereço renovado com a mesma versão e rejeição da versão divergente conservando o parcial. Também cobre proxy HTTP/HTTPS, autenticação, redirecionamento seguro, indicadores Google Drive, limites globais, quota, retry e eventos de transferência.

### Validação

- `cargo fmt --all -- --check` e `git diff --check` passaram. Suíte completa fora do sandbox: `cargo test --offline --locked --quiet` passou (512 aprovados, 392 + 84 + 36, zero falhas/ignorados). Os 13 testes Node, regras e concorrência de captura, host real Firefox, helper/registro (68 verificações), verificações estáticas de instalador e 39 catálogos com 677 chaves cada passaram.
- Build Release fora do sandbox: `cargo build --offline --locked --release --bin fluxodm --bin fluxodm-native-host --bin fluxodm-fetch` passou. As duas primeiras tentativas de publicação local do executável tiveram acesso negado porque o arquivo oficial estava em uso. Após o responsável fechar o FlowDM, a compilação concluiu e os três binários foram verificados. Nenhum processo do usuário foi encerrado pela automação. A versão permanece 0.2.2 durante a refatoração.
- `target/release/fluxodm.exe` — SHA-256 `43ED964D83D55069478C447DFAD61F9C6A339B3B286D421F6D6CE2D2F07BBD69`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `1D2B4ED131AE27153D8FBDF9035A199C409447E65D31335B1B78B938A4CF4D40`.
- `target/release/fluxodm-fetch.exe` — SHA-256 `92112F86EF90CA670BFB6F378CD7024FB4A29C43CFE0D42B9264FDB5CAA38B38`.
- Teste manual pelo responsável: usar um arquivo de teste HTTP/HTTPS que aceite Range, pausar, continuar, repetir após fechar e reabrir normalmente, conferir o progresso preservado e comparar o SHA-256 do arquivo concluído com o esperado. Se disponível, repetir o cenário do item 11 da 0.2.2 com endereço vencido e link renovado. Próximo item após aprovação: motor e interface Torrent/Magnet (09).

## Correção independente — visibilidade dos botões Ocultar aba

🟢 Concluída e aprovada pelo responsável. A correção de visibilidade possui registro e validação próprios (513 testes Rust aprovados), em [CORRECAO-BOTOES-OCULTAR-ABA-0.2.3.md](CORRECAO-BOTOES-OCULTAR-ABA-0.2.3.md), separados do item 08.

## Item 09 — motor e interface Torrent/Magnet

Foram extraídos 20 arquivos mantendo o mesmo escopo Rust, tipos públicos, eventos, comandos e ordem das declarações. O motor conserva o contrato com librqbit 9.1.0, e a interface continua coordenando as tarefas com as mesmas filas, persistência e estados de transferência.

| Arquivo principal | Linhas antes / depois | Novos componentes |
| --- | --- | --- |
| `torrent.rs` | 2.211 / 103 | `torrent_limits.rs`, `torrent_source.rs`, `torrent_worker.rs`, `torrent_paths.rs`, `torrent_stall.rs`, `torrent_session.rs`, `torrent_tests.rs`, `torrent_transfer_tests.rs` |
| `ui_torrent.rs` | 2.052 / 145 | `ui_torrent_start.rs`, `ui_torrent_window.rs`, `ui_torrent_layout.rs`, `ui_torrent_history.rs`, `ui_torrent_content.rs`, `ui_torrent_view.rs`, `ui_torrent_commands.rs`, `ui_torrent_pause_resume.rs`, `ui_torrent_remove.rs`, `ui_torrent_poll.rs`, `ui_torrent_persistence.rs`, `ui_torrent_remove_tests.rs` |

### Preservação de pausa e retomada

- Conferência estrutural independente: a expansão dos 20 novos `include!` reproduz integralmente `torrent.rs` e `ui_torrent.rs` de `HEAD` (`af10b36`), após normalização de LF/CRLF e quebra final. Os corpos e a ordem das operações são os mesmos. O fluxo assíncrono da sessão foi mantido integralmente, incluindo preparação de metadados, seleção explícita, controle de peers, pausa, retomada, confirmação de peças e encerramento.
- Permanecem o marcador `.fluxodm-torrent-v009`, validação do destino e identidade, persistência em `torrents-v1.dat` e compatibilidade de registros antigos (item 06). Os limites de velocidade, quota, slots e peers, seleção de arquivos, isolamento de destinos, proteção contra exclusão de arquivos alheios, ocultação de informações sensíveis de trackers e remoção de dicas de peers do magnet foram preservados. Não houve mudança de dependências ou de protocolos.
- Testes de regressão incluem `torrent_pause_shutdown_and_partial_resume_from_catalog`, `concurrent_torrent_sessions_resume_exact_pieces`, `magnet_metadata_waits_for_explicit_selection_then_downloads_only_selected_file`, `session_caps_rebalance_before_start_resume_and_after_pause`, identificação de duplicatas e marcador, integridade de origem/destino, seleção e remoção segura. Os testes locais de transferência verificam a integridade dos arquivos concluídos e permanecem ativos.

### Validação

- `cargo fmt --all -- --check` e `git diff --check` passaram. Suíte completa fora do sandbox: `cargo test --offline --locked --quiet`, 513 aprovados (393 + 84 + 36), zero falhas/ignorados. O teste adicional da correção dos botões permanece ativo. Os 13 testes Node, regras e concorrência de captura, host real Firefox, helper/registro (68 verificações), testes estáticos do instalador e 39 catálogos com 677 chaves cada também passaram.
- Build Release fora do sandbox: `cargo build --offline --locked --release --bin fluxodm --bin fluxodm-native-host --bin fluxodm-torrent-fixture` passou, com os avisos preexistentes. A versão de referência continua 0.2.2.
- `target/release/fluxodm.exe` — SHA-256 `1AB098CEE14EACCFF6F50E75A601CAD34B1803103F1EBD4AB6E3509DC454F967`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `1D2B4ED131AE27153D8FBDF9035A199C409447E65D31335B1B78B938A4CF4D40`.
- `target/release/fluxodm-torrent-fixture.exe` — SHA-256 `83AB6303411C7843CBAAA727C2723C7EBF6DC71E7CD9150DFF22575A078776B4`.
- Teste manual pelo responsável: em um torrent de teste, ler metadados, selecionar um subconjunto dos arquivos, iniciar, pausar e continuar; fechar normalmente e reabrir para conferir a recuperação do progresso e da seleção, concluir e verificar os arquivos. Conferir a janela Torrent, abas Conteúdo e Velocidade, filas e exclusão com/sem arquivos em uma pasta de teste. Próximo item após aprovação: extensões e Native Messaging (10).

## Item 10 — extensões e Native Messaging

Foram extraídos 15 arquivos Rust e 8 arquivos JavaScript. Os arquivos principais mantêm o escopo Rust e a ordem original das declarações/eventos JavaScript.

| Arquivo principal | Novos componentes |
| --- | --- |
| `browser_bridge.rs` | `browser_bridge_delivery.rs`, `browser_bridge_validation.rs`, `browser_bridge_protocol.rs`, `browser_bridge_framing.rs`, `browser_bridge_host.rs`, `browser_bridge_tests.rs` |
| `browser_ipc.rs` | `browser_ipc_local.rs`, `browser_ipc_tests.rs` |
| `browser_rules.rs` | `browser_rules_ui_preferences.rs`, `browser_rules_special_keys.rs`, `browser_rules_validation.rs`, `browser_rules_migration.rs`, `browser_rules_storage.rs`, `browser_rules_matching.rs`, `browser_rules_tests.rs` |
| `background.js` | `background-host.js`, `background-handoff.js`, `background-history-menu.js`, `background-downloads.js`, `background-firefox.js`, `background-download-events.js`, `background-action.js`, `background-messages.js` |

- A expansão dos 15 novos `include!` reproduz integralmente os três arquivos Rust em `HEAD` (`1100930`), depois de normalizar LF/CRLF e quebra final. Os fragmentos JavaScript reproduzem todas as linhas não vazias do corpo original, na mesma ordem, com diretiva de modo estrito em cada arquivo.
- Chrome, Brave, Edge e Opera continuam com o service worker `background.js`, que importa os componentes sincronamente. O gerador Firefox usa a mesma ordem declarada pelo carregador para gerar a lista de scripts clássicos no manifesto. O manifesto Chromium, os IDs, permissões, regras e protocolo Native Messaging permanecem iguais; o teste do pacote Firefox compara a sequência e os bytes dos scripts gerados.
- Continuam os fluxos de captura antecipada de anexo Firefox, captura Chromium, fallback de downloads e cancelamento após aceite do host, captura pelo menu, teclas especiais, painéis, URL assinada, validação de origens e cabeçalhos, segurança do IPC, migração de regras e persistência. Nenhuma versão, dependência ou configuração de registro foi alterada.

### Validação

- `cargo fmt --all -- --check`, sintaxe JavaScript e `git diff --check` passaram.
- Suíte completa fora do sandbox: `cargo test --offline --locked --quiet`, 513 aprovados (393 + 84 + 36), zero falhas/ignorados. Também passaram os 13 testes Node, regras e concorrência de captura, host real Firefox com enquadramento de mensagens e ID fixo, helper/registro (68 verificações), instalador e todos os 39 catálogos (677 chaves cada).
- Build Release fora do sandbox: `cargo build --offline --locked --release --bin fluxodm --bin fluxodm-native-host --bin fluxodm-fetch` passou com avisos preexistentes. A versão de referência continua 0.2.2.
- `target/release/fluxodm.exe` — SHA-256 `2C35AE61992F8C5A0E128DE24A0E5865EC7FA6E5372828CDA68FE840CF7EC771`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `9998D266D62B289B299A68814E9836248CCC614EDE7F8359A2F02515762D0F4B`.
- `target/release/fluxodm-fetch.exe` — SHA-256 `92112F86EF90CA670BFB6F378CD7024FB4A29C43CFE0D42B9264FDB5CAA38B38`.
- Teste manual pelo responsável: carregar/recarregar a extensão de desenvolvimento Chromium da pasta `browser-extension` e a Firefox temporária a partir de `target/item10-extension-firefox-d3a59433/manifest.json`. Confirmar conexão, captura automática de arquivos .exe, .7z e .tar.xz na página do 7-Zip, captura pelo menu de contexto, exclusões, cancelamento e retomada. Repetir com a janela do FlowDM aberta e depois com encerramento normal. Os pacotes publicados e históricos foram preservados. Próximo item após aprovação: scripts, empacotamento e testes automatizados (11).

## Item 11 — scripts, empacotamento e testes automatizados

- O ponto de entrada `scripts/package-v022.ps1` conserva seus parâmetros e ordem de execução. As sete etapas foram extraídas para `scripts/package-v022/`: `build.ps1`, `validate-release.ps1`, `stage-portable.ps1`, `portable-zip.ps1`, `chromium-extensions.ps1`, `firefox-extension.ps1` e `installer-and-checksums.ps1`. A expansão das sete chamadas reproduz integralmente o script em `HEAD` (`573c6df`), após normalizar LF/CRLF e quebra final. O escopo compartilhado, a validação de versão e de assinatura do runtime, a proteção contra sobrescrita, os nomes e os formatos de pacote são os mesmos.
- A simulação dos navegadores foi separada em `scripts/test-support/browser-download-fixture.cjs`. A função fixture e todos os cenários e asserções de `scripts/test-browser-download-races.cjs` foram conferidos contra o original. Foram ajustados apenas os imports e o caminho relativo ao diretório da extensão.
- O novo `scripts/test-regression.ps1` reúne a suíte completa utilizada nos itens da refatoração, com falha explícita em qualquer etapa, descoberta dos arquivos Node de teste e build Release dos quatro binários. Pode ser executado na raiz com `pwsh -NoProfile -File scripts/test-regression.ps1`. Mantidos os pontos de entrada individuais, os scripts e instaladores versionados anteriores, o gerador de ajuda atual, os arquivos C# de integração e o workflow histórico de publicação.
- Nenhuma versão, configuração de publicação, permissão de extensão ou fonte Rust foi alterada.

### Validação

- `cargo fmt --all -- --check`, sintaxe dos scripts PowerShell e Node, conferência da reconstrução e `git diff --check` passaram. A nova suíte de regressão foi executada fora do sandbox e terminou com `FLOWDM_REGRESSION=PASS`: 513 testes Rust (393 + 84 + 36), 13 testes Node, regras e concorrência de captura, host real Firefox, 68 verificações de registro, helper e instalador, todos os 39 catálogos (677 chaves cada). Zero falhas ou ignorados nos testes Rust.
- Build Release dos quatro binários passou. Os SHA-256 de `fluxodm.exe` (`2C35AE61992F8C5A0E128DE24A0E5865EC7FA6E5372828CDA68FE840CF7EC771`), `fluxodm-native-host.exe` (`9998D266D62B289B299A68814E9836248CCC614EDE7F8359A2F02515762D0F4B`), `fluxodm-fetch.exe` e `fluxodm-torrent-fixture.exe` coincidiram com os resultados anteriores. A versão permanece 0.2.2. Nenhum processo do usuário foi encerrado.
- O empacotamento completo antes e depois foi executado fora do sandbox, usando PowerShell 7.6.9 e Inno Setup 6.7.3, com os mesmos binários Release e arquivos de ajuda, em `target/flowdm-v022-item11-before-45ea2030/package` e `target/flowdm-v022-item11-after-85779a8a/package`. Instalador, portátil, quatro ZIPs de extensões, notas e SHA256SUMS foram gerados nas duas execuções; cada checksum foi verificado.
- A comparação dos ZIPs confirmou os mesmos caminhos e bytes descompactados, em igual ordem, nas 23 entradas de cada extensão. Todos os manifestos estão na raiz e todos os caminhos usam barras normais nessa execução. Os ZIPs integrais podem variar pelos horários de gravação. A diferença anteriormente observada ao gerar ZIP para Opera em outro ambiente não motivou mudança de compactador nesta refatoração.
- O ZIP portátil tem 36 entradas nas duas execuções, com conteúdo idêntico exceto pelo helper recompilado. A inspeção binária demonstrou que as únicas diferenças do helper estão no timestamp PE e no GUID MVID do módulo gerenciado; normalizando esses campos, o SHA-256 é idêntico (`EC5BD969CE28E45C5FE28A65A3D8AAC8B5EE751930129B8EFE9E79DAE36A0725`). Os dois instaladores foram compilados e apresentaram ProductName FlowDM e ProductVersion 0.2.2; seus arquivos finais variam por recompilação.
- O modo `-PortableOnly` gerou os cinco ZIPs sem executar a etapa de instalador. Uma segunda chamada no mesmo diretório de teste foi recusada e os hashes dos arquivos existentes permaneceram iguais (`target/flowdm-v022-item11-portable-46bf214d`).
- Teste manual pelo responsável, se desejado: executar o FlowDM Release, ou usar o instalador de teste da pasta refatorada em uma VM e conferir a preservação de histórico e parciais. Os pacotes públicos e demais arquivos locais anteriores foram preservados. Próximo item após aprovação: código duplicado e comprovadamente inutilizado (12).

## Item 12 — código duplicado e comprovadamente inutilizado

A auditoria partiu dos avisos da compilação do item 11, da busca de referências exatas em todos os alvos Rust e nos scripts/testes e da inspeção das rotas da interface. Foram alterados nove arquivos Rust (20 inserções e 262 exclusões, redução líquida de 242 linhas).

| Arquivos | Alteração e evidência |
| --- | --- |
| `engine.rs` | Removidas as duas rotas sem chamadas, `Worker::start_with_quota` e `Worker::resume_with_quota`. A interface chama as variantes `*_with_quota_and_save_options`, que preservam quota, pasta de trabalho, retomada e data do servidor. |
| `ui_options_browser.rs` | Removidas `show_panel_custom_tab`, `set_panel_format_checks`, `open_add_format_dialog`, `commit_added_format` e `open_panel_exceptions_dialog`. O painel utilizado é `open_panel_custom_dialog` com controles de edição, e os comandos 1914/1915 continuam responsáveis por salvar e fechar. Não existiam referências às cinco funções anteriores. |
| `ui.rs`, `ui_theme.rs`, `ui_windows.rs` | Removidos quatro campos associados somente aos diálogos antigos (`panel_custom_tab`, `add_format_window`, `add_format_parent`, `exceptions_window`). Os únicos writes fora da inicialização estavam nas funções removidas ou no reset dos mesmos campos ao fechar; as entradas da lista de tema sempre eram nulas. |
| `ui_options_storage.rs` | Removida `read_ie_proxy_setting`, sem chamadas. A importação do proxy do sistema e o armazenamento de opções continuam na rota existente. |
| `transport_state.rs` | Unificada a criação exclusiva do parcial e a inicialização idêntica dos três estados vazios. A validação do destino, validação/criação da pasta temporária, abertura exclusiva sem sobrescrita e rejeição de parcial não vazio sem descritor permanecem na ordem original. |
| `transport_recovery_state.rs`, `transport_state.rs`, `transport_tests.rs` | As funções `TransferState::new` e `open_recovery` continuam disponíveis nos testes, seus únicos chamadores, com `#[cfg(test)]`. Removido um `mut` desnecessário de teste. Todas as asserções permanecem. |

- Os avisos do host nativo foram conferidos separadamente. Funções de IPC (`start`, `poll`, `forward_to_running`), validação do payload e preferências são utilizadas pelo executável principal e pelo protocolo compartilhado; portanto foram mantidas. Mantidos também catálogos completos, comandos ativos, formatos de persistência, scripts históricos, dependências e identificadores.
- Cobertura existente inclui `temporary_directory_and_server_time_survive_recovery_roundtrip`, `download_uses_custom_temporary_directory_and_server_creation_date`, `partial_stays_in_chosen_temp_during_download`, `empty_partial_without_descriptor_restores_as_paused`, `missing_or_corrupt_recovery_files_preserve_partial_and_catalog`, além de testes de retomada segmentada, integridade e quota.

### Validação

- `cargo fmt --all -- --check` e `git diff --check` passaram. A suíte completa `scripts/test-regression.ps1` foi executada fora do sandbox, com 513 testes Rust aprovados (393 + 84 + 36), zero falhas/ignorados, 13 testes Node, captura e concorrência, host real Firefox, 68 verificações de registro, helper e instalador e 39 catálogos com 677 chaves cada. Resultado `FLOWDM_REGRESSION=PASS`.
- Build Release dos quatro binários passou fora do sandbox. Os dez avisos preexistentes do executável principal foram eliminados; permanecem os 17 do host nativo referentes a código compartilhado com outros alvos. Os hashes do host nativo e do fixture Torrent permaneceram idênticos aos do item 11.
- `target/release/fluxodm.exe` — SHA-256 `3180474C5915F1F501F94B8606E5E3915A2681724C3DF4C77689722794FE3050`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `9998D266D62B289B299A68814E9836248CCC614EDE7F8359A2F02515762D0F4B`.
- `target/release/fluxodm-fetch.exe` — SHA-256 `8A780F222109D07DCA8D0B819C7557A7CEE81CCD9E1786103A0B144A3D704AF7`.
- `target/release/fluxodm-torrent-fixture.exe` — SHA-256 `83AB6303411C7843CBAAA727C2723C7EBF6DC71E7CD9150DFF22575A078776B4`.
- Teste manual pelo responsável: abrir o FlowDM Release, confirmar os painéis de navegador nas opções e salvar preferências, testar captura, iniciar um download HTTP/HTTPS com pasta temporária configurada, pausar, fechar normalmente, reabrir e continuar, conferir o arquivo concluído. Nenhuma interação manual foi executada pela automação; a versão permanece 0.2.2. Próximo item após aprovação: documentação técnica e arquitetura (13).

## Item 13 — documentação técnica e arquitetura atual

- Criado [ARQUITETURA-0.2.3.md](ARQUITETURA-0.2.3.md) com a estrutura atual após o item 12 (commit `4189cc7`): composição dos binários, diagrama de dependências, UI, metadados, HTTP/HTTPS, Torrent/Magnet, filas, persistência, captura, Native Messaging, empacotamento, testes e contratos de compatibilidade.
- O [mapa inicial da 0.2.2](ARQUITETURA-0.2.2-REFATORACAO.md) permanece como comparação histórica com um apontamento para a documentação atual. O [HANDOFF.md](../HANDOFF.md) foi atualizado apenas na seção vigente para registrar o progresso local, última situação das lojas documentada no README e próximo passo. O conteúdo histórico e os registros locais anteriores foram preservados.
- A revisão conferiu estaticamente os arquivos incluídos por cada módulo, pontos de entrada, formatos de persistência, nomes de recursos, protocolo e scripts. O resultado do item 12 (513 testes Rust, 13 Node, 68 verificações de registro, instalador, 39 catálogos e build Release) é referenciado como evidência anterior. Esta etapa exclusivamente documental não executou novamente a suíte nem alterou código, versões ou executáveis.
- Ponto de verificação do item 14: o ZIP de loja Firefox é gerado à parte, mas a pasta `browser-extension-firefox` exigida pelo helper de registro não faz parte do stage do portátil/instalador atual. A inspeção dos ZIPs portáteis locais de release 0.2.2 e de teste do item 11 confirmou a ausência. Esta divergência anterior deve ser tratada e validada na VM com a opção Firefox habilitada. O problema e a cobertura existente foram descritos no mapa arquitetural, sem alteração de código neste item.
- Próximo passo registrado naquele momento: executar o item 14. Esse item foi concluído e aprovado na VM, conforme o registro abaixo.

## Item 14 — regressão completa, empacotamento Firefox e atualização na VM

### Correção e validação automatizada

- Corrigida a divergência identificada no item 13. `stage-portable.ps1` gera a variante Mozilla diretamente em `browser-extension-firefox`, dentro da área de distribuição usada por portátil e Inno Setup. A versão e o ID fixo do manifesto são validados. `firefox-extension.ps1` empacota essa mesma área e compara quantidade, caminhos e SHA-256 de cada arquivo do Firefox no ZIP de loja e portátil com os do stage para o instalador.
- Os quatro ZIPs de lojas e o portátil usam o mesmo gravador com nomes de entradas separados por `/`, incluindo proteção contra sobrescrita de arquivos. A normalização trata a causa da rejeição anterior do Opera por barras invertidas. O guia incluído no pacote explica como carregar temporariamente a extensão Firefox. Os IDs, permissões, código Rust e versão 0.2.2 foram preservados.
- `scripts/test-package-v022.ps1` passa a integrar a matriz de regressão. Exercita o empacotamento real em área isolada, compara o Firefox do portátil e do ZIP de loja, confere caminhos dos quatro ZIPs e extrai o portátil para o teste do helper. `NativeHostRegistrationTests.cs` valida o registro, o refresh e a remoção Firefox com o pacote real e Registro em memória. Sete verificações passaram. Nenhuma entrada do Registro real foi modificada. O teste adicional com Windows PowerShell 5.1 também passou.
- Suíte completa fora do sandbox: `scripts/test-regression.ps1` terminou com `FLOWDM_REGRESSION=PASS`. Foram 513 testes Rust (393 + 84 + 36), zero falhas/ignorados, 13 testes Node, regras e concorrência de captura, host Firefox real, 68 verificações de registro, helper/instalador, sete verificações adicionais do pacote real e 39 catálogos com 677 chaves. `cargo fmt --all -- --check`, sintaxe PowerShell e `git diff --check` passaram.
- Build Release fora do sandbox dos quatro binários passou. Os SHA-256 dos executáveis oficiais são idênticos aos registrados no item 12, incluindo `target/release/fluxodm.exe` (`3180474C5915F1F501F94B8606E5E3915A2681724C3DF4C77689722794FE3050`). Permanecem 17 avisos preexistentes do host nativo devido ao código compartilhado. Nenhum processo do usuário foi encerrado.

### Pacote de teste gerado

A pasta `target/flowdm-v022-item14-vm-e4092e46/package` foi gerada fora do sandbox, usando os mesmos binários Release aprovados e o Inno Setup 6.7.3. O log confirma a compressão dos 23 arquivos de `browser-extension-firefox`. A validação do pacote real também passou nessa pasta. Todos os sete hashes do `SHA256SUMS.txt` foram conferidos. Os pacotes públicos e históricos permanecem preservados.

| Arquivo | SHA-256 |
| --- | --- |
| `FlowDM-Setup-0.2.2-x64.exe` | `4e937146e8dc7dddeee92390ca635609cd06f53f88efda605bb5bd49e3c2e75e` |
| `FlowDM-Portable-0.2.2-x64.zip` | `6ae7f544e8a67b4ef4bc3fd9c400160689ebc3fb144588664a150b7df6ba6c3d` |
| `FlowDM-Extension-Chrome-0.2.2.zip`, `FlowDM-Extension-Edge-0.2.2.zip`, `FlowDM-Extension-Opera-0.2.2.zip` | `cc03d173024cecbd14712ba1ab7b5a26020c3638cc452c0c3a84195fdf5932f4` |
| `FlowDM-Extension-Firefox-0.2.2.zip` | `bda5dc0ce29edaec74cab0bb90824644d1899e562b02950ac102cb7ff23dbda4` |

A build de teste mantém a versão numérica 0.2.2 para validar a atualização sobre a versão pública existente. A mudança de versão e a publicação ocorrerão em etapa própria, mediante autorização.

### Validação manual na VM — aprovada

- O instalador de teste foi instalado por cima da versão pública 0.2.1 em uma VM nova do Hyper-V, com o FlowDM rodando na bandeja. Mozilla Firefox e Opera foram marcados nas tarefas adicionais.
- O instalador abriu `about:debugging` no Firefox. A extensão temporária foi carregada pelo `manifest.json` da pasta instalada `browser-extension-firefox`.
- A captura pelo Firefox de arquivos `.exe`, `.7z` e `.msi` funcionou. “Testar conexão” respondeu “operação concluída”.
- O histórico e o download pausado foram preservados pela atualização.
- O SHA-256 do executável instalado em `C:\Users\Admin\AppData\Local\Programs\FluxoDM\fluxodm.exe` coincidiu com o esperado: `3180474C5915F1F501F94B8606E5E3915A2681724C3DF4C77689722794FE3050`.
- Com a regressão automatizada, build Release e validação manual aprovadas, o item 14 está concluído. A build de teste permanece numerada 0.2.2; a decisão sobre a próxima numeração fica para uma etapa própria.

# Mapa da arquitetura da 0.2.2 — item 02 da refatoração 0.2.3

> Registro histórico da arquitetura antes da refatoração. Para a estrutura atual após o item 12, consulte [Arquitetura do FlowDM 0.2.3](ARQUITETURA-0.2.3.md). As faixas e propostas deste mapa foram preservadas como referência.

Referência: árvore local da 0.2.2, depois do item 01 (`3e5fdd3`), com os arquivos locais anteriores preservados. Este mapa descreve o código existente e orienta as etapas futuras. A análise é estática, sem alteração de código ou execução de testes nesta etapa documental. As linhas indicadas são aproximadas e mudarão com a formatação.

## 1. Entradas e composição

| Entrada | Responsabilidade e dependências |
| --- | --- |
| `src/main.rs` | Declara módulos do aplicativo; no Windows chama `ui::run()`. |
| `src/bin/fluxodm-fetch.rs` | Executável auxiliar de transferência; inclui `transport.rs` e `volume_quota.rs` por `#[path]`. |
| `src/bin/fluxodm-native-host.rs` | Native Messaging; inclui `browser_bridge.rs`, `browser_ipc.rs` e `browser_rules.rs` por `#[path]`. |
| `src/bin/fluxodm-torrent-fixture.rs` | Auxiliar de fixture Torrent. |
| `build.rs`, `Cargo.toml`, `app.manifest` | Build, metadados de versão e manifesto Windows. |

O projeto não possui uma biblioteca Rust central que todos os binários importam. Alguns módulos são compilados em mais de um executável. Portanto mover arquivos, alterar caminhos de `include!`/`#[path]` ou visibilidade exige conferir todos os binários, não apenas a aplicação principal.

## 2. Módulos e dependências principais

As setas abaixo representam chamadas ou referências encontradas no código. Dependências usadas exclusivamente em testes são identificadas à parte. Arquivos incluídos textualmente compartilham o escopo do módulo pai; seus imports e referências podem depender de declarações em outros arquivos incluídos.

| Módulo | Responsabilidade | Dependências relevantes |
| --- | --- | --- |
| `ui.rs` e `ui_*.rs` | Interface Win32, comandos, diálogos, estado e coordenação HTTP/Torrent | `win32`, `model`, `engine`, `transport`, `metadata_service`, `http_filename`, `queues`, `torrent`, `torrent_registry`, `volume_quota`, `server_connections`, `server_location`, `browser_bridge`, `browser_ipc`, `browser_rules`, `browser_registration` |
| `win32.rs` | Declarações Win32, tipos, constantes e funções externas | APIs do Windows |
| `model.rs` | Modelo das tarefas, status, pausa e representação de progresso | Tipos e biblioteca padrão |
| `engine.rs` | Worker HTTP, eventos e controle de execução | `transport`, `volume_quota` |
| `transport.rs` | WinHTTP, opções de requisição, proxy, credenciais, validadores, operações sobre parciais e controle de transferência | `volume_quota`, `http_base64` (por caminho), arquivos incluídos de segmentação e persistência |
| `transport_segmented.rs` | Segmentação, tentativas e verificação do endereço renovado | Estado, controle e funções privadas de `transport` |
| `transport_persistence.rs` | Descritor de retomada, checksum, fingerprints, leitura/gravação e validação de parcial | Tipos e validadores de `transport` |
| `metadata_service.rs` | Agendamento da consulta de metadados, workers, resultados, cancelamento e geração | `http_metadata`, `http_filename` |
| `http_metadata.rs` | Sonda HTTP, DNS, validação de origem/redirecionamentos, WinHTTP assíncrono e proxy local com conexão fixada | `http_filename`, validação de nome em `browser_bridge`, `http_base64`, WinHTTP/Winsock |
| `http_filename.rs` | Extração, normalização e decisão de nomes/destino | Testes também consultam `browser_bridge` e `queues`; não tratá-los como dependências produtivas |
| `queues.rs` | Planejamento de filas, categorias e horários | `model::Download` |
| `volume_quota.rs` | Contabilidade e limites de volume, períodos e reserva de bytes | Estado próprio, relógio e persistência |
| `server_connections.rs` | Regras de conexões por servidor | Constantes `transport::HTTP_CONNECTION_CHOICES`; `model` e `browser_bridge` também aparecem em testes |
| `server_location.rs` | Localização aproximada por IP/DNS e bandeiras | Resolver e dados de recursos próprios |
| `torrent.rs` | Motor librqbit, metadados, seleção de arquivos, sessão, peers e transferências | librqbit/Tokio; `torrent_registry` e `model` aparecem nos testes de retomada |
| `torrent_registry.rs` | Histórico Torrent, formato e validação do registro | `model::PauseReason`, validadores e limites de `torrent` |
| `browser_bridge.rs` | Protocolo, validação de URL/nome/origem, cold start, encaminhamento e regras | `browser_ipc`, `browser_rules` |
| `browser_ipc.rs` | Comunicação local, identificação do processo e encaminhamento | `browser_bridge` (framing e limite) |
| `browser_rules.rs` | Preferências, regras e exceções compartilhadas da captura | Validação em `browser_bridge` |
| `browser_registration.rs` | Registro da integração no Windows | Registro do Windows, identificação por controles |

```mermaid
flowchart TD
  Ext[Extensões] --> Host[Native Messaging]
  Host --> Bridge[browser_bridge]
  Bridge <--> IPC[browser_ipc]
  Bridge <--> Rules[browser_rules]
  IPC --> UI[ui / App]
  Rules <--> UI
  UI --> Meta[metadata_service]
  Meta --> Probe[http_metadata]
  Meta --> Names[http_filename]
  Probe --> Names
  Probe --> Bridge
  UI --> Engine[engine]
  Engine --> Transport[transport]
  Transport --> Quota[volume_quota]
  Engine --> Quota
  UI --> Queue[queues]
  Queue --> Model[model]
  UI --> Model
  UI --> Tor[torrent]
  UI --> Registry[torrent_registry]
  Registry --> Tor
  Registry --> Model
  UI --> Win[win32]
```

O diagrama resume os fluxos e dependências mais relevantes, sem representar cada função ou import. Os vínculos bidirecionais `browser_bridge`/`browser_ipc` e `browser_bridge`/`browser_rules` são reais; não devem ser desfeitos incidentalmente na divisão da UI. O vínculo `http_metadata` → `browser_bridge` decorre da validação de nome, não de execução do host. A integração de teste Torrent → registro também não configura um ciclo produtivo do motor.

## 3. UI: responsabilidade e fronteiras

`ui.rs` tem aproximadamente 11.165 linhas. Os arquivos `ui_*.rs` já existentes são incluídos com `include!`, logo fazem parte do mesmo módulo e conseguem acessar `App`, `APP` e funções privadas. São 14 arquivos incluídos de UI (3 no começo e 11 no final); os ícones são módulos internos que incluem seus próprios arquivos. O ponto de entrada é `run`, o dispatcher de janelas é `proc`, e `command`/`notify` concentram os eventos.

| Faixa em `ui.rs` | Responsabilidades e exemplos | Acoplamento / ordem sugerida |
| --- | --- | --- |
| 1–724 | Imports, FFI, categorias, ordenação, `ConfirmationMetadata`, `App`, `APP`, status | Alto; conservar a definição de `App` e a inicialização por enquanto. |
| 725–1506 | Paleta, DPI, fontes, controles, tooltips, tamanho e criação de janelas | Médio/alto; extrair junto dos contratos de layout no item 05. |
| 1511–1967 | Bandeja, inicialização Windows, janela de progresso na bandeja | Médio; preservar IDs, mensagens, caminho e comandos de registro. Funções puras de startup e testes podem formar uma unidade inicial. |
| 1968–3428 | Menu, toolbar, idioma, colunas, lista, árvore, janela principal, seleção | Começar por colunas e ordenação, com testes de `columns_dialog_tests`, depois seleção e apresentação. Preservar índices e notificações. |
| 3429–4160 | Propriedades, endereço renovado, janela de progresso | Alto; extrações separadas, mantendo IDs, vínculos por tarefa e estados de recuperação. |
| 4161–4621 | Fechamento de janelas, adicionar URL, confirmação e conclusão | Alto; separar diálogos sem alterar criação/fechamento, destinos, duplicatas, categoria, fila ou captura. |
| 4626–6615 | Opções, regras, registro, categorias, proxy, sons, antivírus, limites, site/usuário | Médio/alto; separar por aba ou diálogo, mantendo vínculo com `ui_settings` e `ui_browser_rules`. |
| 6616–7323 | Desenho, ícones, busca, limitador, paint | Médio; desenho e tema no item 05, busca como pequena unidade candidata. |
| 7324–9343 | Habilitação de controles, menus de contexto, `command`, `notify`, link do navegador, DPI e `proc` | Alto; manter dispatcher no módulo principal inicialmente; mover os destinos dos eventos primeiro. |
| 9344–9963 | `run`, inicialização e loop de mensagens, subclassing e desenho | Alto; manter ciclo de vida, ordem de inicialização e tratamento de mensagens. |
| 9964–10446 | Destino/nome, `RealJob`, metadados da confirmação e validação | Alto; separar metadados e nomes com seus testes, preservar identidade da janela, geração, job e prazo. |
| 10447–11051 | Início/parada/poll HTTP, limites, desligamento, argumentos de startup | Alto; adiar reorganização de orquestração de transferências ao item 08. |
| 11052–fim | Includes, ícones, combos e atualização de idioma | Preservar inclusão, escopo e ordem de atualização. |

### Arquivos já separados fisicamente

- `ui_i18n.rs`, `ui_help.rs`, `ui_support.rs`: idiomas, ajuda e apoio.
- `ui_file_actions.rs`, `ui_duplicate.rs`, `ui_delete.rs`: ações sobre arquivos, duplicidade e exclusão.
- `ui_browser_warning.rs`, `ui_browser_rules.rs`, `ui_clipboard.rs`: confirmação, regras e captura de links.
- `ui_settings.rs`, `ui_update.rs`: configuração persistida e atualização.
- `ui_torrent.rs`, `ui_persistence.rs`, `ui_queues.rs`: coordenação Torrent, catálogo/ciclo de instância e filas. A persistência usa funções do mesmo escopo e seus testes consultam `ui::list_progress_value`.

### Estratégia para o item 04

1. Começar por unidades pequenas com funções e testes claramente associados: colunas/ordenação, seleção e busca; depois uma família de diálogos por vez. Durante a extração, usar o padrão `include!` já praticado, mantendo visibilidade e paths estáveis, como etapa intermediária.
2. Manter `App` e `static mut APP` como estão durante a divisão física. A mudança de propriedade, sincronização ou ciclo de vida é um trabalho de maior risco e requer evidência própria. Não ampliar `unsafe` ou substituir IDs de controles.
3. Mover declarações e respectivos testes em conjunto; preservar chamadas, caminhos dos recursos, checks dos catálogos e referências entre arquivos. Só depois do mapa de dependências atualizado considerar módulos Rust independentes com visibilidade mínima.
4. Conferir compilação, testes de colunas/seleção, persistência, confirmação, exclusão e inicialização após cada extração. Repetir suíte completa nos checkpoints e avaliar manualmente comportamento visual no fechamento apropriado.

## 4. Metadados HTTP: responsabilidades e fronteiras

`http_metadata.rs` tem aproximadamente 5.254 linhas, com testes internos desde a linha 2330 e um arquivo adicional `http_metadata_rev4_tests.rs` incluído por `#[path]`. A sonda lê metadados e decide nomes sugeridos; o motor de bytes é `transport.rs`, chamado pelo worker. As duas rotas têm restrições próprias e a refatoração não deve igualar políticas de segurança por semelhança de código.

| Faixa em `http_metadata.rs` | Responsabilidade | Risco e fronteira proposta |
| --- | --- | --- |
| 1–295 | Imports, FFI WinHTTP, `MetadataError`, `MetadataOptions`, `ProbeMethod`, `HttpMetadata`, handles `Internet` e erros | Alto para FFI e `Drop`; manter tipos públicos e contratos. |
| 296–829 | URL, resolução DNS, limite global, contexto, classificação de endereços IPv4/IPv6 e validação de redirecionamentos | Alto; separar o bloco coerente de políticas com seus testes, sem alterar resoluções, prazo, endereços ou regras de origem. |
| 830–929 | Parsing de cabeçalhos, resposta e consultas WinHTTP | Parsing puro como primeiro candidato; consultas e handles permanecem na camada WinHTTP. |
| 930–1095 | Eventos assíncronos, registro global de callbacks, `AsyncSubscription`, `PreAuthSlot`, liberação | Muito alto; manter identidade de callbacks, RAII, tempo de vida e cancelamento. Mover como unidade posteriormente. |
| 1096–1315 | Credenciais temporárias do proxy local, comparação, parsing de cabeçalhos e leitura/escrita limitada | Alto; preservar autenticação, limites, tempo máximo, cabeçalhos encaminhados e remoção de credenciais. |
| 1316–1865 | Winsock, conexão ao IP fixado, relay, validação de autoridade e ciclo do proxy | Muito alto; manter proprietário dos sockets, fechamento, cancelamento, mapeamento de erros, timeout e binding local. |
| 1866–2264 | `send_once`, `build_metadata`, `probe_with_context`, `probe_http_metadata` | Muito alto; coordenador de todos os blocos. Preservar a sequência de validação/HEAD/GET, prazos e tratamento de resposta. |
| 2265–2325 | `first_valid_content_disposition`, URL utilizável, `resolve_filename` | Candidato inicial junto de testes de nome, preservando chamadas de `http_filename` e `browser_bridge::valid_filename`. |
| 2326–fim | Testes rev4 e testes internos | Manter cobertura e acesso às funções privadas, documentar antes de alterar escopo. |

### Contrato com a interface

`refresh_confirmation_metadata` solicita a consulta a `MetadataService`; os workers consultam a sonda e entregam `MetadataResult`. `ConfirmationMetadata::matches` valida chave, geração, job, URL e deadline. `poll_confirmation_metadata` decide a atualização do destino da janela. O fluxo precisa manter cancelamento de consultas antigas e impedir a sobrescrita de decisões manuais. A meia dúzia de funções de resultado e destino deve ser tratada como um conjunto e não confundida com a recuperação de bytes do motor HTTP.

### Estratégia para o item 07

Começar por parsing de respostas e resolução de nomes. Após uma regressão, isolar regras de URL e classificação de IP com testes. A divisão de WinHTTP assíncrono e proxy fixado fica por último, mantendo o ciclo de recursos intacto e `probe_http_metadata` como entrada. Evitar deduplicar `wide`, `check`, tratamento de headers ou Base64 com `transport` sem comparar os contratos e os binários que incluem esses arquivos.

Testes de DNS lento, limite de resoluções concorrentes, redirecionamentos, classes de endereço, cancelamento, callback, Winsock, proxy local, nomes e serviço de metadados são a proteção dessa fronteira. Os testes em `http_metadata_rev4_tests.rs` devem permanecer ativos. O baseline completo está no [cronograma](CRONOGRAMA-0.2.3.md).

## 5. Extensões, build e preservação de contratos

- `browser-extension/background.js` coordena eventos, captura, preferências e encaminhamento ao Native Messaging. `capture.js`, `context-menu.js` e `panel-policy.js` são auxiliares carregados por `importScripts` no worker Chromium e como scripts ordenados na geração Firefox. `download-panel.js`, `keyboard-override.js`, `page-scan.js`, `player-sources.js` e `popup.js` atendem as páginas e a configuração. Conferir caminhos e ordem no manifesto antes de qualquer movimentação.
- `scripts/build-firefox-extension.cjs` gera o manifesto e a variante Firefox a partir da extensão compartilhada. Alterações de organização exigem comparar os conteúdos gerados, IDs e permissões, além de verificar o ZIP com `manifest.json` na raiz e caminhos com `/`.
- `packaging/FlowDM-v022.iss`, `packaging/BrowserSetup.cs`, `packaging/NativeHostRegistration.cs`, `scripts/package-v022.ps1` e `scripts/build-help-v022.cjs` compõem o empacotamento atual. Há scripts/instaladores versionados históricos; evitar reorganizá-los sem inventário das dependências, referências e formatos de pacote.
- `scripts/check-locales.cjs` inspeciona arquivos `ui*.rs` diretamente em `src/`. Se a divisão futura introduzir subdiretórios ou outros nomes, atualizar a descoberta da validação para não excluir textos silenciosamente e demonstrar que a cobertura continua completa.

## 6. Pontos de controle

| Etapa | Evidência mínima além do baseline |
| --- | --- |
| 03 — formatação | Rustfmt sem diferenças; revisar diff sem whitespace e preservar arquivos locais anteriores. |
| 04–05 — UI | Compilar todos os binários, regressões de colunas/seleção/diálogos, catálogos e controles; avaliação manual em tema claro/escuro, DPI e redimensionamento. |
| 06 — persistência e filas | Compatibilidade de catálogo, dados legados, pausas, limites, quota e retomada; preservar descritores e erros de corrupção. |
| 07 — metadados | Testes de sonda, DNS, redirect, cancelamento, proxy, nome e coordenação de jobs de confirmação. |
| 08 — HTTP | Testes de HTTP/HTTPS, Range, SHA-256, retomada renovada, credenciais e proxy, validação de parciais, fila/limites. |
| 09 — Torrent | Metadados e seleção, sessão e peers, recuperação de catálogo e encerramento/remoção de tarefas. |
| 10–11 — extensões e build | Testes Node, host real, helper/instalador, catálogos e conferência de pacotes dos quatro navegadores. |
| 12–14 — consolidação | Confirmar uso em todos os binários, repetir a matriz completa e validar atualização sobre 0.2.2 na VM. |

Próximo passo após aprovação: item 03, delimitar a normalização de formatação com base no resultado registrado no item 01. A divisão efetiva de `ui.rs` começa somente no item 04.

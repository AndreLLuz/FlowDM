# Arquitetura do FlowDM após a refatoração 0.2.3

Referência técnica da árvore local no commit `4189cc7` (item 12 aprovado). A versão pública de referência e a versão nos binários e manifestos continuam sendo a prévia experimental 0.2.2. A regressão automatizada do item 14 foi concluída com a correção de empacotamento descrita na seção 9. A refatoração 0.2.3 aguarda a validação da atualização em máquina virtual. O FlowDM — gerenciador de downloads é disponibilizado para Windows 10 e 11 (x64), sob licença MIT. Linux e macOS são planos futuros.

O [mapa inicial do item 02](ARQUITETURA-0.2.2-REFATORACAO.md) registra a estrutura original. O [cronograma 0.2.3](CRONOGRAMA-0.2.3.md) conserva os diffs, evidências de testes e decisões de cada etapa. Este documento descreve as responsabilidades e os contratos atuais, com análise estática do código e dos pacotes locais já gerados.

## 1. Composição dos executáveis

| Entrada | Papel |
| --- | --- |
| [`src/main.rs`](../src/main.rs) | Aplicativo Win32. Declara os módulos e chama `ui::run()` no Windows. |
| [`src/bin/fluxodm-native-host.rs`](../src/bin/fluxodm-native-host.rs) | Processo Native Messaging, com `browser_bridge`, `browser_ipc` e `browser_rules` compartilhados por `#[path]`. |
| [`src/bin/fluxodm-fetch.rs`](../src/bin/fluxodm-fetch.rs) | Auxiliar experimental de transferência por linha de comando. Compartilha `transport` e `volume_quota` por `#[path]`. |
| [`src/bin/fluxodm-torrent-fixture.rs`](../src/bin/fluxodm-torrent-fixture.rs) | Fixture auxiliar para testes Torrent. |
| [`Cargo.toml`](../Cargo.toml), [`build.rs`](../build.rs), [`app.manifest`](../app.manifest) | Dependências, metadados de compilação e manifesto Windows. |
| [`packaging/BrowserSetup.cs`](../packaging/BrowserSetup.cs) e [`packaging/NativeHostRegistration.cs`](../packaging/NativeHostRegistration.cs) | Helper Windows `FluxoDM-Browser.exe` para registro da integração. É compilado por C# no empacotamento. |

A decomposição é principalmente física, por `include!`. Os fragmentos são compilados no mesmo módulo Rust do arquivo principal e compartilham tipos, imports e acesso privado. Há também módulos filhos de testes e recursos. A árvore possui múltiplos binários, sem um `lib.rs` central. Uma mudança em caminhos, imports, visibilidade ou código compartilhado precisa ser validada em todos os alvos.

| Arquivo principal | Linhas no item 02 | Linhas após o item 12 |
| --- | ---: | ---: |
| `ui.rs` | 11.165 | 1.353 |
| `http_metadata.rs` | 5.254 | 181 |
| `transport.rs` | 2.265 | 109 |
| `engine.rs` | 452 | 243 |
| `metadata_service.rs` | 1.396 | 298 |
| `queues.rs` | 1.209 | 418 |
| `ui_persistence.rs` | 1.480 | 114 |
| `torrent.rs` | 1.892 | 103 |
| `ui_torrent.rs` | 2.052 | 145 |
| `torrent_registry.rs` | 482 | 83 |
| `browser_bridge.rs` | 906 | 32 |
| `browser_ipc.rs` | 298 | 81 |
| `browser_rules.rs` | 1.174 | 114 |

As contagens comparam os arquivos principais nas árvores locais `3e5fdd3` e `4189cc7`. As responsabilidades extraídas estão nos fragmentos, portanto a redução das linhas de um arquivo principal não representa a remoção da respectiva funcionalidade.

## 2. Mapa geral de responsabilidades

```mermaid
flowchart TD
    Browser[Extensões MV3] --> Host[fluxodm-native-host]
    Host --> Bridge[browser_bridge]
    Bridge --> IPC[browser_ipc]
    Bridge <--> Rules[browser_rules]
    IPC --> UI[ui / App / loop Win32]
    Rules <--> UI
    UI --> Win[win32]
    UI --> Metadata[metadata_service]
    Metadata --> Probe[http_metadata]
    Metadata --> Names[http_filename]
    Probe --> Names
    Probe --> Bridge
    UI --> Worker[engine / Worker]
    Worker --> Transport[transport / WinHTTP]
    Worker --> Quota[volume_quota]
    Transport --> Quota
    UI --> Model[model]
    UI --> Queues[queues]
    Queues --> Model
    UI --> Torrent[torrent / librqbit]
    UI --> Registry[torrent_registry]
    Registry --> Torrent
    Registry --> Model
    UI --> Disk[Catálogo e configurações]
    Transport --> Partial[Parcial e descritor HTTP]
    Torrent --> TorrentFiles[Arquivos e marcador Torrent]
    Registry --> Disk
```

As setas representam a coordenação e dependências principais. `browser_ipc` também usa o enquadramento de mensagens de `browser_bridge`, as regras usam seus validadores e a sonda de metadados usa a validação de nome da ponte. Os testes de integração consultam outros módulos e podem acrescentar referências que não pertencem ao fluxo de produção.

## 3. Camada Win32 e estado da interface

[`ui.rs`](../src/ui.rs) conserva `App`, `APP`, a entrada `run`, o procedimento de janela `proc` e a coordenação de mensagens. `ui_commands.rs` concentra `command` e `notify`. `model.rs` define tarefas, estados de transferência e motivos de pausa, enquanto `win32.rs` reúne os tipos e as declarações das APIs nativas. O loop de UI faz polling de IPC, metadados, HTTP e Torrent, atualiza a lista e executa o tick das filas. Os workers enviam resultados e eventos por canais, com controles próprios de transferência.

| Família | Arquivos em `src/` e responsabilidades |
| --- | --- |
| Criação e aparência | `ui_windows.rs`, `ui_native_dialogs.rs`, `ui_controls.rs`, `ui_dpi.rs`, `ui_fonts.rs`, `ui_theme.rs`, `ui_bidi.rs`, `ui_tooltips.rs`, `ui_menu_style.rs`, `ui_drawing.rs`, `ui_paint.rs`, `ui_subclasses.rs`. Janelas, fontes, controles, tema, DPI e desenho. |
| Tela principal | `ui_main_menu.rs`, `ui_main_list.rs`, `ui_main_actions.rs`, `ui_categories.rs`, `ui_columns.rs`, `ui_column_sort.rs`, `ui_find_speed.rs`, `ui_tray.rs`. Menus, categorias, ordenação, seleção, busca, velocidade e bandeja. |
| Diálogos e operações | `ui_download_dialogs.rs`, `ui_completion_dialog.rs`, `ui_properties.rs`, `ui_progress.rs`, `ui_file_actions.rs`, `ui_duplicate.rs`, `ui_delete.rs`, `ui_browser_warning.rs`, `ui_clipboard.rs`. Entrada de URL, confirmação, progresso, conclusão, atualização de endereço, exclusão e captura. |
| Preferências | `ui_options_window.rs`, `ui_options_browser.rs`, `ui_options_storage.rs`, `ui_options_transfer.rs`, `ui_settings.rs`, `ui_browser_rules.rs`. Abas, persistência e regras compartilhadas. |
| Idioma, ajuda e manutenção | `ui_i18n.rs`, `ui_localized_dialogs.rs`, `ui_help.rs`, `ui_support.rs`, `ui_update.rs`, `ui_shutdown_startup.rs`, `ui_single_instance.rs`. Catálogos, ajuda, apoio, atualização, encerramento e instância única. |
| Orquestração HTTP | `ui_confirmation_metadata.rs`, `ui_http_jobs.rs`, `ui_http_poll.rs`, `ui_transfer_limits.rs`. Nome/destino, início, pausa, retomada, eventos, taxa e limites. |
| Filas e histórico | `ui_queues.rs`, `ui_queue_dispatch.rs`, `ui_queue_persistence.rs`, `ui_persistence.rs`, `ui_catalog_codec.rs`, `ui_catalog_file.rs`, `ui_catalog_restore.rs`. Ligação das tarefas aos motores e recuperação da sessão. |
| Torrent | `ui_torrent.rs` e os componentes descritos na seção 6. |

Esta divisão conserva o estado compartilhado de UI e seus IDs Win32. Mudanças futuras de ownership, de sincronização, de layout ou de IDs exigem sua própria verificação de comportamento. Os 39 catálogos são usados em conjunto com os recursos de idioma e a ajuda offline. `scripts/check-locales.cjs` verifica os arquivos `ui*.rs` diretamente em `src/` e precisa acompanhar qualquer mudança futura dessa disposição.

## 4. Metadados HTTP e nome sugerido

Fluxo de confirmação de download:

1. A interface recebe uma URL e chama `refresh_confirmation_metadata` em `ui_confirmation_metadata.rs`, enviando a solicitação ao `MetadataService`.
2. `metadata_service.rs` define os contratos de requisição e resultado. `metadata_scheduler.rs` organiza fila limitada, debounce, cancelamento, single-flight por URL normalizada e cache curto. `metadata_worker.rs` executa a sonda. A configuração padrão tem dois workers, dois trabalhos simultâneos, 64 pendências, cache de 30 segundos e debounce de 500 ms.
3. `probe_http_metadata` consulta metadados em `http_metadata.rs`, usando HEAD e fallback GET com Range sob condições previstas. `http_filename.rs` decide o nome com os headers e URLs aceitos.
4. `poll_confirmation_metadata` só aplica resultados que correspondem à janela, URL, geração, job e prazo atuais. O nome ou destino decidido manualmente é preservado.

| Componente | Responsabilidade |
| --- | --- |
| `http_metadata_winhttp_ffi.rs`, `http_metadata_handles.rs` | APIs WinHTTP, posse de handles e tratamento de erros. |
| `http_metadata_url.rs`, `http_metadata_dns.rs`, `http_metadata_origin.rs` | URL, DNS, classificação de origem, limites de resolução e redirecionamentos. |
| `http_metadata_headers.rs`, `http_metadata_names.rs` | Headers e decisão de nome. |
| `http_metadata_async.rs` | Callbacks, inscrição de operações assíncronas e cancelamento. |
| `http_metadata_proxy_auth.rs`, `http_metadata_proxy_io.rs`, `http_metadata_winsock.rs`, `http_metadata_proxy.rs` | Autenticação temporária, limites de I/O, sockets e proxy local para conexão ao endereço validado. |
| `http_metadata_request.rs`, `http_metadata_probe.rs` | Execução de requisições e coordenação da sonda. |
| `http_filename_disposition.rs`, `http_filename_mime.rs`, `http_filename_sanitize.rs` | Content-Disposition, MIME, saneamento e classificação de nomes. |

O caminho de metadados conserva o prazo total, classificação IPv4/IPv6, controle de resolução concorrente, validação de cada redirecionamento, conexão ao IP validado, cancelamento e descarte de respostas obsoletas. `http_metadata_tests.rs`, `http_metadata_rev4_tests.rs`, `http_filename_tests.rs` e `metadata_service_tests.rs` cobrem esses contratos. A sonda de nomes e o transporte de bytes possuem políticas próprias de segurança e ciclos de vida distintos.

## 5. Motor HTTP/HTTPS, pausa e retomada

`ui_http_jobs.rs` entrega os parâmetros de cada tarefa para `engine::Worker`. `engine.rs` define o contrato de eventos e inicia workers, e `engine_worker.rs` coordena transferência, retries, resultados e controle. `ui_http_poll.rs` recebe snapshots, mudanças de taxa e estado final. O estado de transferência pertence ao worker enquanto ativo e retorna à interface para persistência ou retomada quando necessário.

| Arquivos em `src/` | Responsabilidade |
| --- | --- |
| `transport_winhttp.rs`, `transport_request_options.rs`, `transport_request.rs`, `transport_redirects.rs`, `transport_validators.rs` | WinHTTP, requisições, proxy, credenciais, redirecionamentos e validação das respostas. |
| `transport_paths.rs`, `transport_state.rs`, `transport_publish.rs` | Caminhos, posse exclusiva do parcial, criação e reabertura, publicação final e data do servidor. |
| `transport_control.rs`, `transport_stream.rs`, `transport_legacy_download.rs` | Pausa/cancelamento, limites, leitura de fluxo único e caminho auxiliar legado usado pelo fetch. |
| `transport_segmented.rs`, `transport_range_probe.rs`, `transport_range_worker.rs`, `transport_renewed_link.rs` | Divisão e sonda de Range, trabalhadores por faixa e validação do novo endereço. |
| `transport_persistence.rs`, `transport_recovery_codec.rs`, `transport_recovery_validation.rs`, `transport_recovery_state.rs` | Descritores de retomada, codec, fingerprint, checkpoints e reabertura. |
| `server_connections.rs`, `server_location.rs`, `volume_quota.rs` | Conexões por servidor, localização aproximada e quota de volume. |

A transferência usa WinHTTP e a validação de certificado do sistema. Ao criar um parcial, o caminho é validado e o arquivo é aberto exclusivamente sem sobrescrever outro. Quando existe descritor, a recuperação valida a representação e as faixas, o tamanho, o fingerprint e, conforme as preferências existentes, a data de gravação. Um parcial não vazio sem confirmação suficiente é preservado e recusado. O item 12 compartilhou a inicialização dos estados vazios sem mudar essas condições.

Ao retomar com endereço renovado, `transport_renewed_link.rs` exige recurso compatível, ETag forte, status 206, Content-Range, tamanho e codificação esperados. Compara remotamente cada prefixo já confirmado com os bytes locais antes de prosseguir para gravação. Uma rejeição conserva o parcial. A publicação final só ocorre depois da conclusão. `engine_network_tests.rs`, `engine_combination_tests.rs`, `transport_tests.rs`, `transport_segmented_tests.rs`, `transport_persistence_tests.rs` e `ui_catalog_tests.rs` verificam fluxo único/segmentado, quota, recuperação, erro e integridade.

## 6. Torrent e Magnet

`torrent.rs` é o adaptador para librqbit 9.1.0 com runtime Tokio. `torrent_source.rs` trata fontes e identidade, `torrent_paths.rs` protege os destinos e o marcador, `torrent_limits.rs` controla taxas e slots/peers, `torrent_worker.rs` fornece o contrato de worker, `torrent_session.rs` coordena sessão e operações assíncronas e `torrent_stall.rs` monitora falta de progresso.

Na interface, `ui_torrent.rs` conserva `TorrentJob` e a integração com os estados de tarefa e a fila. Os fragmentos `ui_torrent_commands.rs`, `ui_torrent_start.rs`, `ui_torrent_pause_resume.rs`, `ui_torrent_poll.rs` e `ui_torrent_remove.rs` tratam eventos e ações. `ui_torrent_window.rs`, `ui_torrent_layout.rs`, `ui_torrent_view.rs`, `ui_torrent_content.rs` e `ui_torrent_history.rs` cuidam da apresentação. `ui_torrent_persistence.rs` traduz a sessão para o histórico separado.

O fluxo **Ler e iniciar** começa com leitura de metadados (`list_only`). O worker emite `Event::Prepared` e a interface apresenta os arquivos. A transferência usa `Command::Start` com a seleção explícita e os limites aplicáveis. Pausa e retomada usam os comandos e confirmações do worker. A recuperação valida o destino e a identidade associados ao marcador `.fluxodm-torrent-v009` e restaura a seleção a partir do registro (`torrent_registry.rs` e `torrent_registry_codec.rs`). A exclusão utiliza os caminhos e a identidade pertencentes à tarefa. Os eventos também sustentam o estado de parada na remoção, incluindo a correção do piscar de 99,99%.

Os testes em `torrent_tests.rs`, `torrent_transfer_tests.rs`, `torrent_registry_tests.rs` e `ui_torrent_remove_tests.rs` cobrem seleção, peças, peers, pausa, recuperação e exclusão. A fila e a UI continuam integrando HTTP e Torrent sem unificar os formatos de recuperação de cada protocolo.

## 7. Filas, dados persistidos e encerramento

`queues.rs` reúne as categorias, filas e planejamento. `queues_persistence.rs` contém o codec e `queues_schedule.rs` trata horários. `ui_queue_dispatch.rs` coordena pedidos de início/parada, slots disponíveis, tarefas pendentes e motivos de pausa. A UI usa `volume_quota.rs`, `ui_transfer_limits.rs` e `server_connections.rs` ao aplicar limites e equilibrar transferências.

A raiz dos dados é `%LOCALAPPDATA%\FluxoDM-Chat` na instalação normal (com diretório temporário como fallback quando a variável não existe). A presença de `portable.flag` junto ao executável seleciona `Data` na mesma pasta. Os caminhos de destino dos downloads são absolutos.

| Arquivo ou recurso | Formato e responsabilidade |
| --- | --- |
| `downloads-v1.dat` | Histórico HTTP, magic `FLUXCA05`, versão de gravação 8, leitura das versões 1 a 8. `ui_catalog_codec.rs`, `ui_catalog_file.rs`, `ui_catalog_restore.rs`. |
| `.part` e `<destino>.fluxresume` | Dados parciais e descritor HTTP, magic `FLUXRS05`, versão de gravação 2. O parcial pode ficar na pasta temporária configurada. `transport_persistence.rs` e seus componentes. |
| `queues-v1.dat` | Filas/categorias, magic `FLUXQ006`, versão de gravação 2, leitura da versão 1 e 2. `queues_persistence.rs`. |
| `torrents-v1.dat` | Registro Torrent identificado por `FLUXTO09`, JSON encapsulado e validado, incluindo origem, seleção, progresso, hash e motivos de pausa. `torrent_registry_codec.rs`. |
| `.fluxodm-torrent-v009` | Marcador no diretório de destino Torrent, vincula a tarefa à origem para recuperação e operações seguras. `torrent_paths.rs`. |
| `options-v1.dat`, `download-preferences.dat`, `font-v1.dat` | Preferências do aplicativo e formatos versionados de `ui_settings.rs`. |
| `download-proxy.dat`, `site-credentials.dat` | Preferências e credenciais protegidas pelo Windows (DPAPI), fora do catálogo HTTP. |
| `download-quota-v1.json`, `download-limits.json` | Contabilidade e configuração da quota. `volume_quota.rs`. |
| `browser-exclusions.json`, `browser-ui-preferences.json`, `special-key-settings.json` | Regras de captura, painéis e teclas especiais. Compartilhados entre aplicação e host nativo. |
| `custom-save-categories.json`, `save-category-overrides.json`, `temporary-folder.txt` | Categorias de destino, substituições de caminhos e pasta temporária configurada. `ui_options_storage.rs`, `ui_categories.rs` e `ui_settings.rs`. |
| `columns-v1.dat`, `main-window.json`, `tray-style-v1.dat` | Colunas, geometria da janela principal e preferências de bandeja. |
| `duplicate-download-policy.json`, `download-replacements.json`, `delete-list-confirmation.json` | Políticas de duplicidade, substituição e confirmação de exclusão da lista. |
| `double-click-action.txt`, `manual-download-user-agent.txt`, `sound-events.json`, `check-updates-at-startup.txt` | Preferências de interação, User-Agent, sons e busca de atualizações. |

As gravações críticas têm validação, limites e mecanismos de substituição dos arquivos temporários. O mutex `Local\FluxoDM-Chat-Persistence-v1`, mantido por `ui_single_instance.rs`, protege o acesso exclusivo ao histórico entre instâncias. O catálogo HTTP inválido bloqueia gravação até a situação ser tratada, preservando o original. O descritor de HTTP sincroniza o parcial e grava metadados relacionados à representação. O encerramento em `ui_shutdown_startup.rs` solicita parada das operações, preserva os motivos de pausa e aguarda os workers. `finish_persisted_shutdown`, em `ui_persistence.rs`, grava histórico, filas, torrents e configurações e comunica falhas. O instalador usa o comando de saída do aplicativo para atualizar arquivos. A retomada da fila distingue pausa manual e encerramento.

## 8. Captura de navegador e Native Messaging

`browser-extension/manifest.json` declara MV3, versão 0.2.2, permissões, scripts de conteúdo e o carregador Chromium `background.js`. O carregador importa `capture.js`, `context-menu.js`, `panel-policy.js` e oito componentes na ordem abaixo. O gerador Firefox deriva dessa mesma ordem os scripts clássicos no manifesto e conserva a identidade `flowdm@andrelluz.github.io` com a permissão adicional `webRequestBlocking`.

| Ordem | Arquivo `browser-extension/` | Função |
| ---: | --- | --- |
| 1 | `background-host.js` | Preferências e regras, mensagens ao host, timeouts e migração. |
| 2 | `background-handoff.js` | Cache de cabeçalhos autorizados Google e envio do link. |
| 3 | `background-history-menu.js` | Histórico de candidatos, eventos de instalação/início e menu de contexto. |
| 4 | `background-downloads.js` | Captura automática, concorrência, pausa/cancelamento do download do navegador e teclas especiais. |
| 5 | `background-firefox.js` | Captura antecipada de anexos em respostas HTTP do Firefox. |
| 6 | `background-download-events.js` | Eventos de download, observação e caminhos de fallback. |
| 7 | `background-action.js` | Estado e ação do ícone. |
| 8 | `background-messages.js` | Mensagens internas autorizadas, opções, painéis e intenções de captura. |

`player-sources.js`, `keyboard-override.js`, `download-panel.js`, `page-scan.js` e `popup.js` atendem às páginas, às teclas, à apresentação de mídias diretas e às opções. Conteúdo protegido e fontes não suportadas são filtrados pelas políticas existentes. A captura automática só cancela o download nativo após confirmação positiva do host, mantendo caminhos de retomada/fallback em caso de falha. A captura antecipada Firefox trata anexos explícitos elegíveis. A captura pelo menu de contexto é coordenada pelo mesmo host.

**Protocolo:** `browser_bridge_framing.rs` lê/escreve comprimento de 4 bytes little-endian e JSON, com limite de 65.536 bytes. A versão de mensagem é 1, independente da versão do aplicativo. `browser_bridge_protocol.rs` despacha as operações autorizadas. `browser_bridge_validation.rs` valida origem, URL, nome e payload local, e `browser_bridge_delivery.rs` encaminha o pedido para a UI ou aciona a inicialização do aplicativo. `browser_bridge_host.rs` identifica o manifesto/origem e executa o loop do host.

`browser_ipc_local.rs` implementa o canal local por named pipe, com identificação do processo e imagem da instalação. O aplicativo recebe o pedido na thread da UI e aplica a confirmação. `browser_rules.rs` e seus componentes (`browser_rules_validation.rs`, `browser_rules_migration.rs`, `browser_rules_storage.rs`, `browser_rules_matching.rs`, `browser_rules_ui_preferences.rs` e `browser_rules_special_keys.rs`) validam, compartilham e persistem as preferências, incluindo escrita protegida por comparação do estado anterior. O módulo `browser_registration.rs` e os arquivos C# de empacotamento mantêm o registro por usuário.

O nome interno do host é `br.com.fluxodm.bridge`. Chrome, Brave e Opera usam o registro Chromium compartilhado, Edge usa seu registro separado e Firefox usa `native-host-firefox.json` e o registro Mozilla. Os IDs aceitos incluem o ID de desenvolvimento e os IDs de loja Chrome/Edge, além do ID Firefox. Os valores persistidos e os caminhos dos manifestos são contratos de compatibilidade.

## 9. Build, packaging e testes

| Ponto de entrada | Uso |
| --- | --- |
| [`scripts/test-regression.ps1`](../scripts/test-regression.ps1) | Matriz local completa e build Release dos quatro binários. Rodar do projeto com `pwsh -NoProfile -File scripts/test-regression.ps1`. |
| [`scripts/build-help-v022.cjs`](../scripts/build-help-v022.cjs) | Gera ajuda offline a partir dos manuais português e inglês e copia para o destino Release quando indicado. |
| [`scripts/build-firefox-extension.cjs`](../scripts/build-firefox-extension.cjs) | Copia a extensão compartilhada e gera o manifesto Mozilla e sequência de scripts. |
| [`scripts/package-v022.ps1`](../scripts/package-v022.ps1) | Entrada atual do empacotamento. Preserva parâmetros e utiliza os sete componentes de `scripts/package-v022/`. Valida os binários, prepara a área de distribuição e gera os artefatos. |
| [`packaging/FlowDM-v022.iss`](../packaging/FlowDM-v022.iss) | Instalador Inno Setup, opções, atualização e registro. O script de empacotamento cria uma configuração temporária com o diretório de saída escolhido. |

O fluxo utiliza Cargo para o aplicativo e o host, Node para ajuda/extensões, o compilador .NET do Windows para o helper e Inno Setup para o instalador. No item 14, a geração Firefox passou a ocorrer dentro do stage compartilhado com o instalador, na pasta browser-extension-firefox. O ZIP de loja e o ZIP portátil são conferidos contra os mesmos arquivos desse stage. O gravador comum de ZIP usa caminhos com barras normais para todos os navegadores. A versão 0.2.2 de referência gera instalador, portátil, quatro ZIPs de loja, notas e `SHA256SUMS.txt`. `-PortableOnly` gera os ZIPs sem executar a etapa do instalador. `-TargetDirectory` permite uma pasta de saída nova e a guarda de sobrescrita protege os pacotes existentes. Scripts e instaladores históricos foram preservados. O workflow GitHub Actions manual existente contém caminhos de releases mais antigos, até 0.1.3. A arquitetura atual usa os pontos de entrada locais acima para 0.2.2.

A matriz foi repetida no item 14 fora do sandbox: 513 testes Rust (393 + 84 + 36), 13 testes Node, captura e concorrência, host Firefox real, 68 verificações de registro, helper/instalador, 39 catálogos com 677 chaves e sete novas verificações de registro em memória a partir do pacote real extraído. O novo teste scripts/test-package-v022.ps1 integra a suíte. Todos passaram, assim como a build Release. Permanecem os 17 avisos do host nativo sobre código compartilhado utilizado pelo aplicativo principal. O executável principal não apresentou os 10 avisos anteriores.

| Alteração futura | Cobertura a repetir |
| --- | --- |
| UI, tema, DPI, idioma, controles | Testes de UI e catálogos, avaliação manual do tema, escala, redimensionamento e diálogos. |
| Persistência, filas e limites | Catálogos antigos, descritores corrompidos, prioridades, pause/resume, quota e recuperação após fechamento. |
| HTTP e metadados | Sondas, nomes, DNS/redirect, proxy, credenciais, limites, testes de integridade e endereço renovado. |
| Torrent | Metadados e seleção, peças, sessão, pausa, retomada, remoção e recuperação. |
| Extensões, host, pacote | `tests/*.test.cjs`, `scripts/test-browser-capture-rules.cjs`, `scripts/test-browser-download-races.cjs`, `scripts/test-firefox-host.cjs`, scripts de registro/instalador, comparação dos artefatos e teste real do usuário. |

### Pontos de verificação para o item 14

- A validação de atualização da versão pública 0.2.2 ocorreu na VM na etapa anterior. A atualização com a árvore refatorada ainda precisa desse teste final, com preservação de histórico, tarefas pausadas, arquivos e preferências.
- A revisão do item 13 identificou ausência da pasta Mozilla no stage, comprovada nos ZIPs locais de `target/flowdm-v022-release/package` e `target/flowdm-v022-item11-after-85779a8a/package`. Corrigida no item 14: a geração ocorre em `scripts/package-v022/stage-portable.ps1` e inclui a pasta `browser-extension-firefox` exigida pelo helper. `firefox-extension.ps1` verifica a igualdade de cada arquivo dessa pasta com os ZIPs portátil e de loja. O Inno Setup 6.7.3 confirmou a compressão dos 23 arquivos da variante. A validação de pacote real com registro em memória passou. Pendente a instalação na VM com a opção Firefox selecionada e a captura real.
- A rejeição anterior do Opera por barras invertidas motivou o uso do gravador de ZIP comum com caminhos que usam `/`. As verificações do item 14 passaram em PowerShell 7.6.9 e Windows PowerShell 5.1. Os quatro ZIPs do instalador de teste foram verificados com `manifest.json` na raiz, caminhos normais e arquivos esperados. A aceitação/moderação nas lojas segue uma etapa independente.

## 10. Continuidade

As mudanças de estrutura e as evidências por etapa permanecem no cronograma. Este mapa é a referência técnica da árvore após o item 12. Atualizações futuras da arquitetura devem descrever o comportamento observável, manter a distinção entre estado local e release pública, atualizar os caminhos quando houver novas extrações e registrar as verificações que sustentam mudanças de contratos. A conclusão da 0.2.3 depende do item 14.

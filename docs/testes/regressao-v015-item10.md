# Regressão da versão 0.1.5 — item 10

## Base automatizada

Execução fora do isolamento pelo Desktop Commander local, na branch `work/extensions-0.1.5`, HEAD `460e63c`. Resultados manuais fornecidos pelo André registrados nas tabelas abaixo.

| Comando/alvo | Total | Aprovados | Falhos | Ignorados | Duração |
|---|---:|---:|---:|---:|---:|
| `cargo test --locked` — `fluxodm` | 288 | 286 | 0 | 2 | 32,07 s |
| `cargo test --locked` — `fluxodm-fetch` | 64 | 64 | 0 | 0 | 5,54 s |
| `cargo test --locked` — `fluxodm-native-host` | 26 | 26 | 0 | 0 | 0,84 s |
| `cargo test --locked` — `fluxodm-torrent-fixture` | 0 | 0 | 0 | 0 | incluído na execução |
| **Suíte completa** | **378** | **376** | **0** | **2** | **39,05 s** |

Os dois testes ignorados são fixtures locais de Torrent, que exigem executável e `FLUXODM_FIXTURE_ROOT`.

| Teste focado | Resultado observado | Evidência/observações |
|---|---|---|
| `node scripts/test-browser-capture-rules.cjs` | PASS | Tamanho mínimo/desconhecido, extensões editáveis, migração, exceções e captura manual |
| `node scripts/test-browser-download-races.cjs` | PASS | Corridas de cancelamento, tratamento de lastError e envio manual |
| `cargo test --locked --bin fluxodm-native-host` | 26 aprovados, 0 falhas, 0 ignorados; 0,84 s | Origem, framing, regras, IPC local e cold start |

## Brave

| Caso | Resultado esperado | Resultado observado | Evidência/observações | Aprovado |
|---|---|---|---|---|
| Captura e download completo | Confirmação no FlowDM e arquivo completo | Aprovado; download completo de 11,042 MB | Teste manual do André | Sim |
| Cancelamento | Nenhum dos dois baixa; sem erro na extensão | Aprovado | Teste manual do André; botão Erros não voltou | Sim |
| FlowDM fechado | FlowDM abre e apresenta confirmação | Aprovado | Fechado totalmente, fora da bandeja; cold start abriu o programa | Sim |
| Tamanho mínimo | Com mínimo 20 MB, arquivo de ~11 MB fica no Brave; com 0 MB, captura volta | Aprovado | 20 MB devolveu o arquivo ao Brave; restaurar 0 MB restabeleceu captura | Sim |
| Lista de exceções | Padrão/domínio excluído não é capturado | Evidência aprovada nos itens 06/07; não repetido | Validação manual anterior | Evidência anterior |
| Tipos de arquivos | Lista alfabética e JXL visíveis; tipos configurados capturam | Evidência aprovada nos itens 06/07; não repetido | Validação manual anterior | Evidência anterior |

## Google Chrome

| Caso | Resultado esperado | Resultado observado | Evidência/observações | Aprovado |
|---|---|---|---|---|
| Captura e download completo | Confirmação no FlowDM e arquivo completo | Aprovado | Teste manual do André | Sim |
| Cancelamento | Nenhum dos dois baixa; sem erro na extensão | Aprovado | Teste manual do André; sem erro na extensão | Sim |
| FlowDM fechado | FlowDM abre e apresenta confirmação | Não executado | Não informado neste teste manual | Pendente |
| Tamanho mínimo | Com mínimo 20 MB, arquivo de ~11 MB fica no Chrome; com 0 MB, captura volta | Não executado | Não informado neste teste manual | Pendente |
| Lista de exceções | Padrão/domínio excluído não é capturado | Evidência aprovada nos itens 06/07; não repetido | Validação manual anterior, sem repetir nesta rodada | Evidência anterior |
| Tipos de arquivos | Lista alfabética e JXL visíveis; tipos configurados capturam | Evidência aprovada nos itens 06/07; não repetido | Validação manual anterior, sem repetir nesta rodada | Evidência anterior |

## Microsoft Edge

| Caso | Resultado esperado | Resultado observado | Evidência/observações | Aprovado |
|---|---|---|---|---|
| Captura e download completo | Confirmação no FlowDM e arquivo completo | Aprovado | Teste manual do André | Sim |
| Cancelamento | Nenhum dos dois baixa; sem erro na extensão | Aprovado | Teste manual do André; sem erro na extensão | Sim |
| FlowDM fechado | FlowDM abre e apresenta confirmação | Não executado | Não informado neste teste manual | Pendente |
| Tamanho mínimo | Com mínimo 20 MB, arquivo de ~11 MB fica no Edge; com 0 MB, captura volta | Não executado | Não informado neste teste manual | Pendente |
| Lista de exceções | Padrão/domínio excluído não é capturado | Evidência aprovada nos itens 06/07; não repetido | Validação manual anterior, sem repetir nesta rodada | Evidência anterior |
| Tipos de arquivos | Lista alfabética e JXL visíveis; tipos configurados capturam | Evidência aprovada nos itens 06/07; não repetido | Validação manual anterior, sem repetir nesta rodada | Evidência anterior |

## Máquina virtual

| Caso | Resultado esperado | Resultado observado | Evidência/observações | Aprovado |
|---|---|---|---|---|
| Instalar 0.1.4 publicada e pausar uma tarefa | A tarefa fica pausada com progresso registrado | Feito antes da atualização; tarefa estava pausada em 11,09% | Teste manual do André na VM | Sim |
| Instalar pacote 0.1.5 por cima | Atualiza sem desinstalar a 0.1.4 | Aprovado; pacote 0.1.5 instalado por cima da 0.1.4 | Teste manual do André na VM | Sim |
| Preservação da tarefa | Tarefa pausada e progresso permanecem | A tarefa continuou pausada em 11,09% | Tarefa preservada após a atualização | Sim |
| Registro dos navegadores | Integrações esperadas permanecem coerentes | Não informado | O teste relatado não confirmou os valores do Registro | Pendente |
| Carregamento da extensão | Versão instalada da extensão aparece como 0.1.5 | A página de extensões da VM exibiu 0.1.5 | Comunicação e captura não foram relatadas neste caso da VM | Parcial |

## Artefatos isolados para teste manual

Na preparação inicial do item 10, antes do bump de versão, houve um build de teste em `target/item10-v015-regression/build-target/release` (48,63 s, então com recursos de versão 0.1.4). A pasta `target/item03-brave-build-0eff3ba/release` recebeu essa árvore para os testes manuais dos navegadores. Esse build foi substituído pelo pacote final local 0.1.5 do item 11.

| Arquivo | SHA-256 |
|---|---|
| `fluxodm.exe` | `C86E691A6A98B4F4704AAA7DE31A3BA65E36F92EACBED7A7597F5C11C04B975E` |
| `fluxodm-native-host.exe` | `FD84A8653AEDD08A2DF744F65B2BB0D4CDD6B84AD88B04F4B7C5A30A84A4176E` |
| Arquivos de `browser-extension` | 10 arquivos copiados; hashes conferidos um a um com a fonte |

Pacote final local: `target/flowdm-v015/package`. Instalador `FlowDM-Setup-0.1.5-x64.exe` (27.148.740 bytes), SHA-256 `11cc234c1a30ebe2303a24ba5e54ef2b5ea87c257afe29a56a91ce5f1f1f7318`; portátil `FlowDM-Portable-0.1.5-x64.zip` (11.738.222 bytes), SHA-256 `6d99d9f06fb11b0ee5ecb330770ae3b41cae82d1fc831a0985ecd56b376fe7da`. Os dois hashes conferem com `SHA256SUMS.txt`; o ZIP contém a extensão 0.1.5 e a ajuda pt-BR/en-US.

O FlowDM que estava usando a pasta isolada foi fechado pelo André antes da cópia. Nenhum processo foi encerrado por esta execução. Nenhuma chave do Registro foi alterada; o backup permanece preservado.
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
| Instalar 0.1.4 publicada e pausar uma tarefa | A tarefa fica pausada com progresso registrado | Roteiro pronto; execução pendente | Preparação para instalação por cima | Pendente |
| Instalar pacote 0.1.5 por cima | Atualiza sem desinstalar a 0.1.4 | Pendente | Justificado: pacote de teste 0.1.5 depende do item 11 | Pendente |
| Preservação da tarefa | Tarefa pausada e progresso permanecem | Pendente | Comparar antes/depois da instalação | Pendente |
| Registro dos navegadores | Integrações esperadas permanecem coerentes | Pendente | Brave/Chrome compartilham chave; Edge é separado | Pendente |
| Carregamento da extensão | Extensão abre e comunica com o FlowDM atualizado | Pendente | Confirmar ID e diretório carregado | Pendente |

## Artefatos isolados para teste manual

Build release compilado em `target/item10-v015-regression/build-target/release` em 48,63 s. O Cargo ainda declara versão 0.1.4 neste estágio; estes binários são de teste da árvore atual, não o pacote final 0.1.5.

Pasta atualizada: `target/item03-brave-build-0eff3ba/release`. Manifesto conferido: aponta para o host desta pasta e autoriza somente o ID oficial.

| Arquivo | SHA-256 |
|---|---|
| `fluxodm.exe` | `C86E691A6A98B4F4704AAA7DE31A3BA65E36F92EACBED7A7597F5C11C04B975E` |
| `fluxodm-native-host.exe` | `FD84A8653AEDD08A2DF744F65B2BB0D4CDD6B84AD88B04F4B7C5A30A84A4176E` |
| Arquivos de `browser-extension` | 10 arquivos copiados; hashes conferidos um a um com a fonte |

O FlowDM que estava usando a pasta isolada foi fechado pelo André antes da cópia. Nenhum processo foi encerrado por esta execução. Nenhuma chave do Registro foi alterada; o backup permanece preservado.
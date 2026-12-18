# Validação manual de captura simultânea no Brave — FluxoDM 0.1.2

**Data:** 17/12/2026
**Branch/HEAD:** `work/portable-browser-0.1.2` / `25fd4413d44032e828da25ce90a7ca1d7eb28b76`
**Build usado:** `target/dpi-fix-v012/release/fluxodm.exe`
**SHA-256:** `24C0D9C75EF69A4258B47FA28027CD05A50DAB6D9F18EABC123FCB7D4A200D4A`

## Correção registrada

Em `src/ui.rs::receive_browser_link`, a aplicação agora aceita novas capturas enquanto outras confirmações estão abertas. Cada link recebe sua própria janela, mantendo URL e destino separados. A captura não chama mais `present_window` para a janela principal; ela permanece no estado anterior (oculta/minimizada ou aberta atrás), enquanto a confirmação aparece em primeiro plano.

## Evidência

- O usuário confirmou manualmente no Brave que duas capturas seguidas funcionaram, sem abrir o Explorer.
- Na repetição após o ajuste visual, a janela principal permaneceu escondida e as confirmações apareceram em primeiro plano.
- Formatação Rust: PASS.
- Testes Rust: 127 PASS, 2 ignorados, 0 falhas.
- Build Release no alvo canônico, offline/locked: PASS.
- `git diff --check`: PASS.
- Host e manifesto no alvo canônico: presentes e coerentes.
- Sem alteração do Registro nesta rodada; sem instalação, commit, push, tag ou publicação.

## Limite desta aprovação

Esta evidência aprova o caso manual de capturas simultâneas e a visibilidade da janela principal no Brave. Ela **não** fecha a matriz E2E completa: ainda faltam os casos de “Perguntar onde salvar” ligado/desligado, fallback e cancelamento no roteiro atualizado. Chrome/Edge também não receberam matriz integral atual.

## Próximo passo

Atualizar e executar a regressão E2E do Brave para os casos ainda pendentes, sem sobrescrever resultados anteriores. Após passar, regenerar os candidatos EXE/ZIP/instalador dentro de `target/dpi-fix-v012/package` com o build atual e fazer a revisão final dos diffs. O instalador continua sem instalação e qualquer publicação/commit requer decisão própria.


## Regressão E2E Brave — smoke pass (17/12/2026)

Executado o roteiro existente `check-browser-e2e-v012.cjs` com ajustes apenas em uma cópia temporária: carregou a extensão da árvore-fonte `browser-extension` e gravou os resultados em uma pasta exclusiva sob `target`. O roteiro original não foi modificado; a cópia temporária foi removida ao terminar.

- ID da extensão: `hoijmklneijgogldgnhekipgponlhpph` — PASS.
- Native Messaging `hello` pelo host registrado e build canônico — PASS.
- Observador registrou o link; download do navegador permaneceu intacto — PASS.
- Link com query privada não entrou no histórico — PASS.
- Envio da extensão ao FluxoDM, confirmação GUI e download de fixture PDF — PASS; 1.024 bytes e SHA-256 conferido pelo auxiliar.
- Resultado geral: `BROWSER_CAPTURE_V010 PASS`, processo terminou com exit code 0.
- Sem alteração no Registro ou na instalação. Brave e FluxoDM encerrados após o teste.

Este smoke test **não** cobre as preferências “Perguntar onde salvar” ligadas/desligadas, fallback por falha do host, cancelamento, nem a matriz de capturas simultâneas. Esses casos seguem pendentes para a validação ampliada.

A pasta temporária de perfil e os PDFs de fixture foram removidos após conferir os hashes; não ficou um perfil Brave de teste acumulado em `target`.


## Regressão Brave ampliada — atualização final da rodada

- Ambiente: Brave 159.1.101.66, extensão 0.1.2, build do app em alvo isolado; perfis e fixtures E2E isolados.
- Falhas de host (host ausente, resposta inválida, encerramento e timeout), com “Perguntar onde salvar” ligado/desligado: 8/8 PASS. O fallback manteve o download no Brave e não deixou processos FluxoDM de teste ativos.
- Cancelamento da confirmação com o aviso “Cancelando um download”: 2/2 PASS (prompt ligado/desligado). O download permaneceu interrompido no Brave e a janela principal ficou oculta.
- Registro: backup exclusivo da execução; restauração e verificação PASS nas chaves Google Chrome e BraveSoftware. Ambas voltaram ao manifesto canônico `target\dpi-fix-v012\release\native-host.json`. Os backups anteriores não foram sobrescritos.
- Downloads simultâneos: houve 1 PASS no modo sem prompt e 1 FAIL no modo com prompt usando o roteiro antigo. O FAIL espera uma janela “Salvar como” do Brave; essa expectativa não testa a implementação atual de duas confirmações independentes. A primeira matriz também mostrou que asserções antigas classificam os casos de forma inconsistente. Portanto, o caso simultâneo **não está aprovado nem reprovado como funcionalidade** até atualizar o harness para enumerar as duas janelas por URL, aceitar cada uma e conferir os dois hashes.
- Não houve alteração no código de produção, instalação, extensão instalada, commit, push ou publicação. A regressão ainda não fecha os itens de navegador 14/15.

### Próxima ação

Atualizar somente o teste/auxiliar E2E para reconhecer confirmações paralelas por URL e repetir os dois modos de preferência. Depois, validar o build/pacotes candidatos e revisar as pendências restantes. Chrome/Edge continuam fora desta rodada.


## Reteste com verificação de duas janelas — 17/12/2026

O auxiliar temporário foi ampliado para enumerar confirmações pelo URL e aceitar cada confirmação separadamente. Em novas execuções rápidas, o Brave/FluxoDM apresentou somente uma confirmação, tanto com “Perguntar onde salvar” ligado quanto desligado; o outro item apareceu como download concluído no Brave ou não surgiu como segundo item no perfil de teste. A URL capturada alternou entre A e B nas repetições. Assim, a captura dupla não passou e o resultado é compatível com a falha relatada manualmente pelo usuário: um link é capturado e o seguinte pode escapar para o navegador.

Duas tentativas experimentais de antecipar a pausa/serializar o envio não corrigiram o cenário e foram revertidas. O código de produção permanece como estava antes desta tentativa. A extensão passou `node --check`; `git diff --check` passou. Registro restaurado e verificado; perfis, executáveis auxiliares e arquivos temporários da execução foram removidos.

**Estado na rodada anterior:** integração automática de múltiplos downloads ainda era o bloqueio. O reteste automatizado concluído abaixo substitui esse status para o cenário de dois links consecutivos no Brave.

## Captura automática de dois links — E2E isolado no Brave (17/12/2026)

O reteste automatizado corrigiu defeitos do harness antes de avaliar a aplicação: a busca da confirmação usava texto acentuado incompatível com a codificação do Windows PowerShell clássico; os links de fixture repetiam a mesma URL e acionavam a deduplicação legítima do app; e o servidor local passou a resolver o fixture pelo caminho, ignorando a query nonce usada para tornar os links únicos. O helper agora identifica as duas confirmações pelo prefixo do título e pela URL.

- Dois cliques reais e consecutivos em links de arquivo no perfil isolado do Brave: **PASS**.
- Duas confirmações independentes no FluxoDM, sem abrir o Explorer e sem perder o segundo download: **PASS**.
- Preferência “Perguntar onde salvar” desligada: **PASS**; SHA-256 dos arquivos A/B: `fd0bcf423908283a77f59f37ae8ce3a4c14d338e309e3081b68ada73b0380120` / `5ddbf042fbbf810ecff523511ada79abad2e1b81db171b00812110b7c21f7021`.
- Preferência ligada: **PASS**, mesmos dois hashes.
- O cenário direto Native Messaging de duas mensagens também passou isoladamente.
- Perfil, extensão instrumentada e arquivos de fixture foram temporários. Sem edição de produção, alteração de Registro, instalação, commit, push ou publicação.

Este resultado substitui o estado inconclusivo do reteste anterior **somente para dois links consecutivos no Brave**. A validação focal de fallback e cancelamento foi concluída depois, conforme a seção abaixo; a matriz Chrome/Edge e o fechamento integral da 0.1.2 continuam pendentes.

## Fallback e cancelamento — E2E focal no Brave (18/12/2026)

Executado em perfil isolado com a versão canônica do app e do Native Messaging host. O teste alternou temporariamente as chaves de Native Messaging com backup exclusivo por rodada e verificou a restauração byte a byte ao final. O estado restaurado nas chaves Google Chrome e Brave aponta para `target\\dpi-fix-v012\\release\\native-host.json`.

- Falha simulada por host ausente: fallback concluiu no Brave com prompt desligado e ligado (**2/2 PASS**). Sem confirmação FluxoDM residual; arquivo foi salvo e o download do navegador terminou sem pausa.
- Cancelar na confirmação FluxoDM: o download continuou interrompido no Brave, nenhum arquivo foi gravado e o app permaneceu oculto. O aviso “Cancelando um download” apareceu e foi fechado pelo botão “Cancelar”, sem gravar regras de bloqueio (**2/2 PASS**, prompt desligado/ligado).
- Registro: restauração verificada nas duas chaves em ambas as rodadas; valor original canônico preservado.
- Build usado: `target\\dpi-fix-v012\\release\\fluxodm.exe`, SHA-256 `24C0D9C75EF69A4258B47FA28027CD05A50DAB6D9F18EABC123FCB7D4A200D4A`; host SHA-256 `1BCEAB67284D137863E5BAEB27051BCD77B7F979476C1652A3DD62855E831F8C`.
- Os testes não alteraram código de produção. O auxiliar E2E agora usa o alvo canônico e compila apenas o WinHelp necessário; os perfis, cópias executáveis e binário auxiliar foram removidos depois de guardar os logs e os backups/restaurações do Registro.

A cobertura aqui valida fallback quando o host não é encontrado e cancelamento da confirmação nos dois estados da preferência. Ela não substitui toda a matriz de respostas inválidas/crash/timeout do host, que já tem evidência anterior separada.

\n\n## Fechamento de host, interface e pacotes — 18/12/2026

- Respostas inválidas, encerramento do host e timeout: matriz isolada no Brave concluída, 6/6 PASS (três cenários × preferência de salvar ligada/desligada). O fallback do navegador concluiu e não restaram processos FluxoDM de teste. Evidência: `target/host-failure-v012-20261218-0105/e2e/report.json` e `e2e/logs`.
- Registro temporário restaurado e verificado; os dois valores retornaram ao manifesto canônico. Logs e backup/restauração preservados; executáveis e perfis auxiliares temporários removidos.
- Excluir sem seleção foi observado visualmente no programa: botão aparece desativado. A captura usada para observar a janela continha a lista pessoal de downloads e foi removida; não ficou imagem de evidência. A captura isolada adicional foi bloqueada pelo Defender e não será permitida nem repetida. O teste funcional documentado anteriormente confirma desativado sem seleção, habilitado com item e desativado ao limpar seleção.
- Regressões: `cargo fmt --all -- --check`, Rust 127 PASS/2 ignorados, Node para extensão/captura/nome-fallback PASS, 39 catálogos × 407 strings PASS, `git diff --check` PASS (avisos somente de CRLF).
- Build canônico release e pacote portátil/instalador compilados. ZIP: 22 entradas; versão da extensão 0.1.2; payloads app/host coincidem com os hashes do build canônico; conteúdo sem dados, temporários, manifesto nativo ou arquivos .part. SHA-256 do ZIP: `e88ea3ed5c744dce24488a612e4406af263b44f9f145bfc4f2aa6744cde1acfb`. Instalador compilado (não instalado), SHA-256 `dd6ce76ac77850c7a42bd3076058b4269f20f8db081e9fd2a8a74ac0ed6cfa31`; compilador Inno emitiu aviso não fatal sobre RunOnceId em [UninstallRun].
- Manifesto de hashes: `target/dpi-fix-v012/package/SHA256SUMS.txt`; ambos os artefatos conferidos contra ele. `dist/v012` permanece intacto; sem instalar, assinar, publicar, commit ou push. Chrome/Edge fora do escopo.
- Revisão final do Git: staging vazio; 62 arquivos rastreados modificados e arquivos novos já existentes no trabalho local; quatro imagens soltas preservadas. `git diff --check` sem erros. Não foi feito commit. O instalador/ZIP são candidatos locais, não uma liberação/publicação.

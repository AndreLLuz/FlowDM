# Auditoria de retomada — FluxoDM 0.1.2 — 17/12/2026

## Escopo e preservação

- Projeto: C:\Users\AndreLL\Documents\FluxoDM-Chat.
- Branch: work/portable-browser-0.1.2; HEAD preservado em 25fd441.
- Nenhum arquivo de produção em src/, extensão, catálogos ou configuração foi alterado nesta retomada.
- Nenhum commit, push, tag, release, atualização de pacote ou alteração da instalação habitual foi realizado.
- Os testes usaram o build isolado target/audit-chat06-v012/build/release e perfis/destinos temporários sob target/audit-chat06-v012.

## Testes concluídos nesta retomada

| Teste | Resultado | Evidência |
|---|---|---|
| Download completo — Abrir, Abrir com, Abrir pasta e Fechar | PASS | target/audit-chat06-v012/run-complete-20261217-022742 |
| Arquivo ausente na janela de conclusão | PASS | Mesmo teste: ações de abertura desativadas e Fechar ativo |
| Exclusão da lista e do disco, cancelamento e estados dos botões | PASS | target/audit-chat06-v012/run-delete-20261217-022911 |
| cargo fmt --check | PASS | target/audit-chat06-v012/regression-final.log |
| cargo test --locked --offline | PASS | 88 testes principais + 28 fetch + 9 native-host = 125 aprovados; 2 ignorados (fixtures locais de torrent); 0 falhas |
| Catálogos de idiomas | PASS | 39 catálogos, 407 strings cada, placeholders/atalhos/referências da UI aprovados |
| Testes da extensão | PASS | EXTENSION_V010_TESTS=PASS |
| git diff --check | PASS | Apenas avisos informativos de conversão LF/CRLF do Git |
| Build Release isolado | PASS | target/audit-chat06-v012/release-build-final.log |

Hashes do build Release isolado:
- fluxodm.exe: SHA-256 9AB7E6AB84F8C1DC42FA154B79E317F0A41F403710545B694CF3EEC6EFDB63AB.
- fluxodm-native-host.exe: SHA-256 CE1E8B72DC380117AD924C5DD687A0B9064363591610F35A3220CFDD12020F69.

O build apresenta avisos de funções/métodos não utilizados em módulos compartilhados e no host nativo; não houve erro de compilação.

## Observação sobre o teste de exclusão

A primeira execução de test-delete.ps1 falhou antes dos testes funcionais porque a janela principal iniciou oculta. O processo de teste remoto herda um estado inicial oculto do PowerShell não interativo; isso não reproduziu uma falha funcional do FluxoDM. Uma sonda confirmou que a janela existia e passou a ficar visível após ShowWindow(SW_SHOW). Foi criada uma cópia temporária do harness em target/audit-chat06-v012/test-delete-visible-harness.ps1, adicionando apenas essa chamada antes da asserção. A cópia passou integralmente; o script original e o código de produção permaneceram intactos.

## Torrent — bloqueio de ambiente/fixture

A regressão GUI de torrent foi tentada com uma cópia temporária do teste de docs/testes/check-torrent-gui-v012.ps1, apontando para o build isolado e exibindo explicitamente a janela principal. O primeiro torrent foi listado com PASS. A etapa magnet não conseguiu obter metadados e expirou: o arquivo target/torrent-fixture-v012-final/magnet.txt referencia o tracker http://127.0.0.1:61395/announce, mas não havia processo escutando nessa porta. O histórico da interface permaneceu em “Obtendo metadados do magnet”. O teste foi encerrado e o processo temporário do FluxoDM foi fechado; nenhum processo FluxoDM ficou aberto. Portanto, este resultado é BLOQUEADO por fixture/tracker local ausente, não uma reprovação conclusiva do suporte a magnet.

O script legado em target/audit-chat06-v012/check-torrent-gui-v012.ps1 está com texto/código corrompido e não compila em PowerShell. A cópia limpa em docs/testes/check-torrent-gui-v012.ps1 foi usada como base, sem editar o original.

## Estado e próximos passos

- Permanecem válidos os resultados anteriores de duplicidade, substituição segura, fila, captura pelo Native Messaging, múltiplas confirmações e revisão GUI, conforme os logs e relatórios existentes em target/audit-chat06-v012 e docs/testes/four-fixes-v012.md.
- A etapa de regressão geral ainda não está concluída: faltam fechar a matriz de torrent com tracker/seed local ativo, validar Brave/Chrome/Edge E2E integralmente, executar os testes atuais de portátil/instalador com pacotes regenerados e revisar as demais pendências do checklist.
- Não marcar a versão 0.1.2 como pronta e não publicar até completar os itens pendentes, revisar os diffs locais e obter aprovação explícita do usuário.

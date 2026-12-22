# FlowDM 0.1.4 — cronograma revisado

**Objetivo:** aperfeiçoar e validar o motor HTTP/HTTPS. Os itens 01 a 10 podem ser concluídos antes da publicação; o item 11 é a trava final obrigatória para publicar a 0.1.4.

| Nº | Ajuste | Situação |
|---:|---|---|
| 01 | Revisar o funcionamento atual do motor HTTP/HTTPS e registrar o que já está implementado | 🟢 Concluído |
| 02 | Validar conexões simultâneas com servidores que aceitam e que recusam segmentação | 🟢 Concluído |
| 03 | Revisar o limite de velocidade por download e o limite global | ✅ Concluído |
| 04 | Verificar se pausa e retomada preservam corretamente os dados recebidos | ✅ Concluído |
| 05 | Verificar a retomada depois de fechar e reabrir o FlowDM | ✅ Concluído |
| 06 | Tratar respostas do servidor que mudam ou invalidam uma retomada | 🔴 Pendente |
| 07 | Revisar a estabilidade diante de interrupções de rede e falhas durante a transferência | 🔴 Pendente |
| 08 | Conferir se velocidade, progresso e tempo restante refletem corretamente o estado do download | 🔴 Pendente |
| 09 | Revisar a interação do motor com filas e limites de downloads simultâneos | 🔴 Pendente |
| 10 | Fazer uma rodada de regressão e registrar os resultados da versão 0.1.4 | 🔴 Pendente |
| 11 | Atualizar os links internos do programa para o repositório FlowDM e renomear o repositório na publicação da 0.1.4 | 🔴 Pendente |


**Evidências e limitações do item 02:** opções 1/2/4/8/16/32, padrão 8; download segmentado com 32 conexões validado manualmente; exceção temporária `https://*` = 1 validada manualmente; arquivo pequeno de 65.536 bytes concluído; seis testes focados de escrita aprovados fora do isolamento. Ainda não foram validadas a troca de idioma do combo nem a reabertura completa de descritor antigo com 20 segmentos. Janela redimensionável, travadinha ao arrastar durante conexão única e título principal “Flow Download Manager” ficam fora do item 02.
**Evidências e limitações do item 03:** limite global persistido ligado/desligado e valor, mantendo leitura das configurações antigas; cota global dividida igualmente entre tarefas HTTP/HTTPS ativas, com frações em bytes/tempo e sem cota zero; limite por tarefa compartilhado entre conexões e aplicado em tempo real, sem pausar/retomar; entrada inválida rejeitada, preservando o valor anterior; preferência de herança para tarefas novas persistida, herdada após reabrir e desativável. Teste manual aprovado: divisão de 1.024 KiB/s entre duas tarefas; limite de 256 KiB/s em uma tarefa sem redistribuir a cota ociosa; persistência do global ligado em 1024 após reabrir; desligamento dos limites individual e global durante transferência. Testes focados de configuração e os três testes de transferência passaram fora do isolamento. Limitações: uma leitura de rede iniciada antes de ativar o limitador pode terminar depois; buffers do Windows podem influenciar a velocidade observada externamente; latência de interrupção foi verificada na espera do limitador, não em chamada de rede bloqueada. As configurações agora são gravadas no formato interno versão 4, com leitura das versões 1 a 3. Observações de interface fora do escopo do item: em downloads simultâneos, somente a última janela de progresso fica visível; clicar num download ativo abre Propriedades; a janela de progresso fica sempre à frente; o campo continua exibindo valor inválido rejeitado; tarefa cancelada aparece como erro; título principal ainda mostra "Flow Download Manager v0.1.3".

**Evidências e limitações do item 04:** diagnóstico dos caminhos de pausa/retomada em conexão única e segmentada. Nove testes novos cobrem pausa antes do primeiro byte; três ciclos pausa→retomada em conexão única e com 32 segmentos; pausa perto do fim e durante espera do limitador; `.part` truncado/expandido; cancelamento com pausa pendente e durante retomada. Retomadas comparadas byte a byte; regressões focadas de pausa/retomada, segmentação e limites de velocidade aprovadas. Nenhum defeito de produção foi reproduzido e não houve alteração de código de produção nos testes de pausa/retomada. No teste manual final, pausa e retomada com 32 conexões preservaram o progresso; cancelar descartou o parcial e, ao iniciar novamente, o download voltou do zero. O teste encontrou a linha cancelada sem indicação de estado; a apresentação foi corrigida em `src/ui.rs`, coberta por teste focado e aprovada no reteste manual: Progresso mostra Cancelado, com Tempo restante e Taxa de transferência vazios. Uma pausa pode aguardar uma chamada WinHTTP síncrona retornar. Fechar/reabrir o programa e persistência completa ficam para o item 05; respostas divergentes do servidor ao retomar, para o item 06; quedas e falhas de rede, para o item 07.

**Evidências e limitações do item 05:** testes automatizados passaram para reabertura de fluxo único, 32 segmentos, catálogo legado com 20 segmentos, estados, corrupção/ausência de arquivos, divergências de tamanho, conteúdo e mtime, além das regressões de catálogo, fila e configurações. O `.part` vazio sem `.fluxresume` agora reabre preservado como tarefa pausada retomável; um parcial não vazio sem descritor continua recusado e preservado. Teste manual aprovado: fechar pela bandeja durante o download da ISO, reabrir com a tarefa preservada em 1,92% e retomar do ponto salvo até 2,27%. Limitações: sem automação da janela Win32, sem simulação de encerramento forçado no meio da gravação e senha HTTP não salva no catálogo.
## Sequência de trabalho e publicação

1. Trabalhar nos itens **01 a 10**, em ordem, registrando implementação e validação. A 0.1.4 pode estar tecnicamente pronta ao concluir esses itens, mas ainda não pode ser publicada.
2. Depois dos itens 01 a 10, iniciar o item 11 com um inventário completo de links e referências antigas: código, menus e botões do GitHub, Ajuda, Sobre, Apoie, verificação de atualizações, extensão, instalador, textos/locales e documentação. Mostrar o inventário antes de alterar.
3. Preparar a troca dos links `github.com/AndreLLuz/FluxoDM` para `github.com/AndreLLuz/FlowDM` para a build da 0.1.4. Mostrar o diff para aprovação do responsável antes de commit, push ou publicação. Não ativar os links novos enquanto o endereço do repositório ainda não existir.
4. Preservar identificadores internos de compatibilidade — executável/crate, classe de janela, host de Native Messaging e pastas de dados — salvo se uma migração planejada e testada for aprovada.
5. No dia do lançamento, renomear o repositório GitHub de `AndreLLuz/FluxoDM` para `AndreLLuz/FlowDM`; conferir o redirecionamento do endereço antigo; atualizar About, README, links relacionados e o remote Git local; gerar a build final já com os links novos; e testar os links dentro do programa.
6. A regressão do item 10 deve incluir uma conferência final dos links antes do fechamento da 0.1.4. Concluir e conferir o item 11 é condição obrigatória para publicar.

## Trava de publicação

O item 11 é a trava final da publicação da 0.1.4. O desenvolvimento pode terminar antes, mas não publicar a versão enquanto a troca dos links internos, a renomeação do repositório e a conferência dos links na build final não estiverem concluídas. Se houver um pedido para publicar a 0.1.4 antes disso, avisar que o item 11 ainda está pendente.

O repositório permanece `AndreLLuz/FluxoDM` até a etapa de lançamento. A URL `AndreLLuz/FlowDM` é uma mudança planejada para então; não deve ser usada publicamente ou incorporada antes da sequência aprovada acima.

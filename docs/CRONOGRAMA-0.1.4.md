# FlowDM 0.1.4 — cronograma revisado

**Objetivo:** aperfeiçoar e validar o motor HTTP/HTTPS. Os itens 01 a 10 podem ser concluídos antes da publicação; o item 11 é a trava final obrigatória para publicar a 0.1.4.

| Nº | Ajuste | Situação |
|---:|---|---|
| 01 | Revisar o funcionamento atual do motor HTTP/HTTPS e registrar o que já está implementado | 🟢 Concluído |
| 02 | Validar conexões simultâneas com servidores que aceitam e que recusam segmentação | 🟢 Concluído |
| 03 | Revisar o limite de velocidade por download e o limite global | 🔴 Pendente |
| 04 | Verificar se pausa e retomada preservam corretamente os dados recebidos | 🔴 Pendente |
| 05 | Verificar a retomada depois de fechar e reabrir o FlowDM | 🔴 Pendente |
| 06 | Tratar respostas do servidor que mudam ou invalidam uma retomada | 🔴 Pendente |
| 07 | Revisar a estabilidade diante de interrupções de rede e falhas durante a transferência | 🔴 Pendente |
| 08 | Conferir se velocidade, progresso e tempo restante refletem corretamente o estado do download | 🔴 Pendente |
| 09 | Revisar a interação do motor com filas e limites de downloads simultâneos | 🔴 Pendente |
| 10 | Fazer uma rodada de regressão e registrar os resultados da versão 0.1.4 | 🔴 Pendente |
| 11 | Atualizar os links internos do programa para o repositório FlowDM e renomear o repositório na publicação da 0.1.4 | 🔴 Pendente |


**Evidências e limitações do item 02:** opções 1/2/4/8/16/32, padrão 8; download segmentado com 32 conexões validado manualmente; exceção temporária `https://*` = 1 validada manualmente; arquivo pequeno de 65.536 bytes concluído; seis testes focados de escrita aprovados fora do isolamento. Ainda não foram validadas a troca de idioma do combo nem a reabertura completa de descritor antigo com 20 segmentos. Janela redimensionável, travadinha ao arrastar durante conexão única e título principal “Flow Download Manager” ficam fora do item 02.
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

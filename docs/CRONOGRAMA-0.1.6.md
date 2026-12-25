# FlowDM 0.1.6 — cronograma

**Objetivo:** aperfeiçoar Torrent/Magnet, incluindo interface, controle de tarefas, estabilidade, segurança e compatibilidade com o motor de downloads.

| Nº | Ajuste | Situação |
| -- | ---------------------------------------------------------------------------------------------- | ----------- |
| 01 | Revisar o funcionamento atual do Torrent/Magnet, registrando o que já funciona e o que está quebrado | 🟢 Concluído |
| 02 | Revisar adicionar torrent por arquivo .torrent e por link Magnet, incluindo validação e erros | 🟢 Concluído |
| 03 | Revisar a janela de tarefas Torrent/Magnet, lista de arquivos e seleção do que baixar | 🟢 Concluído |
| 04 | Revisar pausa, retomada e cancelamento de torrents, incluindo reabertura do programa | 🟢 Concluído |
| 05 | Revisar filas e prioridades dos torrents junto das filas de download | 🟢 Concluído |
| 06 | Revisar limites de velocidade e de conexões no Torrent | 🔴 Pendente |
| 07 | Revisar estabilidade: peers, trackers, DHT e recuperação de falhas de rede | 🔴 Pendente |
| 08 | Revisar segurança e privacidade do Torrent, incluindo o que é exposto à rede | 🔴 Pendente |
| 09 | Rodada de regressão com testes automatizados e roteiro manual em máquina virtual | 🔴 Pendente |
| 10 | Preparar notas, textos finais, pacote, tag e publicar a 0.1.6 no mesmo padrão da 0.1.5 | 🔴 Pendente |

**Referência visual aprovada:** lista de torrents na parte superior com Nome, Tamanho, Progresso, Estado, Seeds, Peers, Velocidade de download, Velocidade de upload e Tempo restante. Abaixo, abas Geral, Trackers, Peers, Conteúdo e Velocidade, no estilo qBittorrent/uTorrent e mantendo a identidade visual do FlowDM.

## Regras de trabalho

- Trabalhar em um item delimitado por vez e fazer diagnóstico antes de implementar.
- Rodar os testes de cada item e parar para aprovação ou teste manual antes de avançar.
- Criar um commit local para cada item fechado.
- Fazer push, tag e publicação somente com autorização explícita do André.

**Item 05 (concluído em 2026-12-24):** torrents unificados nas filas existentes — entram na fila padrão ao cadastrar, contam nos limites simultâneos da fila e global, podem ser movidos de fila e reordenados, respondem a iniciar/parar fila, agendamento e iniciar ao abrir o programa (quando a fila está configurada assim), e a coluna Fila mostra a fila real. Torrent sem seleção de arquivos nunca inicia sozinho. Pausa manual continua manual; parar a fila ou fechar o programa registra pausa retomável pela fila. Tarefa que pediu início e ficou aguardando por limite de simultâneos é promovida automaticamente quando uma vaga libera (pausa, conclusão, erro ou remoção do ocupante), mesmo sem a fila estar ligada; Parar fila cancela essa espera e tarefa agendada/para depois continua exigindo Iniciar fila ou horário. Download adicionado ou iniciado que cai "Na fila" aguardando vaga não abre a janela de progresso; ela só abre quando o download começa de verdade ou quando o usuário pede. Registros antigos de `torrents-v1.dat` (9/13/14 campos) continuam lendo; o motivo de pausa é gravado como 15º campo somente quando não é manual. Validação no PC do André em 2026-12-24, na cópia isolada FluxoDM-Lion: suíte completa 394 aprovados, 0 falhas e 2 ignorados, compilação release OK e teste manual aprovado — limite de 1 simultâneo entre torrent e download comum, promoção automática do próximo ao liberar vaga, pausa manual respeitada pela fila, Parar fila devolvendo a tarefa para "Na fila", download que cai na fila sem abrir a janela de progresso e fechar/reabrir preservando tarefas e fila.

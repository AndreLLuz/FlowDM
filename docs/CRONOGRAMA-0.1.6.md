# FlowDM 0.1.6 — cronograma

**Objetivo:** aperfeiçoar Torrent/Magnet, incluindo interface, controle de tarefas, estabilidade, segurança e compatibilidade com o motor de downloads.

| Nº | Ajuste | Situação |
| -- | ---------------------------------------------------------------------------------------------- | ----------- |
| 01 | Revisar o funcionamento atual do Torrent/Magnet, registrando o que já funciona e o que está quebrado | 🟢 Concluído |
| 02 | Revisar adicionar torrent por arquivo .torrent e por link Magnet, incluindo validação e erros | 🟢 Concluído |
| 03 | Revisar a janela de tarefas Torrent/Magnet, lista de arquivos e seleção do que baixar | 🟢 Concluído |
| 04 | Revisar pausa, retomada e cancelamento de torrents, incluindo reabertura do programa | 🟢 Concluído |
| 05 | Revisar filas e prioridades dos torrents junto das filas de download | 🔴 Pendente |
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

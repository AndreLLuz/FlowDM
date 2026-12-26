# FlowDM 0.1.7 — compatibilidade, performance e segurança

| Nº | Ajuste | Situação |
|---|---|---|
| 01 | Revisão de segurança/concorrência dos itens 05–08 da 0.1.6 (GPT, quando a cota voltar) e correções que ela apontar | 🟢 Concluído |
| 02 | Corrigir textos desatualizados da Ajuda (torrent nas filas; extensão) pt-BR/en-US | 🔴 Concluído |
| 03 | Velocidade do torrent sem piscar/sumir em taxas baixas (manter última taxa visível) | 🔴 Concluído |
| 04 | Excluir arquivos do torrent junto com a tarefa, com segurança (só arquivos listados pelo torrent) | 🔴 Concluído |
| 05 | Janela Torrent: rodapé de estado maior/destacado e contagem de metadados clara (procura de peers há X s; erro em 120 s) | 🔴 Concluído | Inclui: rótulos Limite de download/upload; botão Aplicar cinza até mudar um número; opção Abrir janela de progresso/Torrent no menu do botão direito; padronizar unidades de velocidade entre lista principal e janela Torrent.
| 06 | Aba Geral da janela Torrent preencher sem precisar trocar de aba | 🔴 Concluído |
| 07 | Progresso limitado a 99,99% até concluir de verdade (fim do 100% + Erro) | 🔴 Concluído |
| 08 | Orientação na janela de integração quando a extensão já está instalada (ativar/atualizar e conferir a versão) | 🔴 Concluído |
| 09 | Compatibilidade: matriz Windows 10/11, DPI/escala, tema claro/escuro (flashes brancos) | 🔴 Concluído |
| 10 | Performance: abertura, lista grande, janela de progresso arrastando durante transferência | 🔴 Concluído |
| 11 | Dívida de localização: 150 literais sem chave nos catálogos (script check-locales) | 🔴 Concluído |
| 12 | Regressão automatizada e manual de combinações | 🔴 Concluído |
| 13 | Notas, pacote, VM, push, tag e publicação da 0.1.7 | 🔴 Concluído |

Fora da 0.1.7, registrados para depois: seleção múltipla arrastando caixa,
janela de Colunas estilo IDM, tela de integração do instalador estilo IDM,
leitura automática de metadados magnet ("Ler e iniciar"), loja de extensões
e instalador automático da extensão (0.1.8), Firefox/Opera.

## Achados da revisão encaminhados para a 0.1.8

- **Concorrência de metadados:** adicionar um torrent inicia `Worker::prepare` antes do despacho pela fila; até 100 tarefas podem abrir workers e runtimes Tokio de dois threads sem consumir vaga. Avaliar um limite próprio de preparação de metadados ou adiá-la até haver vaga (`src/ui_torrent.rs`, `src/torrent.rs`, `src/queues.rs`).
- **Limitador global:** a nova sessão recebe primeiro o limite por tarefa; o rateio entre HTTP e Torrent é sincronizado no ciclo da interface, aproximadamente a cada segundo. Pode haver rajada antes do rebalanceamento; o teste manual do item 06 observou picos de 1,331 MB/s com teto de 512 KiB/s. Aplicar o rateio no início e rebalancear imediatamente; medir o agregado em teste local (`src/ui_torrent.rs`, `src/torrent.rs`, `src/ui.rs`). O upload Torrent continua limitado por tarefa, conforme a regra atual.
- **Peers:** o máximo é de 1 a 500 por torrent, sem orçamento global. A fila limita transferências, mas não a preparação concorrente de metadados. Avaliar teto agregado de peers e incluir preparações no orçamento (`src/torrent.rs`, `src/ui_torrent.rs`).
- **Estabilidade e diagnóstico:** o motor sinaliza espera de metadados, falta de peers e falta de progresso, mas a aba Trackers só recebe endereços; a coluna de estado fica vazia. Expor estado por tracker apenas se a API fornecer esse dado (`src/torrent.rs`, `src/ui_torrent.rs`).
- **Privacidade:** IP e infohash são expostos a peers, trackers e DHT; peças baixadas podem ser enviadas enquanto o torrent está ativo. O magnet é guardado sem criptografia e a passkey de tracker pode permanecer no catálogo e aparecer na aba Trackers. Preservar credenciais para a conexão privada, mas mascará-las na interface; avaliar proteção em repouso sem alterar o protocolo do torrent (`src/torrent.rs`, `src/torrent_registry.rs`, `src/ui_torrent.rs`).
- **Abertura e processos:** ao iniciar via extensão com o FlowDM fechado, cada solicitação do host pode criar um `fluxodm.exe --host-spawn`; as cópias que perdem o mutex saem rapidamente. O host também mata a cópia ainda ativa ao completar 12 s sem entrega. Avaliar coordenação de cold start e evitar matar uma GUI lenta; abertura comum pelo atalho não usa esse caminho (`src/browser_bridge.rs`, `src/ui_persistence.rs`).
- **Latência de inicialização:** catálogos, torrents e configurações são carregados sincronamente antes da criação da janela; registros antigos sem infohash podem exigir leitura e análise do arquivo `.torrent`. Instrumentar cada fase e só então decidir o que mover para segundo plano (`src/ui.rs`, `src/ui_torrent.rs`).

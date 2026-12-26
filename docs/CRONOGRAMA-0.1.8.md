# FlowDM 0.1.8 — distribuição e aperfeiçoamento

**Objetivo:** aprimorar concorrência, limites, privacidade e distribuição do FlowDM, com atualização e integração de extensões.

| Nº | Ajuste | Situação |
| -- | --- | --- |
| 01 | Metadados de torrent respeitam a fila: limitar buscas simultâneas de metadados (achado alto da revisão) | 🟢 Concluído |
| 02 | Abertura fria pela extensão: coordenar cold start sem processos redundantes e nunca encerrar a janela por timeout de 12s (achado alto) | 🟢 Concluído |
| 03 | Limite global de velocidade aplicado já no início do torrent, sem atraso de ~1s (achado médio) | 🟢 Concluído |
| 04 | Teto agregado de peers, além do limite por torrent (achado médio) | 🟢 Concluído |
| 05 | Ocultar passkeys de trackers privados na aba Trackers (achado médio) | 🟢 Concluído |
| 06 | Estado por tracker na interface, se a API oferecer; senão manter indisponível (achado baixo) | 🟢 Concluído |
| 07 | WEBP na lista padrão de tipos de arquivos capturados | 🟢 Concluído |
| 08 | Atualização automática estilo TraceDraw: verificar no GitHub ao abrir; mostrar Novidades, Atualizar agora e Dispensar; baixar e instalar; perguntar se deseja reiniciar ou cancelar; o instalador pergunta e Opções oferece “Procurar atualizações ao iniciar” | 🟢 Concluído |
| 09 | Publicar a extensão nas lojas (Chrome Web Store/Edge) e instalador automático da extensão | 🔴 Pendente |
| 10 | Tela de integração do instalador estilo IDM (investigar antes como o IDM faz, possivelmente na VM) | 🟢 Concluído |
| 11 | Seleção múltipla arrastando caixa na lista principal, inspirada no IDM, para selecionar vários itens de uma vez e excluir, pausar ou continuar em lote | 🟢 Concluído |
| 12 | Ao concluir, mostrar “Completo” em vez de 100,00%, como no IDM | 🟢 Concluído |
| 13 | Melhorar a visibilidade do nome do arquivo apagado na aba Conteúdo da janela Torrent nos temas claro e escuro | 🟢 Concluído |
| 14 | Regressão completa | 🟢 Concluído |
| 15 | Notas, pacote, VM, push, tag e publicação | 🟢 Concluído |

**Item 01 concluído:** limite de duas buscas simultâneas de metadados, independente do limite de transferências. Testes focados: 35 aprovados. Suíte completa: 405 aprovados, 0 falhas, 0 ignorados. Build release e teste manual aprovados: três magnets adicionados, o primeiro obteve os metadados e somente os dois restantes continuaram buscando simultaneamente.

**Item 02 concluído:** cold start coordenado para uma única inicialização e timeout sem encerrar a janela do FlowDM. Testes focados: 18 aprovados; suíte completa: 407 aprovados, 0 falhas. Build release e teste manual aprovados no Brave com o FlowDM fechado.

**Item 03 concluído:** rateio global aplicado antes do início e redistribuído quando a quantidade de transferências muda. Testes focados: 37 aprovados; suíte completa: 409 aprovados, 0 falhas. Teste manual aprovado com limite global de 1024 KiB/s e dois torrents.

**Item 04 concluído:** teto global de 1024 peers, com parcelas por transferência e reserva para buscas de metadados. Testes focados: 37 aprovados; suíte completa: 409 aprovados, 0 falhas. Teste manual aprovado com dois torrents transferindo sem travamento.

**Item 05 concluído:** passkeys e outros parâmetros sensíveis de tracker são mascarados apenas na aba Trackers. Teste focado da máscara e suíte completa: 411 aprovados, 0 falhas. Teste manual aprovado sem código sensível visível.

**Item 06 concluído:** a API do librqbit não expõe estado individual por tracker; a coluna mostra “Indisponível” nos 39 idiomas sem inferir status. Teste focado e suíte completa: 411 aprovados, 0 falhas, 0 ignorados. Teste manual aprovado com dois trackers.

**Item 07 concluído:** WEBP incluído nos defaults do programa e da extensão; migração única preserva tipos personalizados já salvos. Testes focados e suíte completa: 413 aprovados, 0 falhas, 0 ignorados. Teste manual aprovado no Brave.

## Fora da 0.1.8

- Leitura automática de metadados Magnet (“Ler e iniciar” — decidir).
- Lista de Colunas com rolagem e nome azul.
- Firefox/Opera (avaliar).
- Janela de progresso sempre no topo e não redimensionável (possivelmente 0.1.9).

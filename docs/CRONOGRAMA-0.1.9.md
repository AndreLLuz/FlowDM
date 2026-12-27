# Cronograma FlowDM 0.1.9

**Objetivo:** aperfeiçoar o início com o Windows e a organização do conteúdo Torrent, preparar a versão candidata ao lançamento (RC) e concluir sua validação.

| Nº | Ajuste | Situação |
| -- | --- | --- |
| 01 | Ativar e validar a inicialização automática do FlowDM com o Windows pela opção existente em Opções | 🟢 Concluído |
| 02 | Na aba Conteúdo da janela Torrent, mostrar árvore de pastas expansível, caixas de seleção com estado parcial e progresso por arquivo. Prioridade por arquivo fica fora desta versão: librqbit 9.1.0 não oferece API pública para ajustá-la | 🟢 Concluído |
| 03 | Implementar o botão “Reiniciar” da integração avançada do navegador, refazendo o registro da integração com Brave, Chrome e Edge | 🟢 Concluído |
| 04 | Ativar a opção “Iniciar downloads automaticamente de URLs da área de transferência”, inicialmente desativada, mas selecionável, como no IDM | 🟢 Concluído |
| 05 | Corrigir a janela de seleção de colunas: rolagem e destaque legível, ocultar/mostrar e ordem das colunas; ordenar a lista principal pelo cabeçalho com setinha indicando coluna e sentido | 🟢 Concluído |
| 06 | Preparar a oferta de integração e instalação da extensão oficial pelo instalador. Edge Add-ons aprovou e publicou em 2026-12-26 (ID ekcndpjplneiebpfchciobpfkhiegfpn), com captura validada após Reiniciar; a preparação do instalador está pronta. A preparação do instalador foi validada na VM de instalação por cima da 0.1.8, com integração das lojas e captura no Brave e Edge sem clicar em Reiniciar. | 🟢 Concluído |
| 07 | Ajustar a janela de progresso para se comportar como janela normal, atrás da principal quando ela recebe foco; permitir redimensioná-la; mover o comando de minimizar para a bandeja à barra de título, à esquerda do minimizar padrão. O minimizar padrão envia à barra de tarefas, o comando da bandeja oculta a janela e o ícone da bandeja a restaura | 🟢 Concluído |
| 08 | Corrigir somente defeitos reproduzidos durante a estabilização, sem incluir recursos novos. Defeitos de pasta de torrent corrigidos: destino com nome do torrent e sufixo só em colisão, “Abrir pasta” disponível e limpeza segura da pasta vazia ao excluir arquivos. Defeitos da janela principal corrigidos: abertura após pintura e restauração do estado maximizado/encaixado preservando o retângulo de restauração | 🟢 Concluído |
| 09 | Fazer regressão completa do programa. A regressão automatizada passou com 441 testes; falta só validar na VM a atualização automática da 0.1.8 para a 0.1.9 depois da publicação | 🔴 Pendente |
| 10 | Preparar notas e pacote candidato a lançamento (RC), validar na VM e, com autorização, fazer push, tag e publicação da 0.1.9. O instalador deve oferecer a opção de iniciar com o Windows já marcada, para a pessoa só confirmar, como no IDM | 🟢 Concluído |

Após concluir os itens 01 a 04, não entram recursos novos: somente correções de defeitos reproduzidos e validação.

O item 09 do cronograma 0.1.8 continua pendente até a aprovação da extensão nas lojas e o teste da oferta pelo instalador. A aprovação da Chrome Web Store e da Microsoft Edge Add-ons e a validação da oferta automática precisam estar concluídas para fechar esse item.

Ponto conhecido para corrigir antes da 1.0.0: o instalador e o desinstalador não fecham automaticamente o FlowDM quando ele está na bandeja; durante a validação da VM foi necessário fechá-lo manualmente.

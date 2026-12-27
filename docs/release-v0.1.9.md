# FlowDM 0.1.9 — prévia experimental candidata a lançamento

A versão 0.1.9 está publicada como prévia experimental candidata a lançamento. É destinada ao Windows 10 e 11 (x64); Linux e macOS continuam como planos futuros, sem prazo anunciado.

## O que mudou

- A opção de iniciar com o Windows pode abrir o FlowDM minimizado na bandeja.
- A aba Conteúdo da janela Torrent mostra pastas e arquivos em árvore, seleção parcial e progresso por arquivo. A prioridade individual dos arquivos não está disponível: o librqbit 9.1.0 não oferece API pública para ajustá-la.
- O botão Reiniciar refaz o registro da integração com Brave/Chrome e Edge, incluindo as origens das lojas.
- A captura de URLs copiadas para a área de transferência é opcional e pede confirmação antes de baixar.
- A janela Colunas ganhou rolagem, controles de visibilidade e ordenação pelo cabeçalho.
- A janela de progresso pode ser minimizada para a bandeja e redimensionada como uma janela normal.
- Correções de estabilidade na janela principal e na organização de pastas Torrent.

## Extensão dos navegadores

A extensão oficial está publicada na Chrome Web Store para Chrome e Brave e na Microsoft Edge Add-ons para Edge. Os pacotes 0.1.9 da extensão estão anexados para envio às lojas. Firefox e Opera ainda não têm suporte.

## Validação

A suíte automatizada completa passou duas vezes, com 441 testes aprovados em cada execução. O teste de handles de sockets roda em subprocesso exclusivo e passou junto da suíte paralela. Os testes da extensão, do helper/instalador e dos 39 catálogos também passaram.

Na VM, a instalação da 0.1.9 por cima da 0.1.8 preservou uma tarefa pausada. O instalador abriu as páginas das lojas corretas e a captura funcionou no Brave e no Edge sem clicar em Reiniciar.

**Ponto conhecido:** o instalador não conseguiu fechar automaticamente o FlowDM que estava na bandeja; ele foi fechado manualmente. A correção entra na 0.2.0, próxima versão decidida em vez da 1.0.0 enquanto o programa amadurece com o retorno dos usuários. A atualização automática da 0.1.8 para a 0.1.9 foi validada na VM depois da publicação. A instalação limpa da 0.1.9 também não foi validada.

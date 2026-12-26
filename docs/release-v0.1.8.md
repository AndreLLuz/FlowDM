# FlowDM 0.1.8 — prévia experimental

A versão 0.1.8 é uma prévia experimental, não a versão estável 1.0.

## Destaques

- Buscas simultâneas de metadados Torrent/Magnet limitadas a duas tarefas, mantendo as tarefas restantes em espera até haver vaga.
- Abertura fria coordenada pela extensão: uma solicitação inicia o FlowDM e uma demora na entrega não encerra a janela do programa.
- Rateio do limite global de velocidade aplicado antes de iniciar torrents e rebalanceado quando muda o conjunto de tarefas ativas.
- Teto agregado de peers compartilhado entre torrents, além do limite configurado por torrent.
- Passkeys de trackers privados ocultas na interface. A API do motor não fornece estado por tracker; a coluna mostra “Indisponível” sem inventar status.
- WEBP incluído nos tipos padrão de arquivos capturados.
- Verificação automática de atualizações ao iniciar, em segundo plano, com opção persistida. A instalação começa somente após o usuário escolher “Atualizar agora”; ao final, o FlowDM pergunta se deve reiniciar.
- Instalador preparado para registrar a extensão oficial da loja nos navegadores selecionados.
- Seleção múltipla arrastando uma caixa na lista principal, com ações em lote para excluir, pausar e retomar downloads e torrents.
- Tarefas concluídas mostram “Completo”; a lista Conteúdo da janela Torrent mantém texto legível nos temas claro e escuro.
- Regressão completa e limpeza segura de avisos do compilador.

## Extensão para navegadores

A extensão oficial foi enviada para análise na Chrome Web Store e ficará disponível na loja assim que o Google aprovar. Enquanto isso, o carregamento manual sem compactação continua funcionando. Brave, Chrome e Microsoft Edge foram validados; Firefox e Opera ainda não têm suporte nesta versão.

## Validação

Suíte automatizada completa: **417 testes aprovados, nenhuma falha**. Os cenários manuais dos itens de interface e Torrent/Magnet foram aprovados durante o desenvolvimento da versão. Em máquina virtual, a instalação da 0.1.8 por cima da 0.1.7 foi aprovada; a tarefa pausada foi preservada e as opções de procurar atualizações foram conferidas no instalador e em Opções.

## Plataforma e avisos

Prévia experimental, sem assinatura digital, para Windows 10 e 11 (x64). Linux e macOS permanecem planos futuros, sem prazo anunciado. A extensão da Chrome Web Store ainda depende de aprovação do Google; a publicação na Microsoft Edge Add-ons também está pendente. Enquanto isso, a extensão continua podendo ser carregada manualmente sem compactação.

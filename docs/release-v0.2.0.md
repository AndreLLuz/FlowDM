# FlowDM 0.2.0 — prévia experimental

A versão 0.2.0 está publicada como prévia experimental para Windows 10 e 11 (x64). Linux e macOS continuam como planos futuros, sem prazo anunciado.

## O que mudou

- O instalador e o desinstalador encerram o FlowDM da bandeja antes de alterar ou remover arquivos.
- A tela de atualização mostra o progresso do download do instalador e oferece nova tentativa quando ocorre uma falha.
- O instalador prepara a integração dos navegadores selecionados e abre a loja oficial correspondente somente quando a extensão ainda não está instalada.

## Extensão para navegadores

A extensão oficial atende Brave, Chrome e Edge. As versões atualmente publicadas são 0.1.7 na Chrome Web Store (Chrome e Brave) e 0.1.8 na Microsoft Edge Add-ons. Os pacotes da extensão 0.2.0 estão preparados para envio às lojas; a publicação dessas atualizações depende da análise de cada loja. O carregamento manual sem compactação continua disponível enquanto isso. Firefox e Opera ainda não têm suporte.

## Validação

A suíte completa do Cargo passou com 442 testes aprovados, 0 falhas e 0 ignorados. Os testes da extensão, do helper/instalador e a verificação dos catálogos de idiomas também passaram.

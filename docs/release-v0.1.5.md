# FlowDM 0.1.5 — prévia experimental

A versão 0.1.5 aperfeiçoa a integração opcional entre o FlowDM e os navegadores Brave, Chrome e Microsoft Edge. É uma prévia experimental, não a versão estável 1.0.

## Destaques

- Captura automática configurável de downloads, com tamanho mínimo e regras e exceções editáveis compartilhadas entre o aplicativo e a extensão.
- Fluxo de confirmação, cancelamento e retorno do download ao navegador em caso de falha da integração.
- Extensão validada manualmente no Brave, Chrome e Edge. Brave e Chrome compartilham a integração do host; Edge usa configuração separada.
- Validação reforçada das origens, mensagens locais, URLs e nomes de arquivo; os diagnósticos evitam revelar URLs assinadas.
- Regras de exceção de endereço com curingas e lista padrão editável.
- Integração da extensão continua exigindo carregamento manual e sem compactação. Firefox e Opera ainda não têm suporte.

## Validação

A suíte automatizada completa passou com **376 testes aprovados, nenhuma falha e 2 testes ignorados**, correspondentes a fixtures locais de Torrent. Testes manuais aprovaram captura e cancelamento nos três navegadores; no Brave também foram aprovados o cold start com o FlowDM fechado e o comportamento do tamanho mínimo.

Em máquina virtual, o pacote 0.1.5 foi instalado por cima da 0.1.4, sem desinstalação. A tarefa que estava pausada em 11,09% foi preservada; o título do programa e a versão da extensão exibiram 0.1.5.

## Plataforma e avisos

A 0.1.5 é uma prévia experimental, sem assinatura digital, para Windows 10 e 11 (x64). Linux e macOS permanecem planos futuros, sem prazo anunciado. Mantenha as proteções do Windows ativas e use fontes confiáveis para downloads.
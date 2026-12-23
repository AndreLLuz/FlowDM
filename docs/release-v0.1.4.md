# FlowDM 0.1.4 — prévia experimental

A versão 0.1.4 revisa o motor de downloads HTTP/HTTPS e a apresentação do FlowDM. Continua sendo uma versão experimental, não a versão estável 1.0.

## Destaques

- Conexões HTTP/HTTPS por arquivo nas opções 1, 2, 4, 8, 16 ou 32, com padrão 8; exceções por servidor podem definir uma quantidade própria de conexões.
- Limites de velocidade global e por tarefa.
- Pausa e retomada verificadas byte a byte, com reabertura preservando tarefas e o motivo da pausa.
- Validação das respostas do servidor e retry limitado para falhas transitórias de rede.
- Velocidade exibida com média móvel de dois segundos e tempo restante mais estável.
- Filas com prioridade e limites de downloads simultâneos por fila e no total.
- Cota de volume HTTP/HTTPS por janela deslizante de horas, com pausa ao atingir o limite e retomada automática quando houver saldo.
- Links internos e marca FlowDM atualizados; executáveis com metadados de versão do Windows.

## Validação

A suíte completa passou com **338 testes aprovados, nenhuma falha e 2 testes ignorados**, correspondentes a fixtures de Torrent. Em teste manual numa máquina virtual, a instalação da 0.1.4 foi feita por cima da 0.1.3, sem desinstalação; o FlowDM abriu com uma tarefa pausada preservada.

## Plataforma e avisos

A 0.1.4 é uma prévia experimental, sem assinatura digital. Disponível para Windows 10 e 11 (x64). Linux e macOS permanecem planos futuros, sem prazo anunciado. Mantenha as proteções do Windows ativas e use fontes confiáveis para downloads.

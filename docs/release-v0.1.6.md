# FlowDM 0.1.6 — prévia experimental

A versão 0.1.6 aperfeiçoa o suporte a Torrent e Magnet do FlowDM: janela de tarefas própria, controle de pausa e retomada, integração com as filas e com o limitador global de velocidade, estabilidade de rede e revisão de privacidade. É uma prévia experimental, não a versão estável 1.0.

## Destaques

- Adicionar torrent por arquivo `.torrent` ou link magnet, com leitura de metadados, seleção dos arquivos e aviso quando o mesmo torrent já está na lista.
- Janela Torrent/Magnet com lista de tarefas (nome, tamanho, progresso, estado, seeds, peers, velocidades e tempo restante) e abas Geral, Trackers, Peers, Conteúdo e Velocidade.
- Pausar, continuar e remover torrents, inclusive fechando e reabrindo o programa; o progresso e a seleção são preservados e as peças já baixadas são conferidas na retomada.
- Torrents participam das mesmas filas dos downloads HTTP/HTTPS, com limites de simultâneos, promoção automática quando uma vaga libera e respeito ao limitador global de velocidade, dividido igualmente entre as transferências ativas. Limites de velocidade e de peers também podem ser definidos por torrent.
- Estabilidade: espera de metadados com aviso de tempo e erro claro ao esgotar, estados de "sem peers" e "sem progresso" sem travar a tarefa, recuperação automática quando a rede volta e DHT também para arquivo `.torrent`.
- Privacidade: o programa anuncia apenas o nome, sem a versão; dicas de peer embutidas no magnet são removidas ao cadastrar; a Ajuda ganhou uma seção explicando o que o BitTorrent expõe à rede e o que fica guardado no disco.

## Validação

A suíte automatizada completa passou com **403 testes aprovados, nenhuma falha e nenhum teste ignorado**, incluindo os testes locais de transferência torrent/magnet, agora ativos na suíte padrão. A regressão manual aprovou, entre outros: fila com limite de 1 entre download HTTP e torrent, limitador global compartilhado, pausar/fechar/reabrir preservando tarefas, duplicidade reconhecida, magnet sem peers com erro claro, remoção de torrent concluído preservando os arquivos e a seção de privacidade na Ajuda.

A atualização do pacote 0.1.6 por cima da 0.1.5 foi validada em máquina virtual: o programa abriu como v0.1.6, a tarefa pausada foi preservada com seu progresso e a extensão do navegador atualizou para 0.1.6.

## Limitações conhecidas

- Ajustes visuais finos ficam para as próximas versões: contraste de alguns números e grades no tema escuro, destaque da linha de estado no rodapé da janela Torrent e a taxa de transferência do torrent, que pode piscar entre atualizações em velocidades muito baixas.
- Remover uma tarefa torrent tira apenas a tarefa da lista; os arquivos baixados permanecem na pasta de destino e devem ser apagados manualmente, se desejado.

## Plataforma e avisos

A 0.1.6 é uma prévia experimental, sem assinatura digital, para Windows 10 e 11 (x64). Linux e macOS permanecem planos futuros, sem prazo anunciado. Como em qualquer cliente BitTorrent, baixar um torrent expõe seu endereço IP e o identificador do torrent a rastreadores, à rede DHT e aos peers conectados; para esconder o IP dos peers, use uma VPN confiável. Mantenha as proteções do Windows ativas e use fontes confiáveis para downloads.

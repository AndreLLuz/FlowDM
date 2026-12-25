# FlowDM 0.1.7 — prévia experimental

A versão 0.1.7 é de compatibilidade, performance e segurança: correções no tema escuro, janela de Colunas estilo IDM, limitador de velocidade redesenhado, menos consumo parado e catálogos de idiomas completos. É uma prévia experimental, não a versão estável 1.0.

## Destaques

- Velocidade do torrent estável, sem piscar em taxas baixas (média dos últimos 30 segundos).
- Excluir tarefa torrent pode apagar também os arquivos baixados, com segurança: só os arquivos que o torrent lista, dentro da pasta da tarefa.
- Janela Torrent mais clara: rótulos "Limite de download/upload", botão Aplicar que só acende quando algo muda, abas como botões do tema (sem faixa branca no tema escuro) e aba Geral preenchida ao abrir.
- Menu do botão direito da lista ganhou "Abrir janela de progresso" / "Abrir janela Torrent"; unidades de velocidade padronizadas (KiB/s e MiB/s).
- Limitador de velocidade estilo IDM: nota de aviso e caixinha "Sempre iniciar o limitador ao iniciar o FlowDM".
- Janela de Colunas estilo IDM: botão direito na linha dos títulos mostra o botãozinho "Colunas..."; mover, mostrar e ocultar refletem na lista na hora; clicar no nome só seleciona, só a caixinha marca/desmarca; a largura em pixels acompanha o arrastar manual.
- Progresso só chega a 100% ao concluir de verdade (máximo 99,99% antes); lista mostra "30,37% (Pausado)".
- Sem flash branco ao abrir janelas no tema escuro; nomes do Agendar legíveis no escuro.
- Parado, o programa acorda 4 vezes por segundo em vez de 20, gastando menos CPU.
- Textos da Ajuda atualizados e 157 textos que faltavam adicionados aos 39 catálogos de idiomas.

## Validação

Suíte automatizada completa: **404 testes aprovados, nenhuma falha**. Verificador de idiomas aprovado (658 textos em cada um dos 39 idiomas). Regressão manual na pasta oficial: download comum com pausa/retomada, magnet com velocidade estável, Colunas ao vivo, tema escuro sem flash e limitador voltando ligado ao reabrir.

## Plataforma e avisos

Prévia experimental, sem assinatura digital, para Windows 10 e 11 (x64). Linux e macOS permanecem planos futuros. Como em qualquer cliente BitTorrent, baixar um torrent expõe seu endereço IP e o identificador do torrent a rastreadores, à rede DHT e aos peers conectados; para esconder o IP dos peers, use uma VPN confiável.

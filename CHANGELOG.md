# Histórico

## 0.0.1 — 13/12/2026 — protótipo visual experimental

- Interface independente Rust/Win32, temas claro e escuro e ferramentas com ícones próprios.
- Categorias, tabela, menu contextual e redimensionamento do painel lateral.
- Confirmação, progresso em três abas e conclusão demonstrativa.
- Simulação segmentada com pausa, retomada, limitação de velocidade e animações vinculadas aos contadores simulados.
- Detalhes expansíveis e tabela das oito conexões.
- Prévias limitadas de opções e agendador.
- Quatro testes do modelo e documentação das diferenças visuais e limitações.

Não constitui versão funcional de gerenciador de downloads. A avaliação visual permanece pendente. Sem instalação, associação de protocolos ou alterações de segurança do Windows.

## Revisão após avaliação — 13/12/2026

- Mão de Parar tudo redesenhada; janelas secundárias 15% menores.
- Conexões numeradas de 1 a 20, com campos vazios nas inativas.
- Transporte experimental HTTP/HTTPS WinHTTP em utilitário separado; interface ainda simulada.
- Cinco testes novos de transporte e teste HTTPS real aprovado.

## 0.0.2 — 14/12/2026 — HTTP/HTTPS na interface
- Interface ligada a worker real; progresso, bytes e taxa derivados da transferência.
- Pausa, cancelamento, retomada validada com ETag/Range e limitador conectado ao transporte.
- Proteção contra sobrescrita; preservação de .part e encerramento coordenado dos workers.
- Tamanho desconhecido tratado sem porcentagens fictícias.
- Corrigida publicação após pausa no último byte.
- 18 testes distintos aprovados e teste visual de pausa/retomada/conclusão com SHA256 idêntico.
- Mantidas as janelas reduzidas, mão de Parar tudo própria e linhas 1–20.
- Torrent/magnet continua pendente; não houve associação de protocolos nem alteração do Windows.

## 0.0.3 - 14/12/2026 - Torrent/Magnet e acabamento visual

- Botão Magnet ao lado de Adicionar; janela experimental de BitTorrent com leitura de metadados, seleção de arquivos, limites e pausa/retomada.
- Recebimento por .torrent local ou link magnet; destino novo sem sobrescrever arquivos existentes; teste de transferência local com fixture isolada.
- Sugestão de nome de download HTTP/HTTPS a partir da URL, preservando nomes escolhidos manualmente.
- Ícones próprios aprovados na barra de ferramentas e nas categorias do painel esquerdo.
- Corrigida a utilização das cores do tema escuro para a lista de arquivos dos torrents.
- Mensagem Sobre e identificador do transporte atualizados para a versão 0.0.3.
- Limitações e avisos de dependências de terceiros documentados; não há suporte a múltiplos torrents nem extensão de navegador nesta versão.

## 0.0.4 — 14/12/2026 — HTTP/HTTPS segmentado real

- Novo motor de download com até oito conexões HTTP/HTTPS simultâneas para o mesmo arquivo, com faixas `Range` independentes.
- Teste inicial `Range: bytes=0-0` sem gravar bytes; só segmenta com `206`, `Content-Range` coerente, tamanho conhecido, ETag forte e codificação identidade.
- Servidores que ignoram Range e respondem `200` utilizam a própria resposta inicial em uma única conexão, sem baixar o arquivo duas vezes.
- Escrita concorrente em offsets explícitos (`seek_write`) do `.part` reservado, sem mistura de blocos; publicação por link exclusivo sem sobrescrever destino existente.
- Pausa, retomada e cancelamento individual com contadores independentes para cada faixa; retomada segura dentro da sessão atual.
- Limitador compartilhado por todas as faixas do mesmo arquivo; atualização das oito primeiras linhas de conexões e do mapa visual com progresso verdadeiro.
- Novos testes com servidor local: montagem exata de oito intervalos, pausa/retomada, rejeição de ETag divergente e proteção contra sobrescrita durante a publicação.
- Torrent/Magnet permanece experimental e isolado, sem mudanças funcionais; extensão de navegador e persistência ficam para versões seguintes.

Limitações conhecidas: o número de conexões ainda não é configurável pela interface, o estado não sobrevive ao encerramento do aplicativo, não há download via redirecionamentos ou `Content-Disposition` e permanece necessária uma auditoria de dependências para distribuição geral.

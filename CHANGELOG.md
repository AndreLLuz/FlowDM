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

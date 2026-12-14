# FluxoDM v0.0.2 — HTTP/HTTPS experimental

Aplicativo independente em Rust + Win32, com o IDM original como referência visual e recursos gráficos próprios.

## Executar
Abra `target\release\fluxodm.exe`. Não exige instalação ou privilégios administrativos.
Adicionar / Ctrl+N abre a confirmação: informe URL HTTP/HTTPS direta e caminho absoluto de um arquivo novo, em pasta existente. Iniciar download transfere dados reais.
Os argumentos opcionais `--url URL --output CAMINHO` apenas preenchem essa confirmação; não iniciam downloads automaticamente.

## Implementado
- Download real em segundo plano, uma conexão por arquivo, sem bloquear a interface.
- Progresso, quantidade baixada, taxa e estimativa baseados nos bytes recebidos.
- Pausa, continuação na mesma sessão, cancelamento e limitador de velocidade.
- Retomada com Range/If-Range quando há tamanho conhecido e ETag forte; recusa respostas incompatíveis.
- Arquivo temporário .part exclusivo; destinos e parciais preexistentes não são substituídos.
- Temas claro/escuro, categorias, três abas de progresso, detalhes expansíveis e linhas 1–20. Apenas a conexão utilizada recebe dados.
- Janelas menores e ícone próprio de Parar tudo revisado.

## Limites desta versão
- Histórico e configurações somente em memória; não recupera downloads após fechar o aplicativo. Interrupções preservam o .part.
- Sem redirecionamentos, autenticação automática ou cookies. URLs que respondem 3xx precisam de tratamento futuro.
- Pausar/cancelar pode aguardar a operação de rede corrente e seu timeout.
- Publicação final utiliza hard link: o volume de destino precisa suportá-lo.
- Configurações avançadas/agendador ainda são prévias; desligamento do computador não é executado. Botões de abrir arquivo/pasta na conclusão ainda indisponíveis.
- Ainda não implementados: segmentação paralela, persistência, agendamento real, FTP, BitTorrent/magnet, HLS/DASH e extensão Brave/Native Messaging.
- A categoria Torrents não significa suporte ao protocolo. Magnet e arquivos .torrent são requisitos obrigatórios para a próxima etapa funcional.

## Desenvolvimento
`cargo fmt --check`, `cargo test`, `cargo build --release`.
Sem crates de terceiros nesta etapa. WinHTTP usa validação TLS do Windows.
`src/transport.rs`: rede e arquivo parcial. `src/engine.rs`: worker e eventos. `src/model.rs`: estados. `src/ui.rs`: interface.
O utilitário separado `fluxodm-fetch.exe URL DESTINO` mantém o transporte básico, sem os controles da interface.
Consulte `docs/testes/v0.0.2.md`. A fidelidade visual continua em refinamento.

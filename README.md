# FluxoDM 0.0.4 — versão experimental

Gerenciador de downloads independente em **Rust + Win32** para Windows 10/11. O IDM é utilizado como referência de experiência de uso, mas o FluxoDM tem implementação e recursos visuais próprios.

## Executar

O executável principal compilado é `fluxodm.exe` (não exige instalador ou privilégios de administrador). Para compilar no Windows:

```powershell
cargo build --release --locked
```

O resultado padrão estará em `target\release\fluxodm.exe`. Os executáveis não são versionados no Git. Esta versão é um protótipo funcional **experimental**, não uma edição de produção.

## Downloads HTTP/HTTPS

1. Use **Adicionar** ou **Ctrl+N**.
2. Informe uma URL HTTP/HTTPS direta e selecione um caminho absoluto de arquivo em pasta existente.
3. O nome é sugerido a partir da parte final da URL, inclusive com decodificação de caracteres percent-encoded, desde que seja seguro para Windows; pode ser editado manualmente.
4. Inicie o download. A janela acompanha bytes recebidos, velocidade, estado e progresso real por conexão quando houver segmentação.
5. Pausa, continuação, cancelamento e limite de velocidade são operacionais. O arquivo temporário `.part` é preservado quando aplicável.

**Novidade 0.0.4:** arquivos HTTP/HTTPS elegíveis são transferidos com **até 8 conexões simultâneas por arquivo**, usando solicitações `Range` de bytes disjuntos; a janela exibe o progresso individual real de cada conexão. O servidor precisa responder ao teste com `206`, `Content-Range` exato, tamanho conhecido, codificação identidade e ETag forte. Se ignorar `Range` e responder `200`, o FluxoDM consome essa mesma resposta em uma conexão, sem download duplicado.

A retomada HTTP depende de comprimento conhecido e de ETag forte. O cliente valida `Range`, `Content-Range` e os identificadores recebidos, recusando dados divergentes. A pausa preserva os offsets de cada segmento **durante a sessão atual**, de modo que a retomada não repete segmentos já finalizados. Não sobrescreve arquivo de destino nem `.part` preexistentes.

**Limitações HTTP:** máximo de 8 conexões reais por arquivo nesta versão; conexões 9–20 exibidas apenas como espaço reservado. Não há escolha manual da quantidade de conexões. Sem recuperação após encerrar o aplicativo (estado de segmentos é mantido somente em memória); redirecionamentos 3xx desabilitados; sem cookies, cabeçalhos de autenticação ou detecção de nomes via `Content-Disposition`. URLs sem nome útil exigem caminho manual. Servidores sem suporte seguro a segmentos operam em conexão única.

## Torrent / Magnet (experimental)

O botão **Magnet**, ao lado de Adicionar, abre a janela experimental. Informe um link `magnet:?` ou caminho absoluto de arquivo `.torrent` local (até 16 MiB). Escolha uma **nova subpasta** de destino, leia os metadados, selecione arquivos e inicie. A janela permite pausar, continuar e definir limites de download/upload.

O BitTorrent compartilha peças com peers durante o download; ao concluir, interrompe o envio. A implementação usa `librqbit` com TLS Rust e tem validações de nome de arquivo/destino, sem sobrescrever caminhos existentes.

**Limitações torrent:** apenas **um torrent por vez**; janela separada da lista principal; sem histórico persistente ou recuperação de sessão. O suporte a magnet depende de conectividade, peers e disponibilização dos metadados. Testes com fixture local estão em `src/bin/fluxodm-torrent-fixture.rs`.

## Interface

Temas claro/escuro; barra superior e categorias com ícones aprovados, criados para o FluxoDM; painel de categorias; três abas de progresso; janelas compactas; linhas indicativas 1–20; janela de torrents com seleção múltipla de arquivos. As opções avançadas e o agendador ainda não executam todas as ações apresentadas.

## Verificação

```powershell
cargo fmt --check
cargo test --locked --offline
cargo build --release --locked --offline
```

Os novos testes HTTP de segmentos executam em loopback automaticamente, incluindo montagem exata do arquivo, pausa/retomada por segmento, ETag divergente e proteção de destino. O teste `local_torrent_and_magnet` permanece ignorado no comando padrão: exige iniciar a fixture loopback e indicar `FLUXODM_FIXTURE_ROOT`. Ver `docs/testes/v0.0.4.md`.

## Segurança e distribuição

O código desta versão mantém duas dependências transitivas com alertas conhecidos: `chrono 0.4.46` (RUSTSEC-2026-0543, manutenção descontinuada) e `ringbuf 0.4.8` (RUSTSEC-2026-0293, segurança de memória em condições específicas). Ver detalhes e riscos em `docs/testes/v0.0.3.md`. **Não considerar a auditoria encerrada nem o binário livre de vulnerabilidades.**

Não há instalação silenciosa, registro automático de links magnet, associação de protocolo, extensão de navegador, telemetria ou alterações de configuração de segurança do Windows.

## Organização

- `src/ui.rs`, `src/ui_torrent.rs`, `src/win32.rs`: interface nativa Windows.
- `src/category_icons.rs`, `src/toolbar_icons.rs`, `assets/toolbar/`: recursos gráficos próprios.
- `src/transport.rs`, `src/transport_segmented.rs`: transporte HTTP/HTTPS, segmentos simultâneos e arquivos parciais; `src/transport_segmented_tests.rs`: testes em servidor HTTP local.
- `src/engine.rs`, `src/model.rs`: worker e estados.
- `src/torrent.rs`: worker BitTorrent, metadados, seleção e progresso.
- `src/bin/`: utilitário HTTP e fixture local torrent.
- `docs/`: comparações e relatórios de testes.

Próxima etapa proposta **0.0.5**: persistência/recuperação após reiniciar o programa; em seguida filas/agendamento, extensão para Brave/Chrome/Edge e integração completa de múltiplos torrents. O motor BitTorrent experimental da 0.0.3 foi mantido sem alterações funcionais.

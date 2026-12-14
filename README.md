# FluxoDM 0.0.3 — versão experimental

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
4. Inicie o download. A janela acompanha bytes recebidos, velocidade, estado e progresso real.
5. Pausa, continuação, cancelamento e limite de velocidade são operacionais. O arquivo temporário `.part` é preservado quando aplicável.

A retomada HTTP depende de comprimento conhecido e de ETag forte. O cliente valida `Range`, `Content-Range` e os identificadores recebidos, recusando dados divergentes. Não sobrescreve arquivo de destino nem `.part` preexistentes.

**Limitações HTTP:** transferência de uma conexão por arquivo; sem recuperação após encerrar o aplicativo; redirecionamentos 3xx desabilitados; sem cookies, cabeçalhos de autenticação ou detecção de nomes via `Content-Disposition`. URLs sem nome de arquivo útil exigem caminho manual. O download real não utiliza as 20 conexões ilustrativas da janela.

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

O teste de integração `local_torrent_and_magnet` é ignorado no comando padrão: exige iniciar a fixture loopback e indicar `FLUXODM_FIXTURE_ROOT`. Ver `docs/testes/v0.0.3.md`.

## Segurança e distribuição

O código desta versão mantém duas dependências transitivas com alertas conhecidos: `chrono 0.4.46` (RUSTSEC-2026-0543, manutenção descontinuada) e `ringbuf 0.4.8` (RUSTSEC-2026-0293, segurança de memória em condições específicas). Ver detalhes e riscos em `docs/testes/v0.0.3.md`. **Não considerar a auditoria encerrada nem o binário livre de vulnerabilidades.**

Não há instalação silenciosa, registro automático de links magnet, associação de protocolo, extensão de navegador, telemetria ou alterações de configuração de segurança do Windows.

## Organização

- `src/ui.rs`, `src/ui_torrent.rs`, `src/win32.rs`: interface nativa Windows.
- `src/category_icons.rs`, `src/toolbar_icons.rs`, `assets/toolbar/`: recursos gráficos próprios.
- `src/transport.rs`: transporte HTTP/HTTPS e arquivos parciais.
- `src/engine.rs`, `src/model.rs`: worker e estados.
- `src/torrent.rs`: worker BitTorrent, metadados, seleção e progresso.
- `src/bin/`: utilitário HTTP e fixture local torrent.
- `docs/`: comparações e relatórios de testes.

Próxima etapa **0.0.4**: integração de torrents na lista principal, várias transferências concorrentes, progresso de peers/seeds e posteriormente extensão Brave/Chrome/Edge.

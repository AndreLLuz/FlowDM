# FluxoDM 0.0.5 — versão experimental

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

A retomada HTTP depende de comprimento conhecido e de ETag forte. O cliente valida `Range`, `Content-Range` e os identificadores recebidos, recusando dados divergentes. A pausa preserva os offsets de cada segmento, permitindo **continuar após fechar e abrir novamente o FluxoDM**, sem repetir as partes já gravadas e validadas. Não sobrescreve arquivo de destino nem `.part` preexistentes.

**Limitações HTTP:** máximo de 8 conexões reais por arquivo nesta versão; conexões 9–20 exibidas apenas como espaço reservado. Não há escolha manual da quantidade de conexões. Redirecionamentos 3xx desabilitados; sem cookies, cabeçalhos de autenticação ou detecção de nomes via `Content-Disposition`. URLs sem nome útil exigem caminho manual. Servidores sem suporte seguro a segmentos operam em conexão única.

## Histórico e recuperação entre execuções — novidade 0.0.5

O FluxoDM agora salva a lista de downloads HTTP/HTTPS da cópia independente em:

`%LOCALAPPDATA%\FluxoDM-Chat\downloads-v1.dat`

Para retomar um download interrompido, clique em **Pausar** e aguarde a operação terminar, ou **feche o FluxoDM normalmente**, aguardando o encerramento das transferências. Ao reabrir, os downloads anteriores aparecem na lista. Selecione o arquivo e clique em **Continuar**. O download não começa sozinho. Os registros de downloads já concluídos e de tarefas ainda não iniciadas também são preservados.

Para downloads com ETag forte e tamanho conhecido, o programa salva um pequeno arquivo `.fluxresume` junto do `.part`. Ele contém os offsets e as validações necessários para reconstruir as oito faixas sem rebaixar a verificação HTTP. Antes de retomar, o programa confere o tamanho, a data de modificação e o **SHA-256 de todos os bytes já recebidos**. Os metadados locais também têm checksum, e a gravação do histórico utiliza substituição atômica.

**Limitações importantes:** a recuperação é garantida somente quando o encerramento normal ou a pausa terminaram e os metadados foram gravados corretamente. Quedas de energia, encerramento forçado e falhas antes de salvar o checkpoint podem deixar um `.part` sem estado recuperável. O programa **não tenta adivinhar os segmentos**, nem sobrescreve arquivos existentes para forçar uma retomada. Servidores sem ETag forte e tamanho conhecido podem baixar normalmente, mas não permitem continuar um parcial depois de reiniciar. Mover ou modificar o `.part`/`.fluxresume` manualmente impede a recuperação. As URLs de download são armazenadas localmente em texto legível (inclusive parâmetros da URL), sem envio de telemetria.

Se o histórico estiver danificado, o FluxoDM avisa e **bloqueia a sobrescrita do arquivo antigo**. Uma segunda instância usando o mesmo histórico também é impedida, para evitar gravações concorrentes.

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

Os testes HTTP e de recuperação executam em loopback automaticamente, incluindo montagem exata do arquivo, pausa/retomada por segmento, reabertura real do parcial, ETag divergente, proteção de destino e detecção de corrupção dos metadados. O teste `local_torrent_and_magnet` permanece ignorado no comando padrão: exige iniciar a fixture loopback e indicar `FLUXODM_FIXTURE_ROOT`. Ver `docs/testes/v0.0.5.md`.

## Segurança e distribuição

O código desta versão mantém duas dependências transitivas com alertas conhecidos: `chrono 0.4.46` (RUSTSEC-2026-0543, manutenção descontinuada) e `ringbuf 0.4.8` (RUSTSEC-2026-0293, segurança de memória em condições específicas). Ver detalhes e riscos em `docs/testes/v0.0.3.md`. **Não considerar a auditoria encerrada nem o binário livre de vulnerabilidades.**

Não há instalação silenciosa, registro automático de links magnet, associação de protocolo, extensão de navegador, telemetria ou alterações de configuração de segurança do Windows.

## Organização

- `src/ui.rs`, `src/ui_torrent.rs`, `src/win32.rs`: interface nativa Windows.
- `src/category_icons.rs`, `src/toolbar_icons.rs`, `assets/toolbar/`: recursos gráficos próprios.
- `src/transport.rs`, `src/transport_segmented.rs`, `src/transport_persistence.rs`: transporte HTTP/HTTPS, segmentos simultâneos, metadados de retomada e arquivos parciais; módulos `*_tests.rs`: testes em servidor HTTP local.
- `src/ui_persistence.rs`: histórico local, recuperação de tarefas e proteção contra execução simultânea.
- `src/engine.rs`, `src/model.rs`: worker e estados.
- `src/torrent.rs`: worker BitTorrent, metadados, seleção e progresso.
- `src/bin/`: utilitário HTTP e fixture local torrent.
- `docs/`: comparações e relatórios de testes.

Próxima etapa proposta **0.0.6**: filas operacionais, categorias e agendamento; depois integração Brave/Chrome/Edge e integração completa de múltiplos torrents. O motor BitTorrent experimental da 0.0.3 foi mantido sem alterações funcionais.

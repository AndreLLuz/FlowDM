# Capturas simultâneas de download — FluxoDM 0.1.2

## Implementação

- O app aceita novas capturas do navegador mesmo com confirmações já abertas.
- Cada captura cria uma janela própria e mantém URL, nome, categoria e destino independentes.
- As janelas ficam levemente escalonadas para não se cobrirem por completo.
- Botões, Enter e Escape atuam na janela em foco; a janela principal volta a ser habilitada quando a última confirmação fecha.
- O nome informado pelo navegador define a categoria antes da sugestão de destino.
- Não houve mudanças de DPI, versão, instalador distribuído, release ou tag.

## Testes

- `cargo fmt --check`: PASS.
- `cargo test --locked --offline`: PASS — 116 aprovados, 2 ignorados.
- `cargo build --release --locked --offline`: PASS.
- `node docs/testes/check-extension-v012.cjs`: PASS.
- `node scripts/check-locales.cjs`: PASS — 38 catálogos, 406 strings cada.
- `docs/testes/check-four-fixes-host-v012.ps1`: PASS — handshake, bloqueio de URL file:, captura com a janela principal minimizada, duas confirmações abertas ao mesmo tempo com URLs e destinos independentes, inicialização fria e encaminhamento de segunda instância.
- `git diff --check`: PASS.

## Artefatos isolados

Executável release: `target/multiple-confirm-v012/build/release/fluxodm.exe`
Host nativo correspondente: `target/multiple-confirm-v012/build/release/fluxodm-native-host.exe`

Os artefatos e dados de teste ficam em `target`. `dist/v012`, a instalação habitual, os checkpoints e o backup externo foram preservados. Nenhum commit, push, tag ou release foi criado.

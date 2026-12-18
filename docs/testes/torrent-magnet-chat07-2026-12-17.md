# Torrent/Magnet GUI — 17/12/2026

## Resultado: PASS em ambiente local (loopback)

- Binário: target/debug/fluxodm.exe, recompilado (cargo build --locked --offline, exit 0), SHA-256 D01363293BBBD054B05705B6900EF79888EA925E2C879D6F41C6D2491FB21220. Hashes de src/ e locales/ iguais antes do build e depois do teste.
- Binário anterior guardado em target/validacao-chat07/debug-anterior (SHA-256 942425F3...).
- Fixture: fluxodm-torrent-fixture.exe (compilado às 01:24; o cargo não o recompilou), pasta nova target/validacao-chat07/fixture, tracker 127.0.0.1:63128 (escuta e resposta conferidas), seeder na porta 63129. Encerrada ao final.
- Script: docs/testes/check-torrent-gui-chat07.ps1. Log: target/validacao-chat07/torrent-gui-rodada2.log.

Passaram: .torrent e magnet em paralelo; pastas independentes; histórico salvo e restaurado; conclusão com SHA-256 correto; exclusão "Não" preserva a entrada; "Sim" remove só a entrada e mantém os arquivos; remoção persiste após reiniciar; opção de excluir do disco desativada para torrent.

## Rodada 1: falha do script, não do programa

Nove verificações passaram; depois o script esperou a antiga MessageBox de exclusão. O programa usa a janela própria "Confirmação" (botões 1803 Sim / 1804 Não). A instância de teste foi fechada com "Não" e Sair. Log: target/validacao-chat07/torrent-gui-rodada1.log.

## Ajustes somente na cópia do script

Caminhos do binário e da fixture; ShowWindow na janela principal (processo remoto inicia oculto); nova janela de confirmação. O script original não foi alterado.

## Limites

- Não testa internet real, DHT nem tracker público.
- Os 2 testes Rust de torrent marcados como ignored não foram executados nesta etapa.
- Não substitui a confirmação visual do botão Excluir pelo André (PENDENTE).

## Testes Rust ignorados (fixture nova)

PASS: 2 aprovados, 0 falhas (local_torrent_and_magnet e concurrent_torrent_sessions_resume_exact_pieces). Substitui o limite acima sobre testes ignorados. Log: target/validacao-chat07/torrent-rust-ignored.log. Fixture encerrada.

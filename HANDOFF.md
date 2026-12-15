# HANDOFF.md — FluxoDM 0.0.9 finalizada em desenvolvimento; 0.1.0 aguarda autorização

**Atualizado em 14/12/2026.** Documento de continuidade do projeto para este chat ou um novo chat, usando o Remote Desktop Commander.

## 1. Regras obrigatórias e ambiente

- **Projeto:** FluxoDM, gerenciador de downloads independente em Rust + Win32 para Windows 10/11, UI e ícones próprios aprovados.
- **ÚNICA pasta para editar código:** `C:\Users\AndreLL\Documents\FluxoDM-Chat`. Não tocar no projeto original do Work nem em outras cópias. `PROJETO.md` descreve objetivos anteriores, `docs/roadmap.md` o roteiro atual.
- **Remote Desktop Commander:** computador `DESKTOP-ANDRELL`, ID `74384fff-5c5d-4255-9a88-59fabc0a98f0`. Confirmar online antes de executar.
- **Git:** branch `main`, origem `https://github.com/AndreLLuz/FluxoDM.git`. Commit anterior v0.0.8: `dc007fb`; para o último commit local conferir `git log -1 --oneline` e `git status --short`.
- **NUNCA fazer push ao GitHub sem aprovação explícita.** Nenhum GitHub Release público até v1.0.0, salvo nova ordem do usuário.
- **NUNCA alterar** Defender, firewall, Portmaster, Registro HKCU/HKLM, associações de arquivos, protocolo Magnet, perfis reais de navegadores, extensões instaladas, configurações de segurança, inicialização automática ou programas existentes sem autorização específica. Usar perfis temporários isolados para testes.
- O usuário exige **entregar versão concluída com testes**, não reportar resultado fictício ou trabalho em background; só avançar para v0.1.0 com autorização específica. O usuário prefere continuar no chat atual até ficar lento.

## 2. Versões anteriores preservadas

- 0.0.1–0.0.3: interface nativa Rust/Win32 própria, ícones e temas, worker HTTP inicial, Torrent/Magnet experimental de um torrent separado.
- 0.0.4: até 8 conexões HTTP/HTTPS por arquivo usando `Range` e `ETag` forte; fallback segura para uma conexão; retomar segmentos.
- 0.0.5: histórico local `downloads-v1.dat` persistente, SHA-256 e gravação atômica, retomada pós-fechamento sem inicialização automática; proteção contra sobrescrever `.part`.
- 0.0.6: filas, prioridades, categorias/pastas e agendamento semanal com início/parada local, limitações por fila e global, exclusão confirmada sem apagar arquivo físico.
- 0.0.7: extensão MV3 para Brave/Chrome/Edge, menu **Baixar com FluxoDM** e envio manual `Native Messaging`; host Rust `fluxodm-native-host.exe`, IPC Win32 `WM_COPYDATA`, diálogo com confirmação. Testes navegador reais em perfis isolados aprovados.
- 0.0.8: observação de downloads oferecidos pelo navegador sem cancelamento, lista de até 35 URLs, opt-in desligado por padrão e scanner manual de mídia HTML5 direta via `activeTab+scripting`, sem DRM/HLS/DASH e sem cookies/auth. Testes reais isolados nos três navegadores aprovados.
- **HKCU dos três navegadores continua apontando para `target\release-v007\release\native-host.json`** da 0.0.7, autorizado na época. A versão 0.0.9 NÃO mudou esse registro e não instalou extensões em perfis pessoais.

## 3. v0.0.9 — arquitetura concluída

**Objetivo cumprido:** vários `.torrent` e Magnet simultâneos na lista principal, sessões individuais, persistência/retomada sob ação do usuário e interface funcional. Não interfere na lógica HTTP.

- `Cargo.toml` e `Cargo.lock`: pacote `fluxodm` 0.0.9, sem dependências Rust novas.
- `src/torrent.rs`: adapter `librqbit` com `Worker::prepare` para pasta nova, `Worker::resume_saved` para pasta preexistente verificada, seleção de arquivos, pausa, limites, stats de bytes e estado. Cada worker executa sessão de rede independente. Marcador `.fluxodm-torrent-v009` vincula SHA-256 ao caminho/URL da origem e, para `.torrent`, aos bytes do metadata; recusa marcadores ausentes/alterados, links simbólicos e pontos de reanálise/junctions ao retomar. `librqbit` revalida as peças existentes. Testes de fixture podem usar variável opt-in `FLUXODM_LOOPBACK_ONLY=1` para desligar DHT (apenas teste).
- `src/torrent_registry.rs`: novo `%LOCALAPPDATA%\FluxoDM-Chat\torrents-v1.dat` separado, JSON com esquema estrito, SHA-256, validação de ID/pasta/índices, limites de tamanho e gravação atômica. Se arquivo corrompido, preservar e bloquear gravação posterior.
- `src/ui_torrent.rs`: `TorrentJob` em `HashMap<u64,TorrentJob>`, seleção, limites e Worker individuais; popup **FluxoDM 0.0.9 - Torrent / Magnet**: URL(701), pasta(703), ler metadados(704), nova tarefa(705), arquivos(707), limites KiB/s(710/712), aplicar(713), iniciar(714), pausar(715), continuar(716), status(718), fechar(719). Cada tarefa é adicionada à lista principal; progresso atualizado por eventos e status; a janela respeita campos enquanto usuário digita.
- `src/ui.rs`: título main `FluxoDM v0.0.9 - Torrent`, controle de todos os workers, abertura de detalhes por clique, ações Start/Pause/Resume/Delete da barra, restauração e salvamento sem iniciar rede automaticamente, encerramento coordenado.
- `src/ui_persistence.rs`, `src/queues.rs`, `src/ui_queues.rs`: catálogo HTTP `downloads-v1.dat` e filas `queues-v1.dat` permanecem distintos e **filtram torrents**. Torrents aparecem na mesma lista principal, mas não são escalonados pelo agendador HTTP.
- `browser-extension/manifest.json`, `popup.html`, `src/browser_bridge.rs`, `src/browser_ipc.rs`: versões para v0.0.9; protocolo Native Messaging versão 1 compatível. Nenhuma permissão extra de extensão nesta etapa.
- `scripts/Prepare-NativeHost-v009.ps1`, `Register-NativeHost-v009.ps1`: manifesto local v009 preparado com IDs de testes sem escrita HKCU. O script de registro exige autorização antes do uso; não o executar por conta própria.

## 4. Testes de desenvolvimento e reprodução

- `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `cargo build --release --locked --offline --target-dir target\release-v009`: sucesso. Dois testes `torrent::transfer_tests` ficam **ignorados por padrão**, pois exigem fixture local e foram **executados explicitamente**.
- `target\debug\fluxodm-torrent-fixture.exe target\torrent-fixture-v009` cria seed local `primeiro.bin`, `segundo.bin` e arquivos `fixture.torrent` e `magnet.txt`. Rodar com a fixture em execução e `FLUXODM_FIXTURE_ROOT` apontando a esse diretório:
  `cargo test --locked --offline --bin fluxodm torrent::transfer_tests::local_torrent_and_magnet -- --ignored --nocapture` — **PASS**.
  `cargo test --locked --offline --bin fluxodm torrent::transfer_tests::concurrent_torrent_sessions_resume_exact_pieces -- --ignored --nocapture` — **PASS**. Dois torrents simultâneos, interrompidos e retomados em pasta existente, arquivos finais byte a byte idênticos aos seeds.
- `docs/testes/check-torrent-gui-v009.ps1`: **GUI E2E PASS**: dois torrents reais na lista, duas pastas separadas com marcador, pausa/fechamento, catálogo salvo, reabertura restaurando duas tarefas, retomada individual, conclusão e SHA-256 de **quatro arquivos finais**, histórico concluído persistido. **Exclusão de torrent com Não/Sim** testada: não preserva a entrada; sim exclui somente o registro (arquivos permanecem), e a remoção sobrevive a novo reinício. Teste usa sandbox `target\torrent-gui-v009-<GUID>` e `FLUXODM_LOOPBACK_ONLY=1`; nunca misturar com perfil real. **Nota técnica:** ao verificar hashes de arquivos BitTorrent, primeiro feche o app normalmente; enquanto o `librqbit` mantém handles exclusivos, PowerShell Get-FileHash falha. Antes do fechamento, o teste valida o estado persistido completo.
- `docs/testes/check-native-v009.ps1`, `check-default-folders-v009.ps1`, `check-delete-v009.ps1`, `check-queue-integration-v009.ps1`: **PASS**. Inclui 3 downloads HTTP com prioridade, limites, recuperação e SHA-256 correto.
- `docs/testes/check-scheduler-v009.ps1`: **PASS**: início programado observado às **21:17:00**, parada às **21:18:00** em 14/12/2026.
- `node docs/testes/check-extension-v009.cjs`, `check-browser-capture-v009.cjs`, `check-browser-media-v009.cjs`: **PASS** com Brave, Chrome e Edge reais em perfis de teste, sem alteração de perfis habituais.
- Relatório com tabela de resultados e limites: `docs/testes/v0.0.9.md`. README e CHANGELOG atualizados.
- Compilar binários para `target\release-v009\release\fluxodm.exe` e `fluxodm-native-host.exe`. O manifesto `native-host.json` foi preparado ali, porém não registrado no sistema.
- Verificar status Git **limpo** após commit local final e não executar push.

## 5. Segurança, limitações e próximos passos

- Embora v0.0.9 tenha passado no fluxo local, o aplicativo é **experimental**, não certificado para redes externas e Windows 10/11 em computadores diferentes. Magnet exige peers/tracker, redes restritivas podem impedir metadados ou downloads.
- Torrent é restaurado **pausado** após reabrir. Retomada requer metadados locais ainda acessíveis ou magnet válido, marcador de pasta intacto e verificação pelo motor. Nenhum torrent inicia sozinho na reabertura; excluir da lista **não apaga arquivos físicos**. Limite operacional 100 tarefas no painel por sessão e histórico validado de até 200 registros.
- Filas/agendamento da 0.0.6 são só HTTP. HTTP continua limitado a 8 segmentos elegíveis, sem redirect 3xx, cookies/auth e `Content-Disposition`. Extensão 0.0.8 observa links sem downloads automáticos, não suporta DRM/HLS/DASH.
- Pendências de auditoria transitiva `chrono 0.4.46` e `ringbuf 0.4.8`, estabilidade para uso público, instalador, portabilidade e políticas de distribuição.
- **Próxima versão sugerida: 0.1.0** (opções avançadas, ajuste de interface, escolha do número de conexões HTTP). **NÃO COMEÇAR** até autorização explícita do usuário. Em caso de novo chat, entregar este HANDOFF e conferir o último commit no Git antes de trabalhar.

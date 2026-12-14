# HANDOFF.md — FluxoDM v0.0.8 concluída em desenvolvimento; v0.0.9 aguarda aprovação

**Atualizado:** 14/12/2026. Este documento permite continuar pelo Remote Desktop Commander no chat atual ou em outro, se ficar lento.

## 1. Identidade, segurança e escopo

- **Aplicativo:** FluxoDM, gerenciador de downloads Rust + Win32, Windows 10/11, identidade visual própria aprovada.
- **Única pasta autorizada para editar o código:** `C:\Users\AndreLL\Documents\FluxoDM-Chat`. Não modificar o projeto original gerado pelo Work nem outras cópias.
- **Computador Remote Desktop Commander:** `DESKTOP-ANDRELL`, ID `74384fff-5c5d-4255-9a88-59fabc0a98f0`.
- **Git local:** branch `main`; repositório `https://github.com/AndreLLuz/FluxoDM.git`. A versão 0.0.7 terminou no commit `f8d3997`. Conferir `git status --short` e `git log -1 --oneline` para identificar o commit definitivo da 0.0.8.
- **Não fazer git push sem autorização expressa.** Não publicar GitHub Releases nem enviar extensão para lojas antes do planejamento da 1.0.0.
- **Não alterar** Defender, firewall, Portmaster, inicialização, associação de arquivos, protocolos, configurações de segurança do navegador ou Registro HKCU/HKLM sem autorização específica. Não alterar permissões nos perfis pessoais dos navegadores nem instalar a extensão neles silenciosamente.
- **Não iniciar v0.0.9** sem autorização expressa do usuário após receber o resumo de conclusão da 0.0.8.

## 2. Estado resumido 0.0.1–0.0.7

- HTTP/HTTPS WinHTTP real, até 8 conexões `Range` por arquivo elegível, retomada por ETag forte, proteção de arquivo destino e `.part`, progresso real, pausa/limite de velocidade.
- Catálogo de downloads persistente com SHA-256 e gravação atômica; tarefas recuperáveis são restauradas pausadas. Filas/categorias/prioridades, limites globais e por fila, pastas por categoria e agendamento semanal HH:MM.
- Exclusão confirmada, sem remover arquivos físicos; interface Win32 com ícones aprovados. Magnet/Torrent experimental isolado em janela separada, máximo de um torrent.
- Na 0.0.7: extensão Chromium MV3, menu **Baixar com FluxoDM**, opção de desligar, exceções de domínio, Native Messaging Rust protocolo 1 (`hello`/`download`), IPC Win32 via `WM_COPYDATA`, janela de confirmação e recusa quando ocupada.
- A integração 0.0.7 foi validada em **Brave, Chrome e Edge reais com perfis isolados**, arquivos HTTP de 1024 bytes comprovados. Registro HKCU da 0.0.7 foi autorizado para os três navegadores, mas a extensão não foi instalada nos perfis pessoais.

## 3. v0.0.8 — implementação e arquivos

- `Cargo.toml`, `Cargo.lock`: versão 0.0.8; sem dependências Rust novas.
- `src/browser_bridge.rs`, `src/browser_ipc.rs`, `src/ui.rs`, `src/ui_queues.rs`: host e janela atualizados para `FluxoDM v0.0.8 - Captura`, agendador 0.0.8, resposta `hello.release=0.0.8`, protocolo 1 preservado.
- `browser-extension/manifest.json`: MV3 versão 0.0.8 com permissões `downloads` e `scripting` adicionais, além de `activeTab`, `nativeMessaging`, `contextMenus`, `storage`. **Sem** `host_permissions` permanentes, cookies, `webRequest` ou interceptação.
- `browser-extension/capture.js`: regras de URL, listas de extensão/MIME e exclusão de links HLS/DASH, credenciais, query/fragmento para detecção automática. Nomes de domínio excluídos continuam válidos.
- `browser-extension/background.js`: observa `chrome.downloads.onCreated` **somente se opção ativada**; captura URLs sem tocar no download original, grava até 35 registros locais deduplicados, gravação serializada contra simultaneidade, retorno de lista/limpeza, envio manual por Native Messaging. Menu contextual recriado sem duplicação na atualização.
- `browser-extension/page-scan.js`: apenas sob clique no popup, consulta elementos HTML5 `video`, `audio`, `source` e links diretos visíveis, até 40 candidatos. Ignora mídia com EME `mediaKeys` ativo, URLs `blob:`/`data:`; somente HTTP/HTTPS.
- `browser-extension/popup.html` e `popup.js`: opções independentes de observar downloads comuns e downloads de mídia (desligadas por padrão); botão **Procurar mídia nesta aba** (`activeTab` + `scripting`); lista local com envio individual ao FluxoDM e botão limpar. Sem download ou cancelamento automático.
- `scripts/Prepare-NativeHost-v008.ps1` e `Register-NativeHost-v008.ps1`: novo manifesto no diretório da build e registro opcional separado. **Não foi feita alteração HKCU nesta versão.**
- `docs/testes/check-extension-v008.cjs`: testes Node de regras/consentimento/MIME/privacidade, limite 35, concorrência, bloqueios, EME e scanner.
- `docs/testes/check-browser-capture-v008.cjs`: testes de observação em navegadores reais com profiles/Downloads exclusivamente em `target/browser-test-v008`.
- `docs/testes/check-browser-media-v008.cjs`: testa scanner real em três navegadores, usando uma **cópia descartável da extensão** com `host_permissions` apenas para `http://127.0.0.1/*`; produção continua sem acesso permanente. Não confundir com teste de `activeTab` concedida pela ação de usuário.
- `docs/testes/check-native-v008.ps1`, `check-default-folders-v008.ps1`, `check-delete-v008.ps1`, `check-queue-integration-v008.ps1`, `check-scheduler-v008.ps1`: regressões Win32 compiladas para a 0.0.8; arquivos PowerShell em UTF-8 com BOM para Windows PowerShell 5.
- Relatório detalhado em `docs/testes/v0.0.8.md`, orientação de uso no `README.md`, histórico no `CHANGELOG.md` e planejamento em `docs/roadmap.md`.

## 4. Build e testes aprovados

- `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `cargo build --release --locked --offline --target-dir target\release-v008`.
- **83 execuções de testes Rust aprovadas** (54 app, 25 fetch, 4 host; 4 testes repetidos entre suites), 1 fixture BitTorrent ignorada intencionalmente.
- `node docs/testes/check-extension-v008.cjs`: **PASS**.
- `node docs/testes/check-browser-capture-v008.cjs`: **PASS** Brave/Chrome/Edge — cada browser baixou PDF de 1024 bytes, manteve download original e adicionou o link ao histórico; URL com query/assinatura excluída.
- `node docs/testes/check-browser-media-v008.cjs`: **PASS** Brave/Chrome/Edge — scanner real DOM encontrou vídeo MP4 e link áudio MP3, ignorando `blob:` e playlist HLS; regra EME foi checada por teste unitário.
- `node docs/testes/check-browser-integration-v007.cjs`: **PASS** com a extensão 0.0.8 usando o **host/GUI 0.0.7 ainda registrados**, validando retrocompatibilidade de envio manual em três navegadores. Não confundir com teste do host 0.0.8 registrado.
- `docs/testes/check-native-v008.ps1`: **PASS**, host 0.0.8 real via stdin/stdout e app 0.0.8 em sandbox com GUI quente/fria; recusa inválido/ocupado.
- `docs/testes/check-default-folders-v008.ps1`, `check-delete-v008.ps1`, `check-queue-integration-v008.ps1`: **PASS**, incluindo três downloads HTTP e SHA-256 idêntico ao servidor, limites e persistência.
- `docs/testes/check-scheduler-v008.ps1`: **PASS**, início programado 14/12/2026 às **20:44:00** e parada às **20:45:00**, ambos observados.
- Validar `git diff --check`, status limpo e commit local final antes de anunciar conclusão.

## 5. Onde estão os executáveis / Native Messaging

- `target\release-v008\release\fluxodm.exe` e `fluxodm-native-host.exe` são a nova build local, sem instalador.
- `target\release-v008\release\native-host.json` foi **preparado** para a extensão de teste `pnbiigcecedndhbepnobijmgnkhifmag`. Não substituir IDs de perfis pessoais sem conferi-los.
- As chaves HKCU existentes para Brave/Chrome/Edge continuam apontando para **`target\release-v007\release\native-host.json`**. **Não modificar esse registro sem autorização específica do usuário**, conforme decisão anterior.
- Os testes da extensão real usam perfis isolados e os do host 0.0.8 não precisam de alteração de registro. O manifesto test-only de mídia tem ID de extensão diferente por ter outra pasta e permissão de loopback exclusiva.

## 6. Limitações e segurança

- A versão 0.0.8 **não intercepta, pausa, cancela nem redireciona automaticamente** downloads do navegador. Ela observa links com opção desligada por padrão e oferece envio manual ao FluxoDM; nunca duplica transferências automaticamente.
- Sem streaming HLS/DASH, DRM, mídia em iframes sem acesso, captura de cookies/tokens, autenticação, redirects 3xx ou suporte a `Content-Disposition` no motor HTTP. URLs com query/fragmento não são armazenadas automaticamente.
- O IPC local `WM_COPYDATA` não autentica criptograficamente outros processos locais; o host verifica a origem e URLs e exige confirmação do usuário no diálogo.
- Histórico `chrome.storage.local` e o catálogo Rust são locais e contêm links em texto legível. Manter computadores confiáveis, não publicar como auditado.
- Ainda há alertas transitivos antigos de `chrono 0.4.46` e `ringbuf 0.4.8`; ausência de auditoria de distribuição e testes extensos em outras máquinas.

## 7. PRÓXIMA v0.0.9 — somente com autorização

O roteiro propõe integrar **múltiplos downloads de Torrent/Magnet** à lista principal, com sessões independentes, histórico/retomada e controles consistentes, preservando HTTP/HTTPS, filas e extensão. Não antecipar esse código na 0.0.8 e não implementar nada da 0.0.9 antes da resposta explícita do usuário.

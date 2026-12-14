# HANDOFF.md — FluxoDM 0.0.6 concluído; preparar versão 0.0.7

**Última atualização:** 14/12/2026. Este documento é para continuar o desenvolvimento em um NOVO CHAT, via Remote Desktop Commander, depois da confirmação explícita do usuário.

## 1. Identidade e proteção do projeto

- Nome: **FluxoDM**, gerenciador de downloads nativo para Windows 10/11, desenvolvido em **Rust + Win32**.
- **Pasta permitida para alterações:** `C:\Users\AndreLL\Documents\FluxoDM-Chat` (cópia independente). NÃO modificar, apagar ou misturar com o projeto original do Work.
- Computador conectado: `DESKTOP-ANDRELL`, via plugin **Remote Desktop Commander**. Deve estar online antes de executar comandos.
- Repositório Git da cópia: `https://github.com/AndreLLuz/FluxoDM.git` (`origin`, branch `main`). **O código 0.0.5 já está no GitHub**, commit `60509d4`. A 0.0.6 foi concluída/testada e registrada em **commit LOCAL** (confirme o hash exato em `git log -1 --oneline`), sem push automático: qualquer push futuro exige solicitação/consentimento explícito do usuário.
- **Não criar GitHub Releases até chegar à 1.0.0**. Não enviar EXE nem ZIP público ao GitHub na 0.0.6/0.0.7.
- Preserve a identidade visual e os ícones originais aprovados. O logo F/globo/seta foi incorporado a `assets/fluxodm.ico` e confirmado na barra de tarefas/título.
- Não alterar Defender, firewall, associações de arquivos, registro de protocolos magnet, inicialização, extensões ou permissões do Windows sem solicitação específica.
- Usuário quer iniciar um novo chat para a **0.0.7** após a entrega completa da 0.0.6. Não iniciar a 0.0.7 sem confirmação.

## 2. Estado de conclusão da 0.0.6

A 0.0.6 está **concluída como prévia experimental para desenvolvimento**, não considerada versão estável para distribuição. Recursos finalizados:

- Gestão de filas HTTP/HTTPS: Principal, Sincronização, até oito filas, criação/edição/exclusão, tarefas atribuídas a filas, alterações de ordem (Subir/Descer), fila padrão.
- Limites independentes por fila e global (1–16 downloads simultâneos); cada arquivo pode usar até oito conexões HTTP/HTTPS segmentadas, como na 0.0.4.
- Iniciar/parar fila e parar/retomar tarefas; despacho da fila respeita prioridades, limite por fila e limite global; configurações preservadas após fechar/reabrir.
- Agendamento semanal com início/parada pelo relógio local do Windows HH:MM, dias da semana, cruzamento de meia-noite e opção de iniciar a fila ao abrir (desativada por padrão).
- Subpastas por categoria criadas em Downloads do usuário: Compactados, Documentos, Música, Programas, Vídeos e Torrents; sugestão por extensão e configuração manual de destino/pastas preservada.
- Persistência isolada `%LOCALAPPDATA%\FluxoDM-Chat\queues-v1.dat` (SHA-256, gravação atômica), combinada ao catálogo HTTP `downloads-v1.dat` anterior. Incompatibilidades/corrupção não são sobrescritas silenciosamente.
- Exclusão por botão Excluir com confirmação Sim/Não, **Não como padrão**; Concluídos remove registros concluídos. Exclusão não apaga arquivos físicos do usuário.
- Novo ícone original `assets/fluxodm.ico` embutido no EXE via Windows SDK `rc.exe` chamado por `build.rs`. O usuário conferiu o ícone nas janelas/taskbar.

## 3. Verificação realmente realizada

- `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `git diff --check` aprovados.
- **75 testes unitários/HTTP aprovados** (50 principal + 25 utilitário), **1 teste de fixture BitTorrent ignorado** intencionalmente.
- `docs/testes/check-default-folders-v006.ps1`: criação das seis pastas e persistência do plano isolado — PASS.
- `docs/testes/check-delete-v006.ps1`: não/sim na exclusão, nenhuma remoção física — PASS.
- `docs/testes/check-queue-integration-v006.ps1`: três downloads HTTP reais de loopback, terceiro posto em primeira prioridade, limite de uma transferência global e por fila, parar/reiniciar fila na mesma sessão, três saídas completadas com SHA-256 idêntico, catálogo e limites restaurados após encerrar/reabrir — **PASS**.
- `docs/testes/check-scheduler-v006.ps1`: sugestão correta de arquivo PDF em Documentos, início agendado **19:34:01** e parada **19:35:01** em 14/12/2026, horário local, verificados em interface Win32 real — **PASS**.
- Usuário confirmou visualmente o ícone na barra de título e taskbar do Windows.
- Servidor local de teste: `docs/testes/http-range-v006.cjs`, somente `127.0.0.1`, SHA-256 determinístico, ETag forte e Range.
- Os scripts usam `USERPROFILE` e `LOCALAPPDATA` temporários, não os dados reais do usuário. ***Em testes Win32 entre processos***, use `SendMessageW(WM_SETTEXT)` / `SendMessageW(WM_GETTEXT)` para campos EDIT, não `SetWindowTextW` / `GetWindowTextW` (isso causava falsos erros e foi solucionado).

Os detalhes e riscos restantes constam de `docs/testes/v0.0.6.md` e `README.md`.

## 4. Arquitetura e arquivos

- `Cargo.toml`/`Cargo.lock`: crate Rust `fluxodm` versão `0.0.6`; executável nativo Windows. Dependências `librqbit`, `tokio`, `ring`, `anyhow`.
- `src/main.rs`: entrada; inclui módulos de UI, motor, modelo, filas, transporte e Torrent.
- `src/ui.rs`: janela Win32 principal, toolbar, menus, linhas da lista, confirmação de downloads, progresso, estados, comandos, mensagens da GUI.
- `src/ui_queues.rs`: operação e interface das filas, limites, despacho, horários com relógio Windows, comando Agendar, início/parada, atualização de status.
- `src/queues.rs`: modelos `Queue`/`QueuePlan`, classificação por extensão, pastas por categoria, serialização/deserialização validada SHA-256, `schedule_due`, testes unitários.
- `src/ui_persistence.rs`: catálogo HTTP `downloads-v1.dat`, restauro no início, encerramento coordenado e proteção contra duas instâncias.
- `src/transport.rs` + `src/transport_segmented.rs` + `src/transport_persistence.rs`: WinHTTP, validação Range/ETag, 1–8 segmentos, pausa/retomada, checkpoint `.fluxresume`, parcial `.part`.
- `src/engine.rs`: worker por transferência, canais de progresso; `src/model.rs`: estrutura `Download` e enum `Status`.
- `src/torrent.rs` e `src/ui_torrent.rs`: Torrent/Magnet **experimental e isolado**, não faz parte das filas HTTP.
- `src/win32.rs`: FFI/estruturas Win32; `src/toolbar_icons.rs`, `src/category_icons.rs` e `assets/toolbar/`: ícones gráficos próprios.
- `assets/fluxodm.ico`: ícone do EXE; `build.rs` gera/linka recurso Windows por `rc.exe`. `app.manifest` incorporado.
- `docs/roadmap.md`: planejamento; `CHANGELOG.md`, `README.md` e `docs/testes/v0.0.6.md`: estado, instruções e limitações.

## 5. Executar e testar

No PowerShell:
```powershell
Set-Location 'C:\Users\AndreLL\Documents\FluxoDM-Chat'
cargo fmt --check
cargo check --locked --offline
cargo test --locked --offline
cargo build --release --locked --offline --target-dir target\release-v006
git status --short
git log -1 --oneline
```

EXE atual no computador:
`C:\Users\AndreLL\Documents\FluxoDM-Chat\target\release-v006\release\fluxodm.exe`.
O usuário abre pelo **Windows+R** usando o caminho do EXE entre aspas. Para testes GUI do futuro, feche qualquer FluxoDM já aberto antes e use as cópias temporárias de perfil.

## 6. Limitações intencionais e riscos

- O programa é **prévia experimental**; testes intensivos em outras máquinas Windows 10/11, DPI, rede ruim, energia e auditoria de segurança permanecem antes da 1.0.0.
- HTTP sem redirecionamento 3xx, autenticação/cookies ou leitura de `Content-Disposition`. URL opaca/assinada pode não revelar o nome do arquivo; sugerir nomes úteis e integração com navegadores está na próxima fase.
- A recuperação entre processos exige bytes verificáveis, tamanho e ETag forte, com checkpoint válido. Se interromper muito cedo (antes de bytes verificados/metadados), pode haver `.part` sem `.fluxresume`; o app se recusa a sobrescrever para proteger dados. Isto é segurança deliberada, mas pode precisar UX de recuperação manual/limpeza segura posteriormente.
- Agendamento só funciona com app **aberto**; não é serviço Windows; horários perdidos não são retroativos. Estado de fila ativa não volta automaticamente a menos que usuário marque a opção.
- BitTorrent apenas um torrent, sem lista principal ou persistência; integração completa prevista para 0.0.9.
- Dependências transitivas com alertas conhecidos: `chrono 0.4.46` (RUSTSEC-2026-0543) e `ringbuf 0.4.8` (RUSTSEC-2026-0293). Não prometer binário sem vulnerabilidades.
- Ícones/nomes do IDM são **referência funcional**, não reproduzir marcas, imagens, código ou recursos proprietários do IDM.

## 7. Próximo desenvolvimento APÓS confirmação: versão 0.0.7

Objetivo: integração opt-in com navegadores **Brave, Chrome e Edge** via uma extensão Chromium original e Native Messaging:

1. Planejar extensão Manifest V3, host nativo Windows e handshake seguro antes de implementar; priorizar compatibilidade Brave.
2. Comunicação com o FluxoDM via Native Messaging (mensagens length-prefixed), validação rígida de origem/ID da extensão, tipos, URLs, tamanho e caminhos. Não executar texto recebido como comandos de terminal.
3. Captura de links HTTP/HTTPS diretos pelo navegador, menu contextual **Baixar com FluxoDM**, opção de desativar captura e regras de exceção. Não interferir em downloads sem consentimento.
4. Integração com o diálogo de download já existente e categorias/filas da 0.0.6, sem quebrar persistência, ETag ou limites simultâneos.
5. Registro do Native Messaging Host em HKCU **apenas com autorização explícita do usuário**, sem alterações silenciosas no registro, configurações do Brave, associações de arquivos ou firewall.
6. Testar com servidor local e depois Brave, Chrome e Edge (quando instalados); documentar instalação/desinstalação, permissões e riscos.
7. Não misturar nesta etapa captura avançada de vídeos HLS/DASH, planejada para 0.0.8, nem múltiplos torrents da 0.0.9.

**Parada obrigatória:** não executar tarefas da 0.0.7 até o usuário confirmar no novo chat.

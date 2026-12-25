# FlowDM 0.1.6 — regressão do item 09

Data: 2026-12-25. Branch `work/torrent-magnet-0.1.6`, base no commit `97cbe65` (item 08), sem push.

## 09A — regressão automatizada

Executada na pasta oficial, sobre o HEAD do item 08:

- `cargo test --locked`: 401 aprovados, 0 falhas, 2 ignorados (311 no binário principal + 64 no `fluxodm-fetch` + 26 no `fluxodm-native-host`).
- `node scripts/test-browser-capture-rules.cjs`: PASS.
- `node scripts/test-browser-download-races.cjs`: PASS.
- Build release concluído, apenas com os avisos de código não usado já conhecidos.
- Os 2 testes ignorados (`concurrent_torrent_sessions_resume_exact_pieces` e `local_torrent_and_magnet`, em `src/torrent.rs`) foram rodados com fixture local nova e passaram (2 aprovados, 0 falhas, 8,71s).

Em seguida os dois testes foram tornados autossuficientes (fixture local em 127.0.0.1 criada pelo próprio teste, sem executável externo nem `FLUXODM_FIXTURE_ROOT`) e os `#[ignore]` removidos. Validação na cópia isolada e depois na pasta oficial:

- `cargo test --locked`: **403 aprovados, 0 falhas, 0 ignorados**.

Observação: `scripts/check-locales.cjs` falha no HEAD por dívida de localização anterior à 0.1.6 (150 literais de interface sem chave nos catálogos, o primeiro `Servidor`); não é regressão desta versão e ficou fora do item 09.

## 09B — regressão manual de combinações

Executada na cópia isolada `FluxoDM-Lion` (build release do item 09), com o Ubuntu 26.04.1 por HTTP e por magnet na fila Principal. Configurações temporárias restauradas ao fim (fila em 1 simultâneo, limitador global desligado em 512).

1. **Fila com limite 1:** HTTP baixando, torrent iniciado ficou "Na fila" sem transferir; ao pausar o HTTP, o torrent foi promovido automaticamente para a vaga. Aprovado (repetido duas vezes).
2. **Limitador global compartilhado:** com teto de 1024 KiB/s e os dois ativos, HTTP e torrent dividiram o teto (médias de ~0,55 e ~0,51 MB/seg pelo progresso); ao desligar o limitador, os dois liberaram juntos. Aprovado.
3. **Pausar, fechar e reabrir:** fechar de verdade pela bandeja e reabrir manteve as duas tarefas paradas com progresso (HTTP 82,41%, Magnet 89,91%), nada retomou sozinho; ao continuar, o torrent conferiu as peças já baixadas e seguiu até concluir 100,00% (6482409472/6482409472 bytes verificados). Aprovado.
4. **Duplicidade:** colar o mesmo magnet do Ubuntu reconheceu a tarefa existente, sem criar tarefa nova. Aprovado.
5. **Magnet falso sem peers:** aviso de espera de metadados aos 15s e Erro claro aos 120s ("Tempo esgotado ao obter metadados"). Aprovado.
6. **Remover tarefa torrent concluída:** a tarefa saiu da lista (opção de excluir do disco desabilitada para torrent) e a ISO de 6,03 GB permaneceu na pasta de destino. Aprovado.
7. **Ajuda:** capítulo Torrent e Magnet abre e a seção "Privacidade do torrent" está no fim. Aprovado.

Observações registradas para depois da 0.1.6, sem correção neste item: a taxa de transferência do torrent some/pisca entre atualizações em velocidades baixas (proposta: manter a última taxa visível até chegar a próxima) e liberar a opção de excluir os arquivos do torrent junto com a tarefa, apagando só os arquivos listados pelo torrent.

## 09C — máquina virtual

Roteiro preparado para executar com o pacote do item 10, antes de publicar: instalar a 0.1.5 limpa na VM, criar tarefa HTTP e tarefa torrent, atualizar para o pacote 0.1.6 por cima e conferir que tarefas, filas, limites e progresso são preservados e retomam. A execução depende do pacote final e fica como etapa pré-publicação do item 10.

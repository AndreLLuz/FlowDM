# Revisão Cloud — correções e validações obrigatórias da 0.1.2

Data de incorporação: 16/12/2026  
Projeto autorizado: `C:\Users\AndreLL\Documents\FluxoDM-Chat`  
Branch observada: `work/portable-browser-0.1.2`  
Commit observado antes desta documentação: `0f43645 docs: replace showcase images with recropped versions`

## Regra principal

A revisão Cloud foi **somente leitura** e não reproduziu os problemas. Portanto, não tratar as observações como defeitos confirmados e não reaplicar cegamente correções que talvez já tenham sido feitas depois da revisão. A próxima sessão deve inspecionar o código atual, histórico, testes e documentação, confirmar cada comportamento e corrigir apenas o que ainda estiver errado. A atualização do HANDOFF em 16/12 já registra correções recentes no fluxo Brave e na captura automática; comparar essas alterações com os cinco pontos abaixo antes de decidir.

## Antes de qualquer alteração de código

1. Verificar novamente branch, HEAD, `git status --short`, diffs staged/unstaged, arquivos não rastreados e backups.
2. **Não fazer commit imediatamente.** Há muitas alterações locais e arquivos novos, inclusive `packaging/BrowserSetup.cs`. Separar o que pertence ao estado funcional atual e o que deve ser preservado.
3. Perguntar ao usuário o que fazer com as imagens soltas na raiz antes de incluí-las em qualquer commit. Na inspeção de 16/12 foram encontradas:
   - `paypal_crop.png`
   - `pix_corrigido.png`
   - `Pay_Pal_Logo_wine_86248225b5.svg`
   - `Pix_(Brazil)_logo.svg`
4. Após essa conferência e a decisão do usuário sobre as imagens, criar **commit local apenas, sem push**, contendo somente arquivos revisados e aprovados. Não descartar nem sobrescrever alterações existentes.

## Itens a confirmar e corrigir se ainda reproduzirem

### 1. Download perdido ao iniciar o app fechado — prioridade máxima

Arquivos para inspeção: `src/browser_bridge.rs`, `src/ui_persistence.rs` e fluxo de encaminhamento entre instâncias.

Hipótese da revisão: com o app fechado, o host responde `ok` logo após iniciar o processo e a extensão cancela o download no navegador; a segunda instância restaura a janela e encerra sem encaminhar a URL. A busca da janela pelo título também pode falhar se uma versão anterior estiver aberta.

Comportamento desejado, se confirmado:
- iniciar o app sem descartar a URL;
- aguardar a janela/instância ficar pronta, com timeout;
- encaminhar a URL por `forward_to_running`;
- responder `ok` somente quando o resultado for `Delivered`;
- em timeout, falha ou ausência de confirmação, não cancelar o download do navegador;
- tratar instância de versão anterior sem depender de título que contenha exatamente a versão atual.

### 2. Diálogo “Salvar como” duplicado

Arquivo para inspeção: `browser-extension/background.js`.

Hipótese: captura em `downloads.onCreated` concorre com o fluxo nativo de definição do nome do arquivo.

Comportamento desejado, se confirmado:
- mover a captura automática para `downloads.onDeterminingFilename`;
- retornar `true` conforme o contrato da API e chamar `suggest()` em todos os caminhos, inclusive erro/ignorado;
- impedir tratamento duplicado do mesmo download;
- **não** contornar o problema desligando a preferência “Perguntar onde salvar”.

### 3. Confirmação atrás do navegador

Arquivo para inspeção: `src/ui.rs`, função `receive_browser_link`.

Hipótese: `ShowWindow` sozinho não garante que a confirmação fique em primeiro plano.

Comportamento desejado, se confirmado:
- restaurar/mostrar a janela e tentar trazê-la à frente com as APIs Win32 apropriadas, incluindo `SetForegroundWindow`;
- considerar as restrições de foco do Windows e os casos de app minimizado ou residente na bandeja;
- se o Windows bloquear a tomada de foco, fornecer comportamento alternativo previsível, sem perder a confirmação nem o download.

### 4. URLs sem extensão explícita

Arquivo para inspeção: `browser-extension/capture.js`.

Confirmar se a detecção de tipo/nome considera também `item.filename`, além da URL. Corrigir somente se nomes/arquivos sem extensão continuarem sendo classificados incorretamente.

### 5. Organização do HANDOFF

Manter um resumo atual e autoritativo no topo de `HANDOFF.md`, sem pendências históricas contradizendo o estado atual. Mover o histórico extenso para arquivo separado, se ainda necessário, e deixar no topo:
- versão/branch/commit atuais;
- estado real do trabalho e dos pacotes;
- testes efetivamente executados e limitações;
- próximos passos e proibições;
- link para este checklist e para os relatórios de teste.

## Matriz mínima de testes — Brave

Executar com “Perguntar onde salvar” ligado **e** desligado:

- ISO do Windows ou outro link temporário grande;
- dois downloads iniciados quase simultaneamente com o FluxoDM fechado;
- app na bandeja;
- instância de versão antiga aberta;
- app ocupado/processando outro download;
- integração desativada;
- host ausente, falha de conexão, timeout ou resposta inválida;
- usuário cancela a confirmação;
- confirmar que nenhum download fica duplicado, perdido ou preso em pausa e que, em falha de captura, o navegador continua o download.

Registrar para cada cenário: ambiente, passos, resultado esperado, resultado observado, log/evidência e PASS/FAIL/BLOQUEADO. Não declarar testes de Chrome/Edge aprovados se não forem realmente executados ponta a ponta.

## Encerramento solicitado

- Regenerar o executável instalável e o ZIP portátil da 0.1.2 após as correções confirmadas.
- Atualizar `HANDOFF.md`, `CHANGELOG.md` e relatórios de testes com resultados reais.
- Informar claramente o que foi testado de fato, o que não foi testado e limitações conhecidas.
- **Não publicar no GitHub, não fazer push e não iniciar a 0.1.3.**
- Aguardar o usuário conferir a 0.1.2 e orientar a próxima etapa.

## Estado no momento desta incorporação

Esta documentação apenas registra o checklist da revisão Cloud. Nenhum código-fonte, executável ou configuração foi alterado por esta incorporação; nenhum teste foi executado; nenhum commit foi criado. O estado local já tinha numerosas modificações e arquivos não rastreados, por isso o commit permanece pendente da revisão e da decisão do usuário sobre as quatro imagens da raiz.

## Resultado da execução — 16/12/2026

- Os cinco itens foram confirmados no código e corrigidos quando aplicável: entrega confirmada/timeout/versão antiga no host, captura em `downloads.onDeterminingFilename`, foco/restauração da confirmação, classificação por `item.filename` e reorganização do `HANDOFF.md` (histórico em `docs/HANDOFF-historico.md`). Em dois downloads simultâneos com o app fechado, `--host-spawn` evita que a cópia extra do app roube o foco da confirmação.
- Matriz Brave real: **24/24 PASS** (12 cenários × “Perguntar onde salvar” ligado/desligado), com perfis isolados e override temporário das duas chaves HKCU restaurado e conferido por hash.
- Testes Rust/Node, captura/mídia em Brave/Chrome/Edge, setup do assistente, host/IPC, instalador e portátil: PASS. Detalhes e limitações em `docs/testes/cloud-v012.md`.
- Pacotes 0.1.2 regenerados em `dist/v012` com `SHA256SUMS.txt` conferido (Setup SHA-256 `9d6f1c5d639b1ade8cc9c41c1112e7c9872c276c443b0430f11d9ecbce321b58`; Portátil `9109ec4c6e4fe2e7c16844b3d7818b6d7fd33036772eee5528955929e6ef81b4`). Commit local sem push; quatro imagens da raiz permanecem fora do commit; 0.1.3 não iniciada.
- Estado atual resumido em `HANDOFF.md`.

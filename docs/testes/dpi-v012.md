# Etapa 05 — DPI e resoluções (validada com limitações documentadas)

> **Status final em 17/12/2026:** a revalidação pós-correções descrita na última seção é a referência vigente e substitui os resultados negativos anteriores nesta página. Os registros abaixo permanecem como histórico da descoberta dos problemas.

## Intervenção de 16/12/2026 — instrumentação e linha de base a 225%

Escopo executado: criação da instrumentação e linha de base inicial na configuração atual. Nenhum arquivo de código-fonte do aplicativo foi alterado. A resolução e a escala do Windows não foram alteradas. O executável anterior, a instalação habitual, os catálogos, o stash e as demais alterações locais foram preservados.

### Ambiente e executável

- Windows 11 build 10.0.26300.0; um monitor em 3840x2160, 216 DPI (225%), área útil 3840x2052.
- Conferência somente leitura antes e depois: resolução 3840x2160 e `AppliedDPI` 216 inalterados.
- Compilação isolada: `cargo build --release --target-dir target\dpi-v012` — PASS, apenas avisos de código não utilizado já existentes.
- Executável de diagnóstico: `target\dpi-v012\release\fluxodm.exe`, 14.433.792 bytes.
  - SHA-256: `7A2961945CD9BAE6AD9BCAC8CCA80A335A5A7195C121BDFB92B730A4055ED644`.
- O executável anterior `target\release-v012\release\fluxodm.exe` não foi sobrescrito; continua com SHA-256 `5A67CA4B4E3C4910FA23A7BDAC275B8B014031B3A21F7CEBA40B524DEA75C72D`.

### Instrumentação

- Script: `docs/testes/check-dpi-v012.ps1`.
- Execução: `powershell -NoProfile -ExecutionPolicy Bypass -File docs\testes\check-dpi-v012.ps1`.
- O script roda com reconhecimento PerMonitorV2, usa perfil isolado sob `target\dpi-v012\sandbox-dpi-<guid>` (`USERPROFILE` e `LOCALAPPDATA` próprios, sem tocar no perfil real), servidor HTTP local descartável e comandos Win32. Não abre menu nem altera preferências: as janelas são abertas por comandos internos e fechadas sem salvar.
- Janelas abertas e medidas: principal, confirmação de download, Opções, Agendador, Colunas, Localizar, Limitador, Sobre, Apoio, Ajuda, Progresso com detalhes, Progresso resumido, confirmação de exclusão e conclusão de download.
- Para cada janela foram registrados: DPI, retângulo bruto, moldura visível do DWM, área cliente, área útil do monitor, posição de todos os controles filhos visíveis, controles fora da área cliente, controles de tamanho zero, possível truncamento de texto em `Static`/`Button` por medição GDI e pares de retângulos de controles que se cruzam. Também foram geradas capturas via `PrintWindow(PW_RENDERFULLCONTENT)`.
- Resultado bruto completo: `target\dpi-v012\baseline\inspect.txt` (gerado, ignorado pelo Git).

### Resultados medidos (todos com DPI 216 e área útil 0,0–3840,2052)

| Janela | Moldura visível (px) | Cliente (px) | Controles visíveis | Fora da área útil / fora da cliente / zero / texto truncado |
|---|---|---|---|---|
| Principal | 162,100–2776,1831 | 2610x1620 | 17 | 0 / 0 / 0 / 0 |
| Confirmação de download | 162,100–1504,911 | 1338x744 | 18 | 0 / 0 / 0 / 0 |
| Opções | 162,100–1351,970 | 1185x803 | 11 | 0 / 0 / 0 / 0 |
| Agendador | 162,100–2096,1485 | 1930x1318 | 40 | 0 / 0 / 0 / 0 |
| Colunas | 162,100–1581,1294 | 1415x1127 | 24 | 0 / 0 / 0 / 0 |
| Localizar | 162,100–987,473 | 821x306 | 4 | 0 / 0 / 0 / 0 |
| Limitador | 162,100–987,558 | 821x391 | 5 | 0 / 0 / 0 / 0 |
| Sobre | 162,100–1198,844 | 1032x677 | 7 | 0 / 0 / 0 / 0 |
| Apoio | 162,100–1351,1370 | 1185x1203 | 13 | 0 / 0 / 0 / 0 |
| Ajuda | 162,100–2134,1505 | 1968x1338 | 6 | 0 / 0 / 0 / 0 |
| Progresso com detalhes | 162,100–1734,1485 | 1568x1318 | 22 | 0 / 0 / 0 / 0 |
| Progresso resumido | 162,100–1734,882 | 1568x715 | 19 | 0 / 0 / 0 / 0 |
| Confirmação de exclusão | 162,100–1581,644 | 1415x477 | 5 | 0 / 0 / 0 / 0 |
| Conclusão | 162,100–1390,779 | 1224x612 | 10 | 0 / 0 / 0 / 0 |

- Todas as janelas abriram integralmente dentro da área útil. A maior borda direita foi 2134 px e a maior borda inferior 1505 px, contra 3840x2052 disponíveis.
- Todas nasceram na posição bruta 150,100; nesse monitor não houve corte.
- A redução de 85% das janelas secundárias foi preservada sem alteração. Exemplos: Confirmação com cliente 1338x744 e Agendador com 1930x1318, coerentes com as capturas e medições anteriores do Codex a 225%.
- O detector apontou pares de retângulos de controles que se cruzam, mas a conferência das capturas mostrou que são vizinhos com área de texto desenhada sem colisão:
  - Agendador: rótulos `634`, `637` e `638` cruzam a caixa de seus respectivos campos (`602`, `622`, `632`); os textos ficam à esquerda dos campos.
  - Colunas: o rótulo `920` cruza 3 px a borda superior do campo `917`.
  - Apoio: o texto `1413` cruza a caixa reservada dos logotipos PIX/PayPal (`1415`, `1421`), que são imagens com área transparente.
  - Progresso (resumo e detalhes): os rótulos `211`–`215` cruzam as caixas dos valores `221`–`225`, posicionados em colunas distintas.
- Caminhos longos em campos `Edit` (Confirmação, Agendador, Conclusão) e o cabeçalho largo da lista principal aparecem com rolagem horizontal normal, não por corte de layout.
- Capturas conferidas visualmente: principal, confirmação de download, Opções, Agendador, Colunas, Apoio, Ajuda, Progresso (resumo e detalhes), confirmação de exclusão e conclusão.

### Problemas efetivamente comprovados

Nenhum problema de DPI ou corte de layout foi comprovado neste cenário (3840x2160 a 225%, tema escuro). Isso não valida outras escalas, resoluções menores, tema claro nem mudança dinâmica entre monitores.

### Capturas

`docs/testes/capturas-dpi-v012/` — 14 PNGs:

`principal.png`, `confirmacao.png`, `opcoes.png`, `agendador.png`, `colunas.png`, `localizar.png`, `limitador.png`, `sobre.png`, `apoio.png`, `ajuda.png`, `progresso-detalhes.png`, `progresso-resumo.png`, `confirmar-exclusao.png`, `conclusao.png`.

### Pendências da etapa 05

- 100%, 125% e 150% reais: aguardando autorização para troca supervisionada das escalas do Windows.
- Resoluções menores: 2560x1440 testada a 225%; 1920x1080 não suporta 225% nesta máquina (ver segunda intervenção abaixo).
- Mudança dinâmica de DPI entre monitores: não testável com o monitor único atual.
- Nenhuma correção de código deve ser iniciada apenas com esta linha de base; os ajustes dependerão de falhas reproduzidas nos próximos cenários.

## Intervenção de 16/12/2026 — testes de resolução a 225%

Escopo executado conforme autorização: alteração temporária de resolução para 2560x1440 e 1920x1080 usando o mesmo executável isolado e a mesma instrumentação, sem alterar código-fonte do aplicativo. As configurações originais foram registradas antes do primeiro teste e restauradas ao final.

### Configuração original registrada e restauração

- Original: **3840x2160 a 60 Hz, 32 bpp, posição 0,0, orientação 0, 216 DPI (225%)**, área útil 0,0–3840x2052. Fonte de exibição recomendada 300%, faixa de escala oferecida pelo Windows 100–350%.
- Backup em `target\dpi-v012\display-original.json` (campos Width, Height, RefreshRate, BitsPerPixel, PositionX, PositionY, Orientation, Dpi=216, ScalePercent=225).
- Mecanismo de restauração independente:
  - `docs/testes/display-mode-v012.ps1` — leitura/aplicação verificada do modo via `EnumDisplaySettingsW`/`ChangeDisplaySettingsExW` e leitura/ajuste da escala via `DisplayConfigGetDeviceInfo/DisplayConfigSetDeviceInfo` (tipos -3/-4).
  - `docs/testes/guard-display-v012.ps1` — processo PowerShell separado, com PID registrado, que verifica arquivo de batimento (limite 20 s), arquivo de parada e prazo máximo de 8 min; em parada, batimento ausente/atrasado ou prazo vencido restaura resolução original e confere/restaura 225% (216 DPI), registrando em `target\dpi-v012\resolution-tests\guard.log`.
  - `docs/testes/restore-display-v012.ps1` — restauração manual independente a partir do backup.
  - `docs/testes/check-dpi-resolutions-v012.ps1` — orquestrador; atualiza o batimento a cada 1 s durante o teste, restaura o modo em `finally` a cada cenário e ao final, e só sai com sucesso após conferir modo, DPI e escala finais.
- Logs: `target\dpi-v012\resolution-tests\display-resolutions.log` e `guard.log`. Em todas as execuções o guard iniciou e encerrou com `GUARD_STOP`; o fechamento registrou `FINAL current=3840x2160@60Hz dpi=216 scale=225% ... match=True`.
- Conferência final somente leitura: `Win32_VideoController` em 3840x2160 a 60 Hz, `AppliedDPI` 216, `DpiValue=5` (225%) preservado em `HKCU\Control Panel\Desktop\PerMonitorSettings`, sem processo `fluxodm` de teste remanescente.

### Comportamento do Windows ao trocar de resolução

Ao aplicar outro modo, o Windows alterou automaticamente a escala antes de qualquer ajuste:

- 2560x1440: escala automática 150% (144 DPI), recomendada 200%, faixa disponível 100–225%.
- 1920x1080: escala automática 100% (96 DPI), recomendada 150%, faixa disponível **100–175%**.

Em 2560x1440 a escala foi reaplicada para 225% via API de configuração de exibição e conferida em 216 DPI em todas as 14 janelas. Em 1920x1080 **225% não é uma escala suportada pelo Windows nesta configuração** (máximo 175%); por isso foi executado apenas um cenário suplementar na escala automática de 100%, identificado como `1920x1080-dpi100`, sem apresentá-lo como teste a 225%. A restauração final para 3840x2160/60 Hz/225% foi verificada.

### 2560x1440 a 100 Hz (menor frequência suportada para esse modo), 225% / 216 DPI, área útil 0,0–2560x1332

Todas as 14 janelas foram abertas, medidas e capturadas (14 PNGs em `docs/testes/capturas-dpi-v012/2560x1440/`; brutos em `target\dpi-v012\2560x1440\inspect.txt`).

| Janela | Moldura visível (px) | Cliente (px) | Controles | Fora da área útil (px) | Fora da cliente / zero / texto truncado |
|---|---|---|---|---|---|
| Principal | 162,100–2730,1560 | 2564x1349 | 17 | direita 170, baixo 228 | 1 / 0 / 0 |
| Confirmação de download | 162,100–1504,911 | 1338x744 | 18 | 0 | 0 / 0 / 0 |
| Opções | 162,100–1351,970 | 1185x803 | 11 | 0 | 0 / 0 / 0 |
| Agendador | 162,100–2096,1485 | 1930x1318 | 40 | baixo 153 | 0 / 0 / 0 |
| Colunas | 162,100–1581,1294 | 1415x1127 | 24 | 0 | 0 / 0 / 0 |
| Localizar | 162,100–987,473 | 821x306 | 4 | 0 | 0 / 0 / 0 |
| Limitador | 162,100–987,558 | 821x391 | 5 | 0 | 0 / 0 / 0 |
| Sobre | 162,100–1198,844 | 1032x677 | 7 | 0 | 0 / 0 / 0 |
| Apoio | 162,100–1351,1370 | 1185x1203 | 13 | baixo 38 | 0 / 0 / 0 |
| Ajuda | 162,100–2134,1505 | 1968x1338 | 6 | baixo 173 | 0 / 0 / 0 |
| Progresso com detalhes | 162,100–1734,1485 | 1568x1318 | 22 | baixo 153 | 0 / 0 / 0 |
| Progresso resumido | 162,100–1734,882 | 1568x715 | 19 | 0 | 0 / 0 / 0 |
| Confirmação de exclusão | 162,100–1581,644 | 1415x477 | 5 | 0 | 0 / 0 / 0 |
| Conclusão | 162,100–1390,779 | 1224x612 | 10 | 0 | 0 / 0 / 0 |

Observações: a tela física termina em 1440 px de altura; a área útil termina em 1332 px (barra de tarefas de 108 px). Os pares de retângulos sobrepostos continuam sendo os mesmos contatos benignos entre rótulos e campos/imagens observados na linha de base (Agendador 3, Colunas 1, Apoio 2, Progresso 5); não houve truncamento de texto detectado em `Static`/`Button`.

**Problemas comprovados em 2560x1440 a 225% (5 janelas):**

1. **Janela principal** — deveria abrir com cliente 2610x1620 (moldura bruta 2638x1743 a 225%); o Windows limita a janela ao tamanho máximo de rastreamento da tela (bruto 2592x1472), resultando em cliente 2564x1349 (46 px mais estreita e 271 px mais baixa). A moldura visível ultrapassa a tela em 170 px à direita e 120 px abaixo (228 px abaixo da área útil). O botão direito da barra de ferramentas, `Apoie` (id 112, retângulo cliente 2416,9–2596,157), fica 32 px fora da área cliente (largura 2564) e é cortado na borda direita; a captura confirma o corte.
2. **Agendador** — moldura inferior em 1485 px: 153 px abaixo da área útil e 45 px abaixo da borda física da tela; a região inferior (incluindo a faixa de botões) fica sob a barra de tarefas/fora da tela. Não há controles fora da área cliente.
3. **Ajuda** — moldura inferior em 1505 px: 173 px abaixo da área útil e 65 px abaixo da tela; parte inferior dos painéis de navegação/conteúdo fica cortada pela borda da tela/barra de tarefas.
4. **Progresso com detalhes** — moldura inferior em 1485 px: 153 px abaixo da área útil e 45 px abaixo da tela; parte inferior da lista/rodapé fica sob a barra de tarefas/fora da tela.
5. **Apoio** — moldura inferior em 1370 px: 38 px abaixo da área útil; a parte inferior fica na região da barra de tarefas (dentro da borda física de 1440 px).

As janelas Confirmação de download, Opções, Colunas, Localizar, Limitador, Sobre, Progresso resumido, Confirmação de exclusão e Conclusão couberam integralmente na área útil nesse cenário.

### 1920x1080 a 60 Hz — cenário suplementar a 100% (96 DPI), área útil 0,0–1920x1032

**Limitação:** não foi possível testar 1920x1080 a 225% porque o Windows oferece somente 100–175% nesse modo (máximo 175%). O cenário abaixo foi capturado na escala automática de 100% aplicada pelo Windows ao trocar a resolução; não substitui o teste a 225% e deve ser tratado separadamente.

Todas as 14 janelas foram abertas, medidas e capturadas (14 PNGs em `docs/testes/capturas-dpi-v012/1920x1080-dpi100/`; brutos em `target\dpi-v012\1920x1080-dpi100\inspect.txt`). Todas couberam na área útil, com 0 controles fora da cliente e 0 controles de tamanho zero. O medidor apontou texto possivelmente truncado em 18 controles de 11 janelas (`Static`/`Button`), sem contar Apoio, Confirmação de exclusão e Conclusão:

- **Principal** (1): botão `Parar tudo`.
- **Confirmação de download** (2): rótulos `Salvar como...` e `Conexões HTTP:`.
- **Opções** (2): rótulo `Conexões por arquivo (novos downloads):` e botão `Brave / Chrome / Edge`.
- **Agendador** (2): botão `Excluir fila` e rótulo `Arquivos / ordem de prioridade`.
- **Colunas** (2): rótulos `A coluna selecionada deve ter` e `pixels de largura`.
- **Localizar** (1): botão `Localizar próxima`.
- **Limitador** (1): botão `Cancelar`.
- **Sobre** (1): bloco de créditos/licença.
- **Ajuda** (4): botões `Ocultar`, `Voltar`, `Imprimir` e `Opções`; a captura confirma corte visual do texto dos botões e dos nomes na árvore lateral.
- **Progresso com detalhes** (1) e **Progresso resumido** (1): aba/botão `Progresso do download`.

Em Ajuda o corte é visivelmente confirmado na captura; nos demais itens os retângulos ficaram no limite (alguns por poucos pixels) e precisam ser confirmados no teste dedicado de escala 100%. A causa provável é a combinação de compactação de 85% das janelas secundárias com fonte não reduzida na mesma proporção em 96 DPI, mas nenhuma correção será proposta sem o teste de escala correspondente.

### Conclusão desta intervenção

- **2560x1440 a 225%:** 5 janelas com problema comprovado de dimensionamento (Principal, Agendador, Ajuda, Progresso com detalhes, Apoio); Principal também teve controle cortado (botão Apoie).
- **1920x1080 a 225%:** não suportado pelo Windows nesta máquina (faixa 100–175%); cenário suplementar a 100% registrado e revelou indicadores de texto truncado em 11 janelas, com corte visual confirmado em Ajuda.
- Restauração final confirmada: **3840x2160, 60 Hz, 225% (216 DPI)**.
- Nenhum código-fonte do aplicativo foi alterado; nenhum commit, push, tag ou release foi feito. Naquele momento, as demais escalas (100%, 125%, 150%) permaneciam aguardando autorização; a matriz ampliada seguinte cobre esses cenários.

## Intervenção de 16/12/2026 — matriz ampliada (1280x720–3840x2160 × escalas 100–225% × frequências)

Critério atualizado pelo usuário: a prioridade é compatibilidade ampla com computadores Windows 10 e 11 em monitores Full HD, 2K e 4K, de qualquer marca, tamanho ou frequência; a TV 4K a 225% é apenas o ambiente habitual de desenvolvimento. A matriz autorizada foi executada sem alterar código-fonte, preservando o executável anterior, a instalação habitual, o stash e as alterações locais.

### Escopo, execução e segurança

- Orquestrador: `docs/testes/check-dpi-matrix-v012.ps1` (`-Stage ranges|matrix|refresh`, `-Resume`, `-OnlyRes`). Usa o mesmo executável isolado `target\dpi-v012\release\fluxodm.exe` (SHA-256 `7A2961945CD9BAE6AD9BCAC8CCA80A335A5A7195C121BDFB92B730A4055ED644`), a mesma sonda de 14 janelas e o mesmo backup/guard independente por batimento e prazo.
- Evidências brutas: `target\dpi-v012/matrix/cases.tsv`, `matrix.log` e `guard.log`; cada execução tem `target\dpi-v012/matrix/<run>/inspect.txt` e 14 PNGs em `docs/testes/capturas-dpi-v012/matrix/<run>/`. Resumo auxiliar em `target\dpi-v012/matrix-analysis.txt`.
- Resoluções: 1280x720, 1366x768, 1600x900, 1920x1080, 2560x1440 e 3840x2160. Escalas avaliadas: 100%, 125%, 150%, 175%, 200% e 225%.
- **33 execuções PASS** (código de saída 0 e `DPI_BASELINE=OK`): 22 combinações resolução×escala suportadas pelo Windows na frequência base + 11 combinações adicionais de frequência. Total de 462 capturas (14 por execução). Todas as 14 janelas tiveram DPI esperado confirmado em cada execução.
- **14 combinações resolução×escala registradas como `WINDOWS_UNSUPPORTED`** por não serem oferecidas pelo Windows nesta configuração; nenhuma escala fora da faixa oferecida foi forçada. As limitações estão na tabela de disponibilidade abaixo e em `cases.tsv`.
- Restauração final conferida após a última execução: **3840x2160@60Hz, 225%/216 DPI**, `AppliedDPI` 216, sem processo `fluxodm` de teste. Nenhum arquivo de código-fonte foi alterado; nenhum commit, push, tag ou release foi feito.

### Disponibilidade de escala oferecida pelo Windows

| Resolução | Faixa oferecida pelo Windows | Escalas testadas | Limitações registradas |
|---|---|---|---|
| 1280x720 | 100–100% | 100% | 125, 150, 175, 200, 225% indisponíveis |
| 1366x768 | 100–125% | 100, 125% | 150, 175, 200, 225% indisponíveis |
| 1600x900 | 100–150% | 100, 125, 150% | 175, 200, 225% indisponíveis |
| 1920x1080 | 100–175% | 100, 125, 150, 175% | 200, 225% indisponíveis |
| 2560x1440 | 100–225% | 100, 125, 150, 175, 200, 225% | nenhuma na faixa 100–225% |
| 3840x2160 | 100–350% | 100, 125, 150, 175, 200, 225% | nenhuma na faixa 100–225%; acima de 225% está fora do critério desta etapa |

### Resultados consolidados por resolução e escala

Valores de excesso são pixels além da área útil do monitor (direita/baixo), medidos em `inspect.txt`; a área útil já desconta a barra de tarefas. "Fora da cliente" refere-se a controles cujo retângulo ultrapassa a área cliente da janela. O indicador automático de texto (`clippedText`) foi analisado separadamente abaixo, pois é conservador.

| Resolução | Escala | DPI | Janelas fora da área útil (excesso em px) | Controles fora da cliente | Indicador de texto |
|---|---|---|---|---|---|
| 1280x720 | 100% | 96 | Principal (R39/B161), Agendador (B46), Ajuda (B55), Progresso detalhes (B46) | 0 | 18 controles em 11 janelas |
| 1366x768 | 100% | 96 | Principal (B152), Ajuda (B7) | 0 | 18 em 11 janelas |
| 1366x768 | 125% | 120 | Principal (R164/B174; cliente 1370x718), Agendador (B163), Colunas (B57), Apoio (B99), Ajuda (B174), Progresso detalhes (B163) | Principal: `Apoie` (id 112; rect até x=1442, cliente 1370) | 3 em 3 janelas |
| 1600x900 | 100% | 96 | Principal (B20) | 0 | 18 em 11 janelas |
| 1600x900 | 125% | 120 | Principal (R10/B174), Agendador (B31), Ajuda (B42), Progresso detalhes (B31) | 0 | 3 em 3 janelas |
| 1600x900 | 150% | 144 | Principal (R167/B189; cliente 1604x840), Agendador (B189), Colunas (B70), Apoio (B121), Ajuda (B189), Progresso detalhes (B189) | Principal: `GitHub` (id 111; 4 px além de 1604) e `Apoie` (id 112; rect até x=1731); Progresso detalhes: `Static` rodapé (id 235; y=845–873, cliente altura 840) | 0 |
| 1920x1080 | 100% | 96 | nenhuma | 0 | 18 em 11 janelas |
| 1920x1080 | 125% | 120 | Principal (B44) | 0 | 3 em 3 janelas |
| 1920x1080 | 150% | 144 | Principal (B189), Agendador (B18), Ajuda (B31), Progresso detalhes (B18) | 0 | 0 |
| 1920x1080 | 175% | 168 | Principal (R168/B202; cliente 1924x1010), Agendador (B183), Colunas (B34), Apoio (B94), Ajuda (B199), Progresso detalhes (B183) | Principal: `Apoie` (id 112; rect 1879–2019, cliente 1924) | 0 |
| 2560x1440 | 100% | 96 | nenhuma | 0 | 18 em 11 janelas |
| 2560x1440 | 125% | 120 | nenhuma | 0 | 3 em 3 janelas |
| 2560x1440 | 150% | 144 | nenhuma | 0 | 0 |
| 2560x1440 | 175% | 168 | Principal (B92) | 0 | 0 |
| 2560x1440 | 200% | 192 | Principal (B215), Ajuda (B6) | 0 | 0 |
| 2560x1440 | 225% | 216 | Principal (R170/B228; cliente 2564x1349), Agendador (B153), Apoio (B38), Ajuda (B173), Progresso detalhes (B153) | Principal: `Apoie` (id 112; rect 2416–2596, cliente 2564; 32 px fora) | 0 |
| 3840x2160 | 100% | 96 | nenhuma | 0 | 18 em 11 janelas |
| 3840x2160 | 125% | 120 | nenhuma | 0 | 3 em 3 janelas |
| 3840x2160 | 150% | 144 | nenhuma | 0 | 0 |
| 3840x2160 | 175% | 168 | nenhuma | 0 | 0 |
| 3840x2160 | 200% | 192 | nenhuma | 0 | 0 |
| 3840x2160 | 225% | 216 | nenhuma | 0 | 0 |

Observações gerais:

- As 8 demais janelas (Confirmação de download, Opções, Localizar, Limitador, Sobre, Progresso resumido, Confirmação de exclusão e Conclusão) couberam na área útil em todos os casos testados; os problemas de área útil se concentram em **Principal, Agendador, Ajuda, Progresso com detalhes, Apoio e Colunas**, variando conforme resolução×escala.
- A **Principal** teve controles fora da cliente em 1366x768@125%, 1600x900@150%, 1920x1080@175% e 2560x1440@225%; em 1600x900@150% o Progresso com detalhes também teve um `Static` de rodapé fora da cliente.
- Em 1600x900@150%, 1920x1080@175%, 2560x1440@225% e 1366x768@125%, a janela Principal fica mais larga que a área cliente disponível e os itens do extremo direito da barra de ferramentas (`GitHub`/`Apoie`) são cortados ou ficam inacessíveis.
- Em resoluções onde a janela cabe na largura mas não na altura, o corte é inferior: os botões/rodapés inferiores ficam sob a barra de tarefas ou fora da tela física (ex.: Agendador, Ajuda, Progresso detalhes, Apoio).

### Texto sinalizado e revisão visual das capturas

- **100%:** o detector sinalizou os mesmos 18 controles em 11 janelas em todas as resoluções (Principal, Confirmação, Opções, Agendador, Colunas, Localizar, Limitador, Sobre, Ajuda, Progresso detalhes e Progresso resumido). A revisão visual confirmou **corte real em Ajuda**: os botões superiores (`Ocultar`, `Voltar`, `Imprimir`, `Opções`) ficam truncados/sobrepostos e os rótulos da árvore lateral aparecem cortados na largura visível (há barra horizontal na base). Nas demais janelas verificadas nas capturas (Principal, Confirmação, Opções, Agendador, Colunas, Localizar, Limitador, Sobre, Progresso detalhes/resumido), os textos estavam legíveis, alguns com margem muito apertada; o indicador é conservador e não deve ser tratado como corte confirmado sem revisão visual.
- **125%:** o detector sinalizou 3 controles em 3 janelas (Confirmação `Salvar como...`, Agendador `Arquivos / ordem de prioridade`, Localizar `Localizar próxima`). A revisão visual dessas capturas não confirmou corte; os textos estão legíveis.
- **150%, 175%, 200% e 225%:** nenhum texto foi sinalizado pelo detector; a aparência escura, ícones, fontes e o dimensionamento de 85% das janelas secundárias foram preservados nas capturas revisadas. Em 3840x2160 a 225% a linha de base anterior permanece íntegra.
- O corte de texto em Ajuda a 100% ocorre independentemente da resolução (inclusive em 3840x2160@100%, onde há espaço sobrando), indicando que está ligado à escala DPI e não ao tamanho da tela.

### Frequências de atualização

- Frequências suportadas consultadas via `EnumDisplaySettingsW`: por exemplo, 1280x720/1366x768/1600x900/1920x1080: 50/59/60/100/119/120/144 Hz; 2560x1440: 100/119/120/144 Hz (60 Hz não oferecido); 3840x2160: 23–144 Hz.
- Foram executadas 11 combinações adicionais, todas PASS: 1280x720 a 120 e 144 Hz (100%); 1366x768 a 120 Hz (100%); 1600x900 a 120 Hz (125%); 1920x1080 a 100, 120 e 144 Hz (100%); 2560x1440 a 119 e 144 Hz (125%); 3840x2160 a 120 e 144 Hz (225%).
- Em todas elas as medições de área útil, controles e texto foram **idênticas** às da mesma resolução×escala na frequência base. A frequência de atualização não alterou layout, DPI ou renderização observados.
- **Limitação registrada:** em 2560x1440, solicitar 120 Hz resultou em modo efetivo de 119 Hz (código 0, mas verificação do modo falhou: `REFRESH_MODE_FAIL`); o caso real de 119 Hz foi testado e aprovado, e 144 Hz também foi testado. Não é falha do aplicativo; é comportamento do modo oferecido pelo Windows/driver.

### Limitações de ambiente não testáveis aqui

- **Múltiplos monitores e escalas DPI diferentes:** esta máquina tem apenas um monitor ativo; não foi possível validar transição dinâmica entre monitores, posicionamento em monitor secundário ou combinações de DPI distintas. Registrado como limitação de ambiente, sem presumir aprovação.
- **Windows 10:** os testes foram feitos em Windows 11 build 10.0.26300.0; a compatibilidade com Windows 10 permanece pendente de execução em máquina/VM adequada.
- **Monitores físicos de outras marcas/tamanhos:** as resoluções e escalas foram simuladas no mesmo monitor; diferenças de área útil, barra de tarefas e escalas oferecidas por outros drivers/monitores precisam ser cobertas quando houver ambiente disponível.

### Conclusão da matriz ampliada

- A compatibilidade não se restringe à TV 4K a 225%: **3840x2160** passou em todas as escalas testadas (100–225%) e frequências extras; **2560x1440** teve problemas de área útil a partir de 175% e corte de controle em 225%; **1920x1080** teve problemas a partir de 125% (área útil) e corte de controle em 175%; **1600x900**, **1366x768** e **1280x720** tiveram problemas de área útil e/ou controles cortados nas escalas disponíveis.
- O defeito de texto em **Ajuda a 100%** se repete em todas as resoluções.
- Nenhuma correção de código foi proposta ou iniciada nesta etapa. O relatório consolidado deve ser apresentado ao usuário para decisão sobre prioridades e correções.


## Revalidação pós-correções — 17/12/2026 (resultado vigente)

Foram corrigidos os problemas que a matriz de 16/12 havia reproduzido: janela principal grande demais, posicionamento de janelas secundárias fora da área útil e Ajuda truncada a 100% DPI. A principal teve a largura da lista ajustada; o cálculo de escala/encaixe limita janelas à área útil sem perder a proporção dos controles; as janelas secundárias mantêm o fator de 85%; a Ajuda foi ampliada com controles e árvore lateral reposicionados.

- Build isolado atual: `target\dpi-fix-v012\release\fluxodm.exe`; SHA-256 `52310A34014429B99073E98ADA5F613733530820F379D08A3CD761C237CEBDE9`.
- Script da última matriz: `docs/testes/check-dpi-matrix-dpifix-v012.ps1`; dados brutos e capturas em `target\dpi-fix-v012\matrix` (local, ignorado pelo Git).
- 22 combinações resolução × escala suportadas: **22 passaram, 0 falhas**. Outras 14 combinações foram reportadas como não oferecidas pelo Windows e não foram forçadas. Todas as janelas ficaram dentro da área útil e todos os controles dentro da área cliente.
- Cobertura por resolução: 1280×720, 1366×768, 1600×900, 1920×1080, 2560×1440 e 3840×2160, nas escalas efetivamente oferecidas pelo Windows até 225%. O cenário 1920×1080 não oferece 225% nesta máquina. Capturas da Ajuda e de diálogos em 1280×720 e 1366×768 foram conferidas; não há mais corte horizontal nos botões/árvore da Ajuda. O último item da árvore pode ficar parcialmente visível por rolagem normal.
- Resultado anterior da matriz de 33 execuções em 16/12 descreve a descoberta dos defeitos e foi superado por esta execução pós-correção. Os 11 testes de frequência da matriz original não foram repetidos após os ajustes geométricos; a frequência não altera o cálculo de layout.
- Limitações mantidas: só um monitor físico e Windows 11 build 10.0.26300.0; não foi possível validar movimento entre monitores com DPIs diferentes nem Windows 10. Nenhuma configuração de vídeo ficou alterada ao final; a tela voltou a 3840×2160, 60 Hz, 225% (216 DPI).

A etapa DPI fica **concluída para o escopo testável neste computador**, com as limitações acima. Isto não representa certificação de todos os monitores/versões do Windows.

# FluxoDM — roteiro atualizado (14/12/2026)

O `PROJETO.md` preserva os objetivos originais. Este roteiro registra a sequência efetiva da cópia independente `FluxoDM-Chat`. A numeração após 0.0.5 é um planejamento, não uma promessa de funcionalidades já entregues.

| Versão / etapa | Situação | Entrega |
| --- | --- | --- |
| 0.0.1 | Feita | Interface Win32 inicial, comparação e demonstração dos fluxos. |
| 0.0.2 | Feita | HTTP/HTTPS real com pausa, retomada segura e limite de velocidade. |
| 0.0.3 | Feita | Ícones aprovados, refinamento da interface, BitTorrent/Magnet experimental e auditoria preliminar. |
| **0.0.4** | **Código e testes concluídos para avaliação** | Até 8 conexões HTTP/HTTPS reais por arquivo elegível, Range validado, progresso por conexão e retomada dos segmentos em memória; fallback a uma conexão para servidores sem Range. |
| **0.0.5** | **Código, testes e build local concluídos para avaliação** | Histórico HTTP/HTTPS persistido; pausa e fechamento normal guardam metadados de segmentos; após reabrir, lista e estado recuperável são restaurados com integridade SHA-256 e sem reinício automático de rede. |
| **0.0.6** | **✅ Implementação, integração e testes concluídos (prévia experimental)** | Filas reais HTTP/HTTPS, prioridades com seleção do primeiro arquivo, agendamento semanal com início/parada em relógio real, limites por fila e global, reinício de fila, três downloads consecutivos com SHA-256 exato, histórico e configurações persistentes, subpastas por categoria, exclusão confirmada e ícone próprio incorporado e conferido pelo usuário. |
| **0.0.7** | **✅ Concluída para desenvolvimento: integração E2E real aprovada em Brave/Chrome/Edge (perfis isolados)** | Native Messaging Rust + extensão MV3, menu contextual, envio manual de links, opções e exceções, IPC/GUI com confirmação. Com autorização, host registrado em HKCU nos três navegadores; testes reais de handshake, bloqueios e arquivo HTTP conferido byte a byte nos três. Extensões ainda não instaladas permanentemente nos perfis de uso diário. |
| **0.0.8** | **✅ Implementação e testes concluídos (prévia experimental; observação opt-in, sem substituição automática de downloads)** | Extensão MV3 observando downloads por `chrome.downloads.onCreated` sem cancelá-los, busca sob clique de mídia HTML5 direta com `activeTab` e `scripting`, histórico local limitado e envio manual via Native Messaging. Testes reais de observação e mídia em Brave/Chrome/Edge, host/GUI 0.0.8 e regressões de HTTP/filas. HKCU segue apontando para 0.0.7 até nova autorização de migração. |
| **0.0.9** | **✅ Implementação, build e testes locais concluídos (prévia experimental)** | Várias sessões `.torrent`/Magnet independentes integradas à lista principal e à janela detalhada, seleção e limites por tarefa, histórico `torrents-v1.dat` com checksum, retomada manual validada por marcador, preservação do agendador HTTP. Testes reais Win32 de dois torrents simultâneos, pausa, fechamento e restauração, SHA-256 de 4 arquivos; fixture BitTorrent local e regressões HTTP/navegadores aprovadas. Registro HKCU dos navegadores mantido na versão 0.0.7. |
| **0.1.0** | **✅ Implementação, build e testes locais concluídos (prévia experimental)** | Configuração real de 1/2/4/8 conexões HTTP por novo arquivo, seleção individual no diálogo, salvamento atômico das opções (conexões, tema, aviso de conclusão, pasta por categoria) e migração do histórico HTTP v1 para v2. Na janela **Download completo**, os botões **Abrir**, **Abrir com...** e **Abrir pasta** são habilitados somente quando o arquivo final realmente existe; ações via ShellExecuteW/Explorer, sem linha de comando. Testados os quatro modos de transporte com bytes exatos, opções da GUI com Cancelar/Salvar/reabrir, 8 MiB HTTP reais com 4 conexões e SHA-256, janela de conclusão/restauração, Native Messaging, filas, agendamento e dois torrents com SHA-256. Extensão MV3 validada em Brave/Chrome/Edge isolados. |
| Pré-lançamento | Pendente | Testes manuais Windows 10/11, DPI, estresse, segurança e tratamento das dependências com avisos. |
| 1.0.0 | Pendente | Estabilidade, distribuição, instalador/versão portátil e documentação. |

## Regras de desenvolvimento

- Modificar apenas `C:\Users\AndreLL\Documents\FluxoDM-Chat`; não editar o trabalho original do Work.
- Preservar os ícones e a identidade visual já aprovados.
- Git local permitido; GitHub apenas para backup após aprovação explícita.
- Não alterar associações de arquivos, Defender, firewall, inicialização automática ou permissões do Windows sem solicitação.
- Problemas no BitTorrent não devem paralisar as funcionalidades HTTP/HTTPS.
- Cada entrega requer testes automatizados, validação do executável e relatório dos limites reais.

## Critério de conclusão da 0.0.5

O motor 0.0.4 baixa arquivos elegíveis com conexões paralelas; a 0.0.5 salva tarefas e offsets verificados de cada faixa ao pausar/fechar normalmente e restaura estado após reiniciar sem iniciar a rede automaticamente. Se o parcial não puder ser validado, não o sobrescreve nem tenta adivinhar os bytes.

A validação visual interativa do usuário no Windows continua necessária antes de classificar o programa como estável para uso diário.

## Etapa 0.1.1 — em avaliação

Primeiro refinamento do menu Tarefas concluído em branch local, aguardando validação visual. A hierarquia inclui Adicionar novo download, Adicionar torrent/Magnet, comandos ainda indisponíveis desabilitados, Exportar/Importar em submenus e Sair. Build local e 67 testes Rust aprovados. A aprovação visual precede o avanço para os demais menus.


## 0.1.1 — menu Visualizar (refinamento funcional)

- A aba **Visualizar** passou a oferecer **Ocultar categorias**, que recolhe/expande o painel lateral e redimensiona a lista principal.
- **Organizar arquivos por...** possui seleção por bolinha e ordena a lista ativa por data de início (ordem de criação/ID), nome, tamanho, progresso, tempo restante, taxa de transferência, descrição, caminho e URL (referência/página principal). A ordenação é apenas visual e não altera a prioridade das filas nem os dados persistidos.
- **Barra de ferramentas** permite alternar entre botões grandes e pequenos. O estado escolhido vale para a sessão atual.
- **Habilitar suporte para o Modo Escuro** agora aparece com tique quando ativo e alterna o tema já existente; não interfere nos motores, conexões ou segurança do Windows. A preferência do tema continua usando a persistência existente.
- Foram deliberadamente adiados: personalização individual/reordenação de botões, ícone de bandeja (o aplicativo ainda não tem integração de tray completa), lista personalizada de URLs (não há regras/coleção de URLs no modelo atual), seletor de fontes e troca de idioma (a interface ainda não tem catálogo de tradução). Não foram incluídos itens cenográficos sem função.
- Nenhum motor HTTP/HTTPS, Torrent/Magnet, fila, scheduler ou integração do navegador foi alterado.
- Build: cargo fmt, cargo check --offline, cargo test --offline e cargo build --release --offline --target-dir target\release-v011 concluídos. Testes: 65 app + 27 transporte + 4 host aprovados (96), 2 fixtures Torrent ignoradas no teste padrão, 0 falhas. cargo fmt --check e git diff --check passaram.
- Executável: target\release-v011\release\fluxodm.exe. Validação visual manual dos novos submenus e do comportamento de ordenar/ocultar/redimensionar ainda depende da conferência do usuário.
- Nenhum commit, push ou Release GitHub foi realizado.


## Refinamento de 14/12/2026 — bandeja do sistema e ícone Concluídos

- O botão **Concluídos** passou a usar a forma de lixeira com marca de confirmação fornecida pelo usuário; a cor continua sendo aplicada pela paleta original do botão (rosa/lilás), sem alteração da cor.
- Em **Visualizar**, foi adicionado o submenu **Ícone do FluxoDM na Área de Notificação**, com as opções **Estilo 3D**, **Estilo clássico** e **Não mostrar**. A preferência de estilo é persistida em `tray-style-v1.dat` dentro da pasta de dados do FluxoDM.
- Foi adicionado **Iniciar automaticamente com o Windows**. Quando habilitado, grava uma entrada `FluxoDM` em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, sem exigir privilégios de administrador; a inicialização usa `--tray`.
- Com um estilo de bandeja ativo, fechar/minimizar a janela principal a oculta em vez de encerrar o processo. Clique no ícone abre a janela; clique direito mostra **Abrir FluxoDM** e **Sair**. A opção **Não mostrar** remove o ícone e mantém o fechamento convencional.
- Limitação pendente: o mecanismo de bandeja está compilado, mas os dois arquivos ICO finais derivados dos logotipos enviados ainda precisam ser incorporados como recursos distintos. Nesta compilação, o estilo 3D usa o ícone de aplicativo já existente e o estilo clássico usa o ícone genérico do Windows. Portanto, a seleção e a mecânica da bandeja não devem ser consideradas visualmente aprovadas ainda.
- Build `target\release-v012\release\fluxodm.exe`: `cargo check --offline`, `cargo test --offline` (65 app + 27 transporte + 4 host aprovados; 2 testes Torrent ignorados), `cargo build --release --offline`, `cargo fmt --check` e `git diff --check` aprovados. Dois avisos de código não utilizado permanecem.
- Não houve commit, push ou publicação de Release. A versão continua 0.1.1 em desenvolvimento.


## Ajuste visual de 15/12/2026 — ação de excluir concluídos

- Substituído o ícone defeituoso do botão da barra de ferramentas pelo desenho do arquivo SVG reenviado pelo usuário (lixeira com marca de confirmação), vetorizado para o renderizador nativo da barra.
- Mantida a paleta original do botão: rosa/lilás.
- Texto do botão alterado de `Concluídos` para `Excluir...`, seguindo o padrão do IDM.
- O comando mantém a função de excluir todos os downloads concluídos; no menu Downloads, a ação aparece como `Excluir todos os concluídos`.
- Arquivo de origem atualizado: `assets/toolbar/07-concluidos.svg`.
- Verificação: `cargo check --offline`, `cargo test --offline` (65 + 27 + 4 testes aprovados; 2 testes Torrent ignorados), `cargo build --release --offline --target-dir target/release-v012`, `cargo fmt --check` e `git diff --check` aprovados.
- Executável atualizado: `target/release-v012/release/fluxodm.exe`. Versão continua 0.1.1; nenhuma publicação no GitHub foi feita.


## Ajuste da bandeja — ícone clássico em 15/12/2026

- Corrigida a opção `Visualizar > Ícone do FluxoDM na Área de Notificação > Estilo clássico` para usar o arquivo de imagem clássico enviado pelo usuário, em vez do ícone genérico do Windows.
- A imagem foi convertida para ICO com transparência e variantes 32×32 e 16×16, adequadas à bandeja do Windows: `assets/fluxodm-classic.ico`.
- O recurso Win32 `ICON` de ID 2 foi adicionado no `build.rs`; o estilo 3D permanece associado ao recurso de ID 1, sem alteração.
- O estilo `Não mostrar`, a persistência da preferência e a opção de inicialização com Windows não foram alterados.
- Verificação: `cargo check --offline`; `cargo test --offline` (65 + 27 + 4 testes aprovados; 2 testes Torrent ignorados); `cargo build --release --offline --target-dir target/tray-icon-fix`; `cargo fmt --check`; `git diff --check` — todos aprovados.
- Executável de teste: `target/tray-icon-fix/release/fluxodm.exe`. Versão permanece 0.1.1. Nenhum push ou release foi publicado.


## Personalizar lista de URLs / colunas — 15/12/2026

- Adicionado ao menu `Visualizar` o item `Personalizar lista de URLs...`, comando 669, que abre uma janela `Colunas` inspirada no diálogo de referência do IDM.
- A janela oferece 12 colunas: Nome de arquivo, Fila, Tamanho, Progresso, Tempo restante, Taxa de transferência, Data da última tentativa, Descrição, Data de início, Caminho, Referência e Página da web principal.
- Permite marcar/desmarcar colunas, selecionar uma coluna, mover para cima/baixo, Mostrar, Ocultar, Restaurar e ajustar a largura (24–1200 px). Mantém pelo menos uma coluna visível.
- A ordem, visibilidade e largura são aplicadas à lista principal e salvas localmente em `columns-v1.dat`, dentro da pasta de persistência do FluxoDM. Cancelar ou fechar a janela descarta alterações não confirmadas.
- Padrão inicial inspirado nos prints: as oito primeiras colunas visíveis; Data de início, Caminho, Referência e Página da web principal ocultas.
- Limitação de dados: Data de início, Referência e Página da web principal já estão disponíveis como colunas configuráveis, mas ficam vazias enquanto o modelo e a integração do navegador não coletarem esses metadados. Não preencher com dados inferidos ou incorretos.
- Verificação: `cargo check --offline`; `cargo test --offline` (65 + 27 + 4 aprovados; 2 testes Torrent ignorados); `cargo build --release --offline --target-dir target/columns-customization`; `cargo fmt --check`; `git diff --check` — aprovados.
- Executável compilado: `target/columns-customization/release/fluxodm.exe`. Versão continua 0.1.1; não houve commit, push ou release.


## Identidade da janela, remoção da barra inferior e acesso ao GitHub — 15/12/2026

- Título da janela principal atualizado para `Flux Download Manager v0.1.1`.
- Removido o rótulo/barra de status inferior que exibia texto técnico; a lista principal agora ocupa a área vertical liberada, sem a faixa inferior cinza.
- Adicionado botão `GitHub` ao final da barra de ferramentas, com ícone vetorial Octocat desenhado no mesmo sistema de ícones da interface. O botão abre o repositório configurado no Git: `https://github.com/AndreLLuz/FluxDM` (no momento privado; visitantes sem permissão podem não conseguir visualizar até a publicação).
- O novo botão acompanha a configuração de botões grandes/pequenos e usa a abertura padrão do navegador via ShellExecuteW. Se a abertura falhar, mostra aviso.
- Compilação e validação: `cargo check --offline`, `cargo test --offline` (65 + 27 + 4 aprovados; 2 testes Torrent ignorados), `cargo build --release --offline --target-dir target/branding-github`, `cargo fmt --check` e `git diff --check` — aprovados.
- Executável: `target/branding-github/release/fluxodm.exe`. Versão mantida em 0.1.1; sem commit, push ou publicação.


## Fonte personalizável, indicador do Modo Escuro e ícone GitHub — 15/12/2026

- O botão GitHub agora usa o desenho do SVG enviado pelo usuário (marca circular GitHub com o recorte interno do Octocat), convertido em contorno vetorial para a renderização nativa da barra de ferramentas. O SVG de referência foi incluído em `assets/toolbar/13-github.svg`.
- No menu Visualizar, o estado de `Habilitar suporte para o Modo Escuro` agora é marcado por ✓ somente quando o tema escuro está ativo; no tema claro, o indicador é removido. Corrigido o uso de `CheckMenuItem` para endereçar o comando pelo ID, em vez de posição.
- Adicionado submenu `Fonte` com `Escolher fonte...` e `Redefinir para fonte padrão`.
- `Escolher fonte...` abre o diálogo nativo de fontes do Windows (família, estilo, tamanho, efeitos e prévia), permitindo selecionar a tipografia. A escolha é aplicada às janelas e controles do FluxoDM.
- Preferências de fonte persistem separadamente em `font-v1.dat`, com validação e SHA-256; arquivo inválido é preservado e o aplicativo usa a fonte padrão.
- Fonte padrão: Segoe UI, 10 pt, regular. Faixa de seleção: 6 a 32 pt.
- Validação: `cargo check --offline`, `cargo test --offline` (67 testes da aplicação + 27 do fetch + 4 do host aprovados; 2 testes Torrent ignorados), `cargo build --release --offline --target-dir target/font-menu-github`, `cargo fmt --check` e `git diff --check` — aprovados.
- Executável: `target/font-menu-github/release/fluxodm.exe`. Versão mantida em 0.1.1; sem commit, push ou publicação.

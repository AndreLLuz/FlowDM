# FluxoDM 0.1.2 — revisão Git antes de publicação (18/12/2026)

## Escopo e limites
- Revisão **somente leitura** do estado Git e conteúdo local, exceto este relatório; nenhuma ação de `git add`, commit, push, merge, tag ou release.
- Branch `work/portable-browser-0.1.2`, HEAD `25fd441`. Há 68 arquivos rastreados modificados/removidos no diff e diversos não rastreados. `git diff --check` passou na última rodada.
- Builds ZIP/Setup candidatos já foram testados anteriormente em ambiente isolado; hashes atuais e resultados em `ajuste-empacotador-brave-2026-12-18.md`.

## Itens que DEVEM entrar no commit da 0.1.2, sujeitos à revisão final
- Arquivos de produção Rust modificados em `src/` e os **três arquivos Rust novos**: `src/browser_rules.rs`, `src/ui_browser_warning.rs`, `src/ui_duplicate.rs`. São referenciados pelo código e não podem ser esquecidos no staging.
- `Cargo.toml`, `Cargo.lock`, `browser-extension/background.js`, `packaging/BrowserSetup.cs`, `packaging/FluxoDM-v012.iss`, `scripts/package-v012.ps1`.
- `.github/workflows/release-windows.yml` (workflow manual adaptado para 0.1.2) e `docs/release-v0.1.2.md` (novo arquivo exigido para release).
- Catálogos de idiomas alterados e ajuda offline gerada (comparar consistência e decidir se HTML regenerado pertence ao commit).
- `README.md` precisa de revisão para o lançamento público: atualmente anuncia integração experimental Chrome/Edge, enquanto 0.1.2 só valida Brave. Não afirmar que Chrome/Edge foram certificados.

## Documentação e testes — selecionar, não adicionar tudo
- Priorizar `CHANGELOG.md`, `HANDOFF.md`, `PENDENCIAS-0.1.2.md` e relatórios textuais finais: `docs/testes/ajuste-empacotador-brave-2026-12-18.md`, `browser-captura-simultanea-2026-12-17.md`, `fechamento-v012-2026-12-17.md`, `four-fixes-v012.md`, `torrent-magnet-chat07-2026-12-17.md`.
- Roteiros de testes novos/modificados em `docs/testes/` devem ser avaliados individualmente; alguns são auxiliares de DPI e de testes isolados, com caminhos específicos deste computador.
- `docs/testes/capturas-dpi-v012/` contém **522 imagens (~23 MB)**; `docs/testes/capturas-v012/` contém **18 imagens (~0,5 MB)**. **Não adicionar em massa**: verificar privacidade visual e selecionar apenas capturas indispensáveis ao repositório.
- **Decisão do usuário:** `HANDOFF-RETORNO-CODEX.md` e `docs/HANDOFF-cloud-2026-12-16.md` foram substituídos pelo `HANDOFF.md` oficial e não precisam ser restaurados. Suas exclusões podem integrar o futuro commit após a revisão do staging; versões antigas seguem acessíveis no histórico Git. Referências do `HANDOFF.md` foram atualizadas.

## Quatro imagens da raiz — preservar fora da publicação, até decisão
- `paypal_crop.png`, `pix_corrigido.png`, `Pay_Pal_Logo_wine_86248225b5.svg`, `Pix_(Brazil)_logo.svg` estão não rastreados. Não há referência literal a esses nomes em código de produção `src/`, `assets/` e `packaging/`.
- Recomendação conservadora: **não incluir no commit 0.1.2**, não mover, não excluir, não adicionar ao ZIP; aguardar decisão do usuário sobre uso/licença/organização.

## Alertas técnicos e de publicação
- O diff de `src/ui.rs` é amplo (~599 linhas no diff). Foram verificados trechos e compilação/testes anteriores, mas **não houve auditoria manual linha a linha de todas as 68 alterações** nesta rodada. Não classificar a revisão integral como concluída.
- A busca pontual por marcadores comuns de chaves privadas/tokens nos novos arquivos de texto não encontrou correspondências; **isso não equivale a auditoria completa de segredos**. Relatórios contêm referências a caminhos locais do Windows e devem ser revisados antes de publicação pública.
- O workflow de release ainda **não foi executado no GitHub Actions**. O branch local não foi enviado e o comportamento da CI v0.1.2 não está comprovado.
- `dist/v012` permanece preservado; nenhum artefato foi publicado.
- Não iniciar 0.1.3, nem fazer push/tag/release sem autorização explícita.

## Próxima ação recomendada
1. Confirmar que as quatro imagens da raiz permanecem excluídas do commit público.
2. Manter as duas exclusões de HANDOFF autorizadas e referências atualizadas; revisar textos públicos e arquivos de teste/capturas.
3. Preparar um staging **seletivo e verificável** (sem `git add .`) e revisar `git diff --cached`, versões e documentação.
4. Solicitar aprovação específica para o commit local. Depois, solicitar autorização distinta para push/tag/release.

## Organização aplicada — staging seletivo (18/12/2026)
- README revisado: 0.1.1 continua sendo a prévia pública; 0.1.2 está em preparação, com validação integral limitada ao Brave. As seções históricas 0.0.x continuam identificadas como antigas.
- `git add` seletivo realizado para **89 arquivos** (66 modificações, 21 adições, 2 exclusões autorizadas). São os códigos Rust, host, extensão, empacotador, workflow, catálogos, ajuda, notas, documentação e roteiros principais de teste. Os novos módulos Rust essenciais estão incluídos.
- `git diff --cached --check`: **PASS** após correções pontuais de espaços finais em quatro arquivos de teste. Checagem de padrões comuns de tokens/chaves privadas em 86 textos selecionados: sem correspondências (não substitui auditoria de segurança completa).
- **Não selecionados:** 540 imagens/capturas de testes (~23,8 MB), quatro imagens soltas da raiz e `docs/testes/cloud-win-help-v012.cs` (modificação preexistente em auxiliar de automação de janelas; requer revisão específica considerando alerta anterior do Defender). Nenhum dos arquivos foi apagado ou movido.
- Os dois HANDOFFs históricos foram marcados como removidos **com anuência do usuário**; arquivos antigos seguem no histórico Git. O `HANDOFF.md` oficial foi atualizado para não exigir sua restauração.
- Staging não equivale a commit. **Sem commit, push, tag ou Release.** HEAD permanece `25fd441` na branch `work/portable-browser-0.1.2`; instalação habitual e `dist/v012` preservados.
- **Antes de commit/publicação:** validar workflow v0.1.2 em GitHub Actions quando autorizado; revisar especialmente o diff amplo de `src/ui.rs`, a situação do auxiliar C# não selecionado e a documentação pública. Seleção pode ser ajustada antes de confirmação do usuário.

## Revisão final de código e empacotamento
- Foi revisado o diff de 599 linhas em `src/ui.rs` e o novo `src/ui_duplicate.rs`, incluindo múltiplos diálogos, controle da seleção, substituição de arquivos e DPI. O auxiliar C# de automação `docs/testes/cloud-win-help-v012.cs` continua fora da seleção e fora do ZIP/Setup.
- Única correção adicional: rótulo do assistente passou a **Integrar com Brave** (sem anunciar Chrome/Edge). Foram repetidos Rust fmt/test/build, catálogos e Node PASS, e regenerados Setup e portátil; SHA-256 dos 21 arquivos do ZIP PASS. Ver `docs/testes/ajuste-empacotador-brave-2026-12-18.md`.
- Não foi encontrado impedimento técnico adicional nos testes executados para preparar um **commit local** da candidata. Uma validação de GitHub Actions e ambiente Windows 10 só pode ser descrita como não executada, não como falha conhecida.

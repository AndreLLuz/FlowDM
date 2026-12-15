# FluxoDM 0.1.1 — revisão visual dos idiomas no Windows

## Nova conferência — layout fixo em todos os idiomas (15/12/2026)

- 39 idiomas ativos (15.717 entradas: 403 por catálogo). Árabe, persa e hebraico usam leitura RTL somente nos textos, sem espelhar a geometria, menus, ícones ou categorias. Os 37 índices anteriores foram preservados; persa e hebraico retornaram como 37/38 e mantêm a ordem de apresentação original.
- Menu: espaço reservado para indicadores e setas; Português (Portugal) e Português (Brasil) diferenciados. O catálogo PT-PT passou por revisão própria; não foi copiado do PT-BR. Revisados também dias da semana e rótulos centrais em persa/hebraico.
- Compilação de conferência: `target/i18n-unmirrored-v011/release/fluxodm.exe`. A compilação anterior foi preservada. Sem publicação ou push.
- Protocolo de conferência: `scripts/review-layout-invariance-v011.ps1` verifica geometria igual à inglesa, ausência de WS_EX_LAYOUTRTL/WS_EX_RIGHT, ordem dos menus, seleção de idioma, rótulos e capturas reais do menu e diálogos em perfil isolado.
- A cobertura completa não equivale a tradução homologada por falantes nativos; manual offline integral permanece PT-BR/EN. Não declarar qualidade linguística integral ou certificação Windows 10.

Capturas em `target/i18n-unmirrored-v011/visual-reviewed-39/`. Foram verificadas visualmente as capturas do árabe, persa, hebraico e português europeu, incluindo o menu árabe e diálogos RTL. O relatório anterior de 37 idiomas abaixo é histórico.
**Data:** 15/12/2026. Cópia ativa FluxoDM-Chat. Branch work/ui-refinement-0.1.1.

## Escopo e resultados
- 37 idiomas ativos; 403 chaves por idioma (14.911 entradas). Farsi e Hebraico estão inativos, com arquivos de catálogo preservados.
- Windows do usuário: execução real via perfil LOCALAPPDATA isolado. Nenhum download foi iniciado nos testes de navegação.
- 37 capturas da janela principal no tema escuro, inspecionadas visualmente; os caracteres latinos (incluindo diacríticos), árabes, georgianos, gregos, cirílicos, chineses, japoneses, coreanos, devanágari e tailandeses foram renderizados no PC testado, sem quadrados de glifos ausentes observados na janela principal.
- Verificação automatizada de 14 rótulos de botões por idioma (518 comparações exatas com os catálogos).
- 48 capturas adicionais (Adicionar, Magnet, Opções e Agendador) em 12 idiomas: árabe, búlgaro, chinês simplificado e tradicional, georgiano, hindi, japonês, coreano, mongol, português do Brasil, russo, tailandês. Foram inspecionadas amostras desses diálogos, não todas as combinações de estados.
- Ajustes terminológicos: Torrent/Magnet, velocidade de transferência, retomada, nomes de categorias, dias da semana, filas e comandos dos diálogos.
- Corrigida a Ajuda para que o manual PT seja selecionado pelo código de idioma em vez dos índices antigos. No agendador e nos combos, nomes padrão de filas são localizados para exibição, sem regravar o nome armazenado; o campo editável mantém o nome real.
- Restauração da escala compacta anteriormente aprovada; remoção da persistência indevida de alinhamento RTL após trocar do árabe para idiomas LTR; campos de endereço, caminho e valores numéricos permanecem LTR.
- Corrigida colisão de nomes de diretórios temporários dos testes segmentados em execução paralela; alteração restrita ao teste.

## Evidências no projeto
- Executável: `target/i18n-work-v011/release/fluxodm.exe`.
- Capturas: `target/i18n-work-v011/visual-reviewed-37/` (arquivos nomeados pelo locale e diálogo).
- Logs: `target/i18n-work-v011/review-final-test.log`, `review-final-build.log`, `review-final-gui.log` na mesma pasta.
- Reproduzir: `node scripts/check-locales.cjs`; `cargo test --locked --offline --target-dir target/i18n-work-v011`; `cargo build --release --locked --offline --target-dir target/i18n-work-v011`; `powershell -NoProfile -File scripts/review-visual-exact-v011.ps1`.
- Ciclo final: 106 testes aprovados, 2 ignorados, zero falhas; build release bem-sucedida, 518 comparações exatas de rótulos, 37 capturas da janela principal e 48 de diálogos. Mantidos dois avisos de código não utilizado já existentes. `git diff --check` passou. Ver logs finais.

## Pendências de qualidade (não declarar tradução integral homologada)
- Ainda há rótulos longos com reticências em botões/cabeçalhos; revisar larguras e abreviações de forma contextual, inclusive em uma janela mais estreita.
- Revisar todos os diálogos, submenus, tooltips, mensagens de erro e estados de download; conferir tema claro, Windows 10 e diferentes resoluções/DPIs/fontes. A revisão feita é no Windows disponível, não nos dois sistemas.
- Validar o árabe com falantes nativos e refinar leitura de textos mistos RTL/LTR; não reativar Farsi/Hebraico sem uma revisão dedicada.
- Traduções de catálogo ainda têm origem parcialmente automática. Uma comparação exata de strings não prova qualidade linguística; revisar com falantes nativos.
- O manual offline continua integralmente em PT e EN apenas.
- Não houve commit, push, merge, tag ou release no GitHub. A etapa seguinte aguarda a conferência do usuário.

### Resultado final da nova conferência
- 107 testes Rust aprovados, 2 ignorados, zero falhas; compilação release concluída.
- 39 idiomas testados ao trocar na aplicação real: 546 comparações exatas de rótulos, geometria idêntica à inglesa, ordem de menus e 39 seleções de rádio verificadas; nenhuma janela/controle testado com flags de espelhamento.
- 39 capturas principais, 60 capturas de diálogos (15 idiomas), 5 capturas do menu de idiomas em árabe, persa, hebraico e ambos os portugueses. Revisão visual de amostras e da janela principal dos sistemas de escrita prioritários; alguns rótulos extensos ainda usam reticências.
- Português europeu: 197 de 403 entradas distintas do PT-BR; termos compartilhados não precisam ser artificialmente diferentes.
- Logs: `target/i18n-unmirrored-v011/final-layout-test.log`, `target/i18n-unmirrored-v011/final-rust-test.log`. `git diff --check` sem erros.

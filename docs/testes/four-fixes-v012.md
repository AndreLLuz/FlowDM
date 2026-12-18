# FluxoDM 0.1.2 — validação das quatro correções

## Estado preservado

- Pasta oficial: `C:\Users\AndreLL\Documents\FluxoDM-Chat`.
- Branch: `work/portable-browser-0.1.2`; HEAD ao iniciar e terminar: `25fd441`.
- Checkpoints preservados: `f43c50f14d2e226291c5ecbea4149e46544fda11` e `781cf1feb9271132f7078e60d8cbb04f1e66867e`.
- Backup externo preservado: `C:\Users\AndreLL\Documents\FluxoDM-Chat-Backup-20261216-2252`, com árvore do projeto e manifestos de verificação. Nenhuma gravação realizada nele.
- Stash e branch de backup preexistentes preservados. Imagens soltas e capturas não rastreadas preservadas.
- Nenhuma alteração em DPI, escalas, resoluções, outros recursos, instalação habitual ou perfis pessoais. Sem commit, push, tag, release ou mudança de versão nesta rodada.

## Implementação conferida

O histórico atual já contém o envio do nome identificado pelo navegador através da extensão, Native Messaging e IPC, validação do nome, sugestão de categoria/pasta, numeração antes da extensão, proteção contra destinos existentes e captura sem restaurar a principal.

A regressão adicional comprovou uma falha restante: URL final `asset.zip` com nome real `redirected.exe` deixava o EXE em Compactados. Em `receive_browser_link`, a categoria agora é definida pelo nome informado pelo navegador antes de atualizar o destino. A mudança de produção nesta rodada tem apenas três linhas em `src/ui.rs`; nenhuma função de DPI foi alterada. A confirmação é nova, portanto a mudança não substitui uma escolha manual do usuário.

## Testes executados

| Teste | Resultado | Evidência |
|---|---|---|
| Formatação Rust | PASS | `target/four-fixes-v012/fmt-final.log` |
| Rust completo | 116 aprovados, 2 ignorados, 0 falhas | `target/four-fixes-v012/rust-final.log` |
| Build release offline/locked | PASS; dois avisos de código não usado | `target/four-fixes-v012/build-final.log` |
| GUI antes da correção residual | FAIL reproduzido somente na categoria conflitante com URL | `target/four-fixes-v012/gui-before.log` |
| GUI depois da correção | PASS | `target/four-fixes-v012/gui-final.log` |
| Host Native Messaging real | PASS | `target/four-fixes-v012/host-final.log` |
| Contrato onDeterminingFilename | PASS | `target/four-fixes-v012/determining.log` |
| Extensão e captura automática simulada | PASS | `target/four-fixes-v012/extension.log`, `auto.log` |
| Captura/observação em Brave, Chrome e Edge reais | PASS, perfis isolados | `target/four-fixes-v012/browsers.log` |
| Catálogos de idiomas | PASS, 39 × 406 strings | `target/four-fixes-v012/locales.log` |
| git diff --check | PASS | conferência final |

### Cobertura funcional das quatro correções

- Três downloads HTTP efetivos de payload sintético com nome `7z2606-x64.exe`: destinos em `Downloads/Programas`, nomes original, `_2` e `_3`, todos com 131072 bytes e SHA-256 idêntico. Primeiro e segundo arquivos mantidos ao baixar o terceiro.
- Nome e destino na janela de conclusão conferidos contra os arquivos gravados.
- URL opaca com nome informado, e URL `.zip` com nome real `.exe`: o nome e a categoria corretos chegam à GUI.
- ZIP, PDF e MP3 mantêm suas categorias; comportamento atual de ISO apenas verificado, não alterado nesta etapa.
- Captura com principal oculta: somente confirmação visível. Host com principal minimizada: permanece minimizada e confirmação visível. Cold start real pelo host: nome/pasta preservados e principal oculta.
- Compatibilidade com envio legado sem nome, segunda instância `--url`, recusa de diálogo ocupado, bloqueio de URL `file:` e handshake.
- Testes unitários existentes de colisão também cobrem caminhos reservados e arquivo `.part` existente.

Scripts novos: `check-four-fixes-v012.ps1` e `check-four-fixes-host-v012.ps1`. Ambos usam o build isolado abaixo e dados de teste sob `target`, sem alterar o Registro.

## Limites

Os downloads funcionais usam HTTP local sintético; o instalador real do 7-Zip na internet não foi baixado nesta rodada. O teste dos três navegadores é de observação/captura da extensão; não equivale à matriz completa navegador → host → aplicativo. O host real e a GUI foram verificados separadamente. A matriz Brave 24/24 histórica não foi repetida nem substituída. Windows 10, DPI e demais pendências continuam fora deste fechamento.

## Executável validado

`target/four-fixes-v012/build/release/fluxodm.exe`

SHA-256: `094d9d65ccd4f603473e7ae363533cd0e5f08a914549c2e79b733ef2f7daef9d`

Host correspondente: `target/four-fixes-v012/build/release/fluxodm-native-host.exe`

SHA-256: `a7e14ed833ef94c708f80b94a05d3c816fa0f1b4438e35a375a0c996acacb3ff`

Os executáveis anteriores e `dist/v012` não foram substituídos. A instalação habitual ainda precisa receber uma futura atualização de pacotes para usar esta correção residual. Não considerar o instalador/ZIP atual como recompilado ou aprovado nesta rodada.

# Ajuste do empacotador e escopo Brave — 18/12/2026

- Base de trabalho: `C:\Users\AndreLL\Documents\FluxoDM-Chat`; sem commit, push, publicação ou instalação.
- `scripts/package-v012.ps1` usa a mesma origem canônica `target/dpi-fix-v012/release` tanto para build quanto para cópia. Acrescentada comparação SHA-256 dos dois executáveis (`fluxodm.exe` e `fluxodm-native-host.exe`) entre origem e pasta de estágio para detectar divergência de payload.
- `packaging/FluxoDM-v012.iss` já estava ajustado para ofertar somente Brave; mantido. O `LEIA-ME.txt` emitido pelo script também já orienta somente Brave.
- `packaging/BrowserSetup.cs`: seletor e argumentos do assistente limitados a Brave. O Native Messaging do Brave utiliza a chave compartilhada `HKCU/Software/Google/Chrome/NativeMessagingHosts`, por exigência do Chromium; não implica teste ou suporte certificado para Chrome.
- Validação: compilação estática do assistente C# em DLL temporária: PASS; `git diff --check`: PASS.
- Tentativa de executar `scripts/package-v012.ps1 -SkipBuild` bloqueada pela política de execução de scripts do Windows (`PSSecurityException`). A política **não** foi modificada, contornada ou enfraquecida. Assim, nenhum ZIP/Setup atualizado foi gerado por esta rodada e nenhum instalador foi executado.
- Antes da distribuição: executar empacotamento e verificar SHA-256/ZIP/Setup em ambiente com política autorizada, sem sobrescrever `dist/v012` ou instalar no perfil real sem autorização. Chrome/Edge fora do escopo de validação da 0.1.2.

## Fechamento posterior nesta mesma data — pacotes e instalação isolada

- O sistema continua com `Get-ExecutionPolicy = Restricted`; nenhum escopo de política, Defender ou SmartScreen foi alterado. O empacotamento foi executado por comandos diretos permitidos no terminal, sem chamar o arquivo `.ps1` bloqueado.
- Rust: `cargo fmt --check --all`, `cargo test --locked --offline --target-dir target/dpi-fix-v012` e `cargo build --release --locked --offline --target-dir target/dpi-fix-v012` PASS (127 testes aprovados; 2 fixtures de torrent ignoradas na execução padrão). Avisos de código não usado não são falhas.
- Correção comprovada: havia LF antes do BOM nos arquivos `packaging/FluxoDM-v012.iss` e `scripts/package-v012.ps1`; o compilador Inno Setup falhou inicialmente com “Text is not inside a section” na linha 2. A remoção do LF inicial/BOM deslocado resolveu o erro; Inno Setup 6.7.3 compilou o Setup PASS.
- Ajuda offline regenerada (19 capítulos por idioma), assistente C# do Brave compilado, estágio atualizado e binários de origem confrontados com cópias por SHA-256.
- Catálogos: 39 idiomas × 424 textos PASS. Testes Node: extensão, captura automática, captura em navegador e handshake nativo PASS; Chrome/Edge nos smokes são observações de baixo nível, **não** validação E2E nem mudança de escopo. Em Edge, Native Messaging respondeu host não encontrado (esperado no escopo Brave).
- ZIP íntegro: 21 arquivos do estágio conferidos individualmente por SHA-256, presença de `portable.flag` e ausência de resíduos pessoais; `SHA256SUMS.txt` verificado.
- Setup validado por compilação modificada exclusivamente para smoke isolado (AppId diferente, destino temporário, sem atalhos e sem tarefas de navegador). Instalação silenciosa: PASS; os 21 arquivos instalados foram idênticos ao estágio por SHA-256; desinstalação: PASS. A instalação pessoal não foi substituída. Esse teste não percorre o assistente interativo nem instala a extensão no Brave real.
- Atualizados os scripts de teste para referenciar o estágio atual e validar somente o registro Brave; esses scripts específicos não foram executados nesta rodada por causa da política de execução.
- Workflow manual de release preparado localmente para v0.1.2 (sem acioná-lo), mantendo a opção de publicação desativada por padrão; criadas notas `docs/release-v0.1.2.md`.
- Artefatos **candidatos locais**: `target/dpi-fix-v012/package/FluxoDM-Setup-0.1.2-x64.exe` (SHA-256 `c4fffb5af88cb1859c08f5957b2b1a5d71208ab98958e842026329f468117b76`); `FluxoDM-Portable-0.1.2-x64.zip` (SHA-256 `63825c558fffc62e895fc085a4361330f23de20180db1fd118bfa34205bf75cf`).
- Antes de declarar pronto para GitHub: revisar todos os diffs/arquivos não rastreados, conferir a situação das quatro imagens da raiz, verificar workflow na CI, obter aprovação para commit/push/tag/release. `dist/v012` não foi alterado.

## Revisão técnica final — 18/12/2026

- Inspecionados diff de `src/ui.rs` (controle de seleção, múltiplas confirmações, DPI, duplicatas, ações após conclusão e recuperação de substituição), módulo `src/ui_duplicate.rs` e modificação não selecionada do auxiliar `docs/testes/cloud-win-help-v012.cs`. O auxiliar não integra o aplicativo/distribuição e foi mantido fora do commit.
- Corrigida uma inconsistência real de interface: botão `Brave / Chrome / Edge` em `src/ui.rs` substituído por `Integrar com Brave`, alinhando o rótulo ao assistente e à instalação 0.1.2.
- `cargo fmt --check --all`, `cargo test --locked --offline` e `cargo build --release --locked --offline` PASS; 127 testes Rust aprovados (2 de torrent ignorados na suíte padrão); verificação dos 39 catálogos × 424 textos e testes Node de extensão/captura automática PASS.
- Setup e ZIP regenerados a partir do novo executável. Arquivos do ZIP individualmente comparados por SHA-256 com o estágio (21/21 PASS), `portable.flag` presente e `SHA256SUMS.txt` validado.
- **Hashes atuais, substituindo os candidatos anteriores:** Setup `daffe450f7a3318d76f855d4456bf63893227ac44eab431ee9b6f1f38798dfe0`; portátil `c46ffbd33208827284279a262611e4c121bf4323e30b694bfed2f28c857467ab`.
- A instalação/desinstalação isolada foi repetida para este pacote final (21 arquivos por SHA-256): PASS, com AppId e destino de testes separados.
- Sem modificar o Windows Defender, a instalação habitual, o Registro real ou `dist/v012`.

- Após a regeneração final, foi repetido o smoke isolado do instalador: **instalação silenciosa PASS, 21 arquivos idênticos ao estágio por SHA-256, desinstalação PASS**; identidade do Inno Setup distinta, sem modificar a instalação pessoal e sem executar integração no Brave real.

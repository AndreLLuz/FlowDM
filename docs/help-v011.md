# Manual offline do FluxoDM 0.1.1

A janela **Ajuda > Índice da ajuda** é nativa Win32 e apresenta uma árvore com 19 capítulos e o conteúdo à direita. O programa inclui os textos PT-BR e EN-US compilados no próprio executável por `include_str!`, portanto o índice funciona mesmo sem uma pasta externa.

A opção **Imprimir** abre uma edição HTML offline do manual no navegador padrão. Os dois idiomas usam os mesmos arquivos-fonte `help/pt-BR/manual.txt` e `help/en-US/manual.txt`, que são transformados em `index.html` pelo script local sem dependências `scripts/build-help-v011.cjs`. A pasta `help` precisa acompanhar o executável para essa função e para consulta direta por navegador.

## Gerar e preparar

```powershell
node scripts/build-help-v011.cjs
cargo build --release --locked --offline --target-dir target\help-v011
node scripts/build-help-v011.cjs --release-dir target\help-v011\release
```

Abrir: `target\help-v011\release\fluxodm.exe`.

Menu Ajuda: Índice, Tutoriais, Agendar filas, Torrent e Magnet, Dica do dia, Site do FluxoDM, Entrar em contato, Verificar atualizações, Sobre o FluxoDM e Indique a um amigo. Os links externos exigem clique do usuário e abrem GitHub; a verificação de atualizações é **manual** e não instala nada.

## Formato CHM

Os arquivos `idman.chm`, `tutor.chm`, `scheduler.chm`, `grabber.chm` da instalação local do IDM foram apenas **identificados como referência de organização**. O projeto não copia, extrai nem redistribui seus textos ou recursos. O compilador `hhc.exe` do HTML Help Workshop não está instalado, portanto esta etapa utiliza um **manual nativo integrado + HTML offline** em lugar de prometer um CHM inexistente. Não foi instalado software nem modificada a instalação do IDM.

Para imprimir, clique em **Imprimir** na janela Ajuda, depois pressione **Ctrl+P** no navegador aberto. A opção **Opções** explica a pesquisa e as ferramentas adicionais disponíveis na edição HTML. A Dica do dia usa o calendário local do Windows. A opção Indique a um amigo copia o endereço do repositório para a área de transferência, somente quando clicada.

## Limitações intencionais

- O HTML abre no navegador padrão, não dentro do renderizador nativo; é possível personalizar isso em versão posterior.
- O visual do índice se inspira na estrutura do sistema de ajuda do Windows, mas não replica as imagens, textos e janelas do IDM.
- Atualizações: consulta manual à lista de Releases no GitHub, sem download ou instalação automática.
- As traduções do manual cobrem PT-BR e EN-US; demais idiomas planejados não estão habilitados.
- O projeto continua experimental, e a revisão visual em DPI, Win10 e Win11 deverá ocorrer antes de distribuição.

## Testes

`cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --offline`, `cargo build --release --locked --offline --target-dir target\help-v011`, `node scripts/build-help-v011.cjs --release-dir target\help-v011\release` e verificações da interface Win32. Em nenhuma etapa executar `git push` ou publicar um Release sem aprovação expressa.

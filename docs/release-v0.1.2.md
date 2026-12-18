# FluxoDM v0.1.2 — prévia experimental (Windows x64)

Esta prévia acrescenta integração opcional com o **Brave** por extensão carregada manualmente e Native Messaging, além de aprimoramentos de downloads, interface, ajuda offline e versão portátil. Não é uma versão estável nem um instalador assinado digitalmente.

## Destaques

- Captura de links HTTP/HTTPS no Brave com confirmação de destino no FluxoDM e fallback para o navegador quando a integração falha.
- Tratamento de downloads repetidos e nomes com extensão conhecida; melhorias em pausa, retomada, conclusão e exclusão.
- Ajustes de DPI para telas com resoluções e escalas diferentes, incluindo telas menores.
- ZIP portátil com `portable.flag` e dados locais independentes; instalador com opção de integração **Brave** (a extensão exige carregamento manual).
- Ajuda offline e catálogos de interface em 39 idiomas.

## Validações e ressalvas

- Verificações locais de Rust, Node, catálogos, ZIP e instalação/desinstalação **isolada** passaram em Windows 11; a instalação habitual não foi substituída.
- Brave: cenários de captura, fallback, erro/timeout de host e cancelamento foram testados anteriormente; ver `docs/testes/browser-captura-simultanea-2026-12-17.md`.
- A matriz completa do Chrome/Edge **não faz parte do escopo de validação da 0.1.2**. O registro de Native Messaging usado pelo Brave compartilha caminho do Chromium; não representa certificação de Chrome.
- Windows 10, computadores diferentes, configurações de vários monitores e revisão humana completa dos idiomas permanecem não verificados.
- É uma prévia sem assinatura de código. Não desative Microsoft Defender, SmartScreen ou outras proteções para executá-la.

## Distribuição

O lançamento deverá disponibilizar `FluxoDM-Setup-0.1.2-x64.exe`, `FluxoDM-Portable-0.1.2-x64.zip` e `SHA256SUMS.txt` para conferência de integridade. Os hashes definitivos devem ser gerados a partir dos arquivos do próprio lançamento, pois uma compilação em outra máquina pode produzir hashes diferentes.

Este documento prepara a publicação; **nenhuma publicação é autorizada por sua criação**.

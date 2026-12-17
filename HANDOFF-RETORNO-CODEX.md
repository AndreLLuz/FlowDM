# FluxoDM 0.1.2 — Retorno ao Codex (16/12/2026)

## Estado
ComboBoxes corrigidos no modo escuro e conferidos nos dois temas. Nada foi publicado, sem tag ou release, versão mantida em 0.1.2, instalação habitual não alterada.

## Alterações de código
- `src/ui.rs`, `theme()`: ComboBoxes usam `DarkMode_CFD` no escuro; demais controles seguem com `DarkMode_Explorer`; no claro, todos seguem com `Explorer`.
- `src/win32.rs`: declaração de `GetClassNameW`.
- Cópia do `ui.rs` anterior à correção: `%TEMP%\fluxodm-bkp\ui.rs.antes-combo`.
- Nesta segunda etapa não houve mudança no código do aplicativo nem nas dimensões das janelas.

Os demais arquivos modificados que aparecem no `git status` já estavam assim antes deste trabalho (exceto `win32.rs`) e foram preservados.

## Arquivos adicionados
- `docs/testes/capture-combos-v012.ps1` (gera as capturas em área isolada dentro de `target`)
- `docs/testes/capturas-v012/`
- `HANDOFF-RETORNO-CODEX.md`

## Executável
`C:\Users\AndreLL\Documents\FluxoDM-Chat\target\release-v012\release\fluxodm.exe`
- 14.429.696 bytes, 2026-12-16 20:10:21
- SHA-256: `5A67CA4B4E3C4910FA23A7BDAC275B8B014031B3A21F7CEBA40B524DEA75C72D`
- Compilação: `cargo build --release --target-dir target\release-v012` (passou, com avisos de código não utilizado)

## Testes
- `check-chat-review-v012.ps1`: `CHAT_REVIEW_GUI=PASS`, código 0 (após a correção; o código não mudou depois).
- `capture-combos-v012.ps1`: `CAPTURAS=OK`.
- Confirmação, Opções e Agendador, claro e escuro: campos fechados e listas coerentes com o tema.
- Modo claro: o tema aplicado (`Explorer`) é o mesmo de antes da correção. Não foi feita comparação pixel a pixel com um binário anterior.
- `cargo test` não foi executado.

## DPI
216 DPI (225%), área útil de 3840x2052. As janelas secundárias usam 85% das medidas de projeto.

| Janela | Área cliente (px) | Controles visíveis fora dela |
|---|---|---|
| Confirmação | 1338x744 | 0 |
| Opções | 1185x803 | 0 |
| Agendador | 1930x1318 | 0 |

A confirmação mede o esperado: 700x390 x 0,85 x 2,25. As capturas anteriores (1366x823) tinham o tamanho da janela inteira; as faixas pretas eram as bordas invisíveis, recortadas nas novas. Não se constatou corte de controles. O caminho longo em "Salvar como" ultrapassa o campo de edição, o que é rolagem normal de texto. Dimensões mantidas.

## Capturas
Pasta: `C:\Users\AndreLL\Documents\FluxoDM-Chat\docs\testes\capturas-v012`
- `confirmacao-escuro.png`, `confirmacao-claro.png`
- `opcoes-escuro.png`, `opcoes-claro.png`
- `agendador-escuro.png`, `agendador-claro.png`
- Listas: `confirmacao-{tema}-lista{303,315,316}.png`, `opcoes-{tema}-lista531.png`, `agendador-{tema}-lista{623,632}.png`

## Pendências
- Outras escalas DPI (100%, 125%, 150%) e outras resoluções não foram testadas. No Agendador (1930x1318 px a 225%), vale conferir telas menores.
- Troca de tema com um diálogo aberto e inicialização já no modo claro não foram testadas (o tema foi alternado pelo menu, com os diálogos fechados).
- Observado, não alterado: o título de Opções aparece sem acentos ("Configuracoes... Avancado").
- O `HANDOFF-CODEX-0.1.2.md` recebido termina cortado na seção 5, com um "-" solto. Conferir se faltam requisitos.

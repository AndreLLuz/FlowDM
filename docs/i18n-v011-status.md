# FluxoDM 0.1.1 — cobertura dos idiomas

Auditoria automática de cobertura. **Não equivale a revisão linguística.** Textos idênticos ao inglês podem ser termos técnicos válidos.

| Índice | Idioma | Total de chaves | Diferentes do inglês | Iguais ao inglês |
|---:|---|---:|---:|---:|
| 0 | English (en) | 403 | 0 | 403 |
| 1 | Arabic (ar) | 403 | 401 | 2 |
| 2 | Bosnian (bs) | 403 | 388 | 15 |
| 3 | Belgian Dutch (nl-BE) | 403 | 392 | 11 |
| 4 | Bulgarian (bg) | 403 | 400 | 3 |
| 5 | 简体中文 (zh-CN) | 403 | 402 | 1 |
| 6 | 正體中文 (zh-TW) | 403 | 402 | 1 |
| 7 | Czech (cs) | 403 | 396 | 7 |
| 8 | German (de) | 403 | 391 | 12 |
| 9 | Dansk (da) | 403 | 378 | 25 |
| 10 | Spanish (es) | 403 | 399 | 4 |
| 11 | Estonian (et) | 403 | 397 | 6 |
| 12 | Finnish (fi) | 403 | 396 | 7 |
| 13 | Français (fr) | 403 | 395 | 8 |
| 14 | Georgian (ka) | 403 | 400 | 3 |
| 15 | Greek (el) | 403 | 396 | 7 |
| 16 | Hindi (hi) | 403 | 402 | 1 |
| 17 | Hungarian (hu) | 403 | 397 | 6 |
| 18 | Indonesian (id) | 403 | 396 | 7 |
| 19 | Italiano (it) | 403 | 394 | 9 |
| 20 | Japanese (ja) | 403 | 400 | 3 |
| 21 | Korean(한국어) (ko) | 403 | 402 | 1 |
| 22 | Mongolian (mn) | 403 | 401 | 2 |
| 23 | Malay (ms) | 403 | 392 | 11 |
| 24 | Dutch (nl) | 403 | 388 | 15 |
| 25 | Norwegian(Bokmål) (nb) | 403 | 390 | 13 |
| 26 | Polski (pl) | 403 | 395 | 8 |
| 27 | Português (Portugal) (pt) | 403 | 400 | 3 |
| 28 | Português (Brasil) (pt-BR) | 403 | 398 | 5 |
| 29 | Romanian (ro) | 403 | 392 | 11 |
| 30 | Russian (ru) | 403 | 401 | 2 |
| 31 | Slovak (sk) | 403 | 399 | 4 |
| 32 | Serbian (sr) | 403 | 396 | 7 |
| 33 | Swedish (sv) | 403 | 389 | 14 |
| 34 | Thai (ไทย) (th) | 403 | 402 | 1 |
| 35 | Türkçe (tr) | 403 | 397 | 6 |
| 36 | Tiếng Việt (vi) | 403 | 398 | 5 |
| 37 | Farsi (فارسی) (fa) | 403 | 401 | 2 |
| 38 | Hebrew (עברית) (he) | 403 | 400 | 3 |

## Estado

- 39 idiomas ativos; Farsi (fa) e Hebraico (he) restaurados após separar a direção da escrita da disposição da interface.
- Todos os catálogos ativos possuem as mesmas 403 chaves. A validação de placeholders, atalhos e literais é executada com `node scripts/check-locales.cjs`.
- A interface é Unicode e funciona offline. A tradução automática inicial ainda requer revisão semântica contextual.
- Ajuda offline: conteúdo integral em português e inglês; demais idiomas usam manual em inglês. Os comandos da janela de ajuda têm traduções de catálogo.
- Consulte `docs/i18n-v011-visual-review.md` para os testes no Windows, limitações e próximas pendências.

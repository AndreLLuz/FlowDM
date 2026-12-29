# Correção independente — visibilidade dos botões Ocultar aba

**Situação:** 🟢 Concluída e aprovada pelo responsável. Correção separada do item 08 do [cronograma de refatoração](CRONOGRAMA-0.2.3.md).

## Causa e escopo

O problema já existia na tag `v0.2.2`: `tab_visibility` ocultava corretamente os controles das abas inativas, mas as duas chamadas finais para os IDs 247 e 266 reexibiam os botões de acordo apenas com a preferência `progress_show_hide_buttons`, independentemente da aba ativa.

Em `src/ui_progress.rs`, a regra de visibilidade agora considera a aba e a preferência ao mesmo tempo. Cada controle recebe a visibilidade correspondente uma única vez. Os rótulos, posições e ações existentes dos botões, a preferência persistida, a lógica de seleção de abas e a lógica de transferência permanecem como antes. O teste `hide_buttons_only_appear_on_their_own_tab_when_enabled` cobre os três estados de aba, as duas configurações da preferência e a visibilidade dos demais controles das abas.

| Aba ativa | Preferência habilitada | Preferência desabilitada |
| --- | --- | --- |
| Progresso do download | Nenhum botão Ocultar aba | Nenhum |
| Limitar velocidade | Apenas ID 247 | Nenhum |
| Opções ao concluir | Apenas ID 266 | Nenhum |

## Validação

- `cargo fmt --all -- --check` e `git diff --check` passaram.
- Suíte completa fora do sandbox: `cargo test --offline --locked --quiet`, 513 aprovados (393 + 84 + 36), zero falhas/ignorados. O incremento de um teste corresponde à regressão de visibilidade.
- Os 13 testes Node das extensões, regras e concorrência de captura, host real Firefox, helper/registro (68 verificações), verificações estáticas do instalador e 39 catálogos com 677 chaves cada também passaram fora do sandbox.
- Build Release fora do sandbox: `cargo build --offline --locked --release --bin fluxodm --bin fluxodm-native-host --bin fluxodm-fetch` concluiu. A build integra o item 08 local e esta correção independente; o executável mantém versão 0.2.2.
- `target/release/fluxodm.exe` — SHA-256 `219D60DDA0D2AF3748245831DF6D88E9D3E16B841477E57435EACEB9963544BF`.
- `target/release/fluxodm-native-host.exe` — SHA-256 `1D2B4ED131AE27153D8FBDF9035A199C409447E65D31335B1B78B938A4CF4D40`.
- `target/release/fluxodm-fetch.exe` — SHA-256 `92112F86EF90CA670BFB6F378CD7024FB4A29C43CFE0D42B9264FDB5CAA38B38`.

## Teste manual pelo responsável

1. Abrir a build oficial, selecionar um download e abrir a janela de progresso.
2. Alternar entre as três abas, conferindo a tabela acima com a opção de exibição habilitada.
3. Em Opções > Downloads > Personalizar diálogo de progresso de download, desmarcar Mostrar botões “Ocultar aba” e confirmar que os botões desaparecem nas duas abas opcionais. Restaurar a preferência, se desejado.

Arquivos desta correção: `src/ui_progress.rs`, este registro e a anotação de aprovação no cronograma. Item 08 aprovado e registrado separadamente.

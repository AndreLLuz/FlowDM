# Catálogos de interface

Os 39 códigos e seus índices são definidos em `src/ui_i18n.rs`; mantenha a ordem para preservar as preferências já salvas. Os JSONs são incorporados ao executável: a aplicação não consulta serviços de tradução nem precisa de conexão para trocar o idioma.

Cada catálogo usa as mesmas chaves de `pt-BR.json`. As chaves legadas identificam menus e colunas. Os textos extraídos dos diálogos usam o texto original como chave. Valores formatados usam parâmetros numerados (`{0}`, `{1}`); preserve cada parâmetro e os atalhos após `\t`. Não traduza URLs, caminhos, nomes de arquivos, nomes de filas criados pelo usuário ou identificadores técnicos.

Origem: os catálogos adicionais foram preparados por tradução automática a partir do inglês, com ajustes de terminologia e validação estrutural. Ainda precisam de revisão linguística por falantes de cada idioma. As abreviações dos dias da semana seguem os dados de localização do Intl/ICU.

O manual de ajuda é um conteúdo separado: há versões em português e inglês. Idiomas diferentes do português usam o manual inglês. Mensagens técnicas fornecidas pelo sistema operacional, pelo servidor ou por bibliotecas podem permanecer no idioma de origem. Diálogos do próprio Windows, como o seletor de fontes, seguem o idioma do Windows.

Validação offline: `node scripts/check-locales.cjs` e `cargo test --locked --offline`. A verificação compara chaves, parâmetros, atalhos e referências de texto na interface; os testes Rust também verificam a persistência de todos os índices e o tratamento literal de valores inseridos pelo usuário.

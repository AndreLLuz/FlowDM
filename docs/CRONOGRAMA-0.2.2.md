# Cronograma 0.2.2

| Nº | Ajuste | Situação |
| -- | --- | --- |
| 01 | Barra de atualização enchendo | 🟢 Concluído |
| 02 | Aba Salvar: pasta temporária e data do servidor | 🟢 Concluído |
| 03 | Aba Downloads: opções restantes | 🟢 Concluído |
| 04 | Aba Proxy/Socks: proxy HTTP/HTTPS funcionando | 🟢 Concluído |
| 05 | Aba Sites e Usuários funcionando | 🟢 Concluído |
| 06 | Aba Dial Up/VPN: manter desativada com aviso claro | 🟢 Concluído |
| 07 | Menu de contexto funcionando | 🟢 Concluído |
| 08 | Painéis de download e botão Baixar este vídeo | 🟢 Concluído |
| 09 | Firefox e Opera | 🟢 Concluído |
| 10 | Magnet: Ler e iniciar | 🟢 Concluído |
| 11 | Link vencido: capturar novo endereço e retomar | 🟢 Concluído |
| 12 | Regressão e atualização na VM | 🟢 Concluído |
| 13 | Notas, pacote, VM e publicação | 🟢 Concluído |

**Evidências do item 12:** suíte Rust completa aprovada (512 testes); testes automatizados das extensões e do host Firefox aprovados; 68 verificações do helper de integração aprovadas; os 39 catálogos passaram com 677 chaves e referências de interface válidas; instalador de teste compilado com Inno Setup 6.7.3. Na VM, o usuário aprovou a instalação por cima da 0.2.1; histórico e downloads pausados foram preservados. `cargo fmt --check` continua apontando diferenças de formatação preexistentes em arquivos do projeto; elas não foram reformadas neste item.

**Evidências do item 13:** About, README e notas identificam a 0.2.2 como prévia experimental pública e informam que as extensões Chrome, Edge, Firefox e Opera estão em análise nas lojas. Instalador x64, ZIP portátil e `SHA256SUMS.txt` foram publicados em [GitHub Releases v0.2.2](https://github.com/AndreLLuz/FlowDM/releases/tag/v0.2.2). A release usa a tag `v0.2.2` no commit `3f8ec66`; instalador e portátil têm SHA-256 registrados no arquivo publicado. Commit da preparação: `3f8ec66`; commit posterior que registra este item concluído: documentado no histórico Git.

## Pendências futuras

- 🔴 Suporte a SOCKS na aba Proxy/Socks, adiado após a aprovação do proxy HTTP/HTTPS no item 04.
- 🔴 Integração futura da discagem Dial Up legada com os downloads. A aba permanece desativada enquanto essa integração não existir.
- 🔴 HLS/DASH, DRM e transmissões ao vivo ficam fora do item 08. O painel inicial trabalha com arquivos de mídia diretos HTTP/HTTPS e links selecionados.

# FlowDM 0.1.3 — cronograma de implementação

| Nº | Ajuste | Situação |
|---:|---|---|
| 01 | Adicionar localização do servidor | 🟢 Concluído |
| 02 | Exibir bandeira e nome do país | 🟢 Concluído |
| 03 | Remover texto técnico do rodapé | 🟢 Concluído |
| 04 | Preservar faixa cinza inferior | 🟢 Concluído |
| 05 | Botão de minimizar para a bandeja | 🟢 Concluído |
| 06 | Ícone de downloads ativos na bandeja | 🟢 Concluído |
| 07 | Restaurar janelas minimizadas | 🟢 Concluído |
| 08 | Adicionar categoria e pasta Geral | 🟢 Concluído |
| 09 | Corrigir classificação dos arquivos ISO | 🟢 Concluído |
| 10 | Corrigir nome provisório `.bin` | 🟢 Concluído |
| 11 | Revisar alinhamentos e dimensões | 🟢 Concluído |
| 12 | Comparar individualmente as telas com o IDM | 🟢 Concluído |
| 13 | Identificar capacidade de retomada durante o download | 🟢 Concluído |
| 14 | Simplificar informação de capacidade de continuar | 🟢 Concluído |
| 15 | Diferenciar Pausar de Cancelar | 🟢 Concluído |
| 16 | Adicionar confirmação de cancelamento | 🟢 Concluído |
| 17 | Testar instalação e desinstalação | 🟢 Concluído |
| 18 | Aplicar marca FlowDM e testar compatibilidade | 🟠 Em andamento |

## Observações importantes

- Os itens 15 e 16 devem ser tratados em conjunto, porque envolvem a diferença entre pausar, cancelar e evitar perda acidental do download.
- Os itens 13 e 14 também devem ser tratados em conjunto: primeiro detectar corretamente se o servidor permite retomada e depois apresentar essa informação de forma simples ao usuário.
- Os itens 01 e 02 formam uma etapa separada. Antes de implementar, avaliar privacidade, necessidade de serviço ou base externa para identificar o país pelo IP, comportamento sem internet e o que mostrar quando a localização não puder ser identificada.
- O item 12 é uma comparação visual e funcional com o IDM, tela por tela. Ele não deve travar as correções funcionais anteriores.
- O item 18 inclui aplicar a marca FlowDM na interface, instalador, atalhos, extensão, ajuda, idiomas e pacotes da 0.1.3, preservando identificadores internos necessários para compatibilidade e os dados de quem já usa a 0.1.2.
- O item 17 foi validado por André na VM, com instalação e desinstalação concluídas. O item 18 ainda inclui testar a atualização real sobre uma instalação 0.1.2 e conferir histórico, filas, configurações, torrents e navegador.
- A 0.1.3 será publicada como prévia experimental a pedido do mantenedor. A 0.1.2 continua identificada como a versão anterior; a versão estável 1.0 ainda não está disponível.

- Item 18: marca FlowDM aplicada, revisão automatizada concluída (217 testes aprovados, 2 ignorados, nenhuma falha) e prévia experimental preparada para publicação. A atualização real por cima da 0.1.2 não foi testada porque a VM foi removida; por isso o item permanece em andamento. Os catálogos têm 465 chaves compatíveis; alguns textos novos usam inglês como fallback e precisam de revisão linguística.

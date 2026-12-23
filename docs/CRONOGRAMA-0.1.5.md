# FlowDM 0.1.5 — cronograma

**Objetivo:** aperfeiçoar as extensões para Brave, Chrome e Edge, a captura automática, o Native Messaging e a compatibilidade entre navegadores.

| Nº | Ajuste | Situação |
|---:|---|---|
| 01 | Revisar o funcionamento atual da extensão, do host nativo e do registro em Brave, Chrome e Edge, registrando o que já funciona e o que está quebrado | 🟢 Concluído |
| 02 | Corrigir o registro do host nativo por navegador, incluindo manifestos, chaves de registro e o erro “Specified native messaging host not found” no Brave | 🟢 Concluído |
| 03 | Validar no Brave a captura de download com confirmação no FlowDM e o retorno do controle ao navegador em caso de falha | 🟢 Concluído |
| 04 | Validar o mesmo fluxo de captura e confirmação no Chrome | 🟢 Concluído |
| 05 | Validar o mesmo fluxo de captura e confirmação no Edge | 🟢 Concluído |
| 06 | Revisar as regras de captura automática, incluindo tamanhos mínimos, extensões de arquivo, exceções por site e opção de desligar | 🟢 Concluído |
| 07 | Revisar a janela de confirmação, o cancelamento devolvendo o download ao navegador e o comportamento quando o FlowDM está fechado | 🟢 Concluído |
| 08 | Revisar a preparação opcional por navegador no instalador, o carregamento e a atualização da extensão e as instruções na ajuda | 🟢 Concluído |
| 09 | Revisar segurança e privacidade da integração, incluindo origens aceitas e validação das mensagens entre extensão e programa | 🟢 Concluído |
| 10 | Fazer uma rodada de regressão com testes por navegador e roteiro manual em máquina virtual, registrando os resultados da versão 0.1.5 | 🟢 Concluído |
| 11 | Preparar notas, textos finais, pacote, tag e publicar a 0.1.5 no mesmo padrão da 0.1.4 | 🟢 Concluído |

**Nota do item 08:** a extensão continua sendo carregada manualmente e sem compactação. Não há instalação automática oficial adequada antes da publicação nas lojas; não reproduzir mecanismos não identificados de terceiros.

## Regras de trabalho

- Trabalhar em um item delimitado por vez e fazer diagnóstico antes de implementar.
- Rodar os testes do item e parar para aprovação ou teste manual antes de avançar ao próximo.
- Criar um commit local para cada item fechado.
- Fazer push e publicação somente com autorização explícita do André.
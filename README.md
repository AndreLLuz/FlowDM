<div align="center">

# FlowDM — gerenciador de downloads

Até a versão 0.1.2, o programa foi distribuído como FluxoDM. A versão mais recente do código é a prévia experimental 0.2.3, em preparação para publicação. O FlowDM é gratuito, de código aberto sob licença MIT e ainda sem assinatura digital. A 0.2.2 permanece a última versão pública até a publicação da 0.2.3.

**Disponibilidade atual:** Windows 10 e 11 (x64). Versões para Linux e macOS fazem parte dos planos futuros; ainda não estão disponíveis e não há prazo anunciado.

O FlowDM oferece downloads HTTP/HTTPS segmentados, pausa e retomada, filas, agendamento e Torrent/Magnet.

![Windows 10 e 11](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6?logo=windows)
![Rust](https://img.shields.io/badge/feito%20em-Rust-orange?logo=rust)
![Estado experimental](https://img.shields.io/badge/estado-experimental-orange)
![39 idiomas](assets/badge-idiomas.svg)

[Release FlowDM 0.2.3 (em preparação)](https://github.com/AndreLLuz/FlowDM/releases/tag/v0.2.3) · [Notas da versão 0.2.3](docs/release-v0.2.3.md) · [Relatar um problema](https://github.com/AndreLLuz/FluxoDM/issues)

</div>


<h2 align="center">🤖 Equipe de desenvolvimento</h2>

<p align="center">O FlowDM é desenvolvido por <strong>André Luz</strong>, com a colaboração de quatro assistentes de IA:</p>

<div align="center">

![ChatGPT](https://img.shields.io/badge/ChatGPT-OpenAI-10A37F?logo=openai&logoColor=white)
![Claude](https://img.shields.io/badge/Claude-Anthropic-D97757?logo=anthropic&logoColor=white)
![OpenCode](https://img.shields.io/badge/OpenCode-DeepSeek%20V4.1%20Flash%20%7C%20Free-4B6BFB)
![Muse](https://img.shields.io/badge/Muse-Meta-0866FF?logo=meta&logoColor=white)

**Quatro IAs, um desenvolvedor e nenhuma cota infinita.** 😂

*A cota acaba. O desenvolvimento continua.*

</div>

Cada ferramenta ajuda em partes diferentes do trabalho — planejamento, programação, investigação, testes e documentação. O OpenCode utiliza atualmente o modelo **DeepSeek V4.1 Flash (gratuito)**; esse modelo pode mudar conforme a disponibilidade.

O revezamento é simples: quando uma cota termina, outra IA entra em campo. O responsável pelo projeto continua sendo André, que orienta as decisões, revisa as alterações e valida os resultados.

> Desenvolvido com Rust, colaboração entre IAs e uma quantidade considerável de paciência para esperar a renovação das cotas.


---

## Versão 0.2.3 — prévia experimental em preparação

A 0.2.3 organiza internamente o código do FlowDM em 14 itens de refatoração, preservando o comportamento do programa. Inclui também a correção dos botões duplicados “Ocultar aba” e do empacotamento da integração Firefox, cuja pasta de extensão faltava no instalador da 0.2.2 pública.

**Situação atual das extensões:** Chrome (também utilizada no Brave) 0.2.2 publicada e aprovada; Edge 0.1.9 publicada e 0.2.0 em análise; Firefox e Opera 0.2.2 aguardando análise. A 0.2.3 das extensões será enviada a cada loja conforme a situação dela, sem prazo de aprovação anunciado.

Consulte as [notas da versão 0.2.3](docs/release-v0.2.3.md).

## Versão 0.2.2 — histórico de prévia experimental

A 0.2.2 reúne quatro mudanças principais: captura antecipada de downloads no Firefox, inclusive `.7z`; Magnet “Ler e iniciar”, com seleção dos arquivos antes de iniciar; captura de um endereço HTTP renovado e retomada do parcial somente após validar que os dados pertencem à mesma versão; e correção do flash de 99,99% ao excluir um torrent.

A versão também atualiza About e ajuda e valida os 39 catálogos de idiomas. A suíte automatizada passou com 512 testes Cargo; passaram também os testes da extensão, do host Firefox e do helper/instalador. A atualização por cima da 0.2.1 foi aprovada na máquina virtual, com histórico e downloads pausados preservados.

**Situação das extensões na época:** Chrome 0.2.1 publicada; 0.2.2 a enviar. Edge 0.1.9 publicada; 0.2.0 em análise. Firefox 0.2.2 em análise. Opera 0.2.2 em análise.

Consulte as [notas da versão 0.2.2](docs/release-v0.2.2.md).

## Versão 0.2.1 — histórico de prévia experimental

Esta prévia experimental foi substituída publicamente pela 0.2.2. A 0.2.1 atualiza a captura segura de links do Google Drive, o retorno à janela já aberta e a apresentação do progresso e da conclusão da atualização. As teclas especiais para impedir a captura podem ser configuradas. A opção de forçar a captura permanece disponível, mas não foi confirmada nos testes do Chrome e Edge; o IDM apresentou o mesmo resultado.

As opções implementadas nas abas Salvar, Downloads, Conexão e Sons permanecem disponíveis. Controles ainda sem suporte nas abas Proxy/Socks, Sites e Usuários e Dial Up/VPN aparecem desativados com aviso. A versão 0.2.0 da extensão está publicada na Chrome Web Store (Chrome e Brave). Na Microsoft Edge Add-ons (Edge), a versão 0.1.9 está publicada e a 0.2.0 está em análise. O pacote da extensão 0.2.1 foi preparado, mas ainda não foi enviado às lojas.

Consulte as [notas da versão 0.2.1](docs/release-v0.2.1.md).

## Versão 0.2.0 — histórico de prévia experimental

A 0.2.0 introduziu o encerramento ordenado do FlowDM pelo instalador e desinstalador, progresso visível ao baixar uma atualização automática e preparação da integração de navegador sem oferta pelo Registro. O instalador abre a loja oficial do navegador marcado somente quando a extensão ainda não está instalada. Esta versão permanece no histórico.

A regressão automatizada passou com 442 testes aprovados e nenhuma falha. Os testes da extensão, do helper/instalador e dos catálogos de idiomas também passaram. O pacote portátil e o instalador estão disponíveis nesta prévia; as ZIPs da extensão 0.2.0 estão preparadas para envio às lojas. As versões atualmente publicadas nas lojas são 0.1.7 na Chrome Web Store e 0.1.8 na Microsoft Edge Add-ons. Firefox e Opera ainda não têm suporte.

Windows 10 e 11 (x64). Prévia experimental; Linux e macOS são planos futuros.

## Versão 0.1.9 — prévia experimental publicada

A 0.1.9 inclui inicialização opcional com o Windows, árvore de arquivos Torrent com seleção parcial e progresso por arquivo, configuração de integração do navegador renovável, captura opcional de links copiados, melhorias na janela de Colunas e na janela de progresso, além de correções de estabilidade. A prioridade por arquivo Torrent não está incluída: o librqbit 9.1.0 não oferece API pública para ajustá-la.

A extensão oficial está publicada na Chrome Web Store para Chrome e Brave e na Microsoft Edge Add-ons para Edge. Firefox e Opera ainda não têm suporte. A suíte automatizada completa passou com 441 testes aprovados e nenhuma falha; os testes da extensão, do helper/instalador e dos catálogos de idiomas também passaram. A atualização automática da 0.1.8 para a 0.1.9 foi validada em máquina virtual.

Windows 10 e 11 (x64). Prévia experimental sem assinatura digital; Linux e macOS são planos futuros.

## Versão 0.1.8 - prévia experimental

A 0.1.8 reúne melhorias de Torrent/Magnet: buscas de metadados limitadas, abertura fria coordenada, limitador global aplicado desde o início, teto agregado de peers e passkeys de trackers ocultas na interface. Inclui WEBP nos tipos padrão, consulta automática de atualizações ao iniciar, integração de instalação da extensão da Chrome Web Store e seleção múltipla com ações em lote. Downloads concluídos mostram “Completo” e a lista Conteúdo da janela Torrent mantém o texto legível nos temas claro e escuro.

A extensão oficial, para Brave, Chrome e Edge, foi enviada para análise na Chrome Web Store e na Microsoft Edge Add-ons e ficará disponível nas lojas assim que Google e Microsoft aprovarem. Enquanto isso, o carregamento manual sem compactação continua funcionando. Firefox e Opera ainda não têm suporte. A suíte automatizada completa passou com 417 testes aprovados e nenhuma falha. Em máquina virtual, a instalação da 0.1.8 por cima da 0.1.7 foi aprovada, preservando uma tarefa pausada e confirmando as opções de atualização no instalador e em Opções.

Windows 10 e 11 (x64). Prévia experimental sem assinatura digital; Linux e macOS são planos futuros.

## Versão 0.1.7 — histórico (prévia experimental)

A 0.1.7 reúne melhorias de compatibilidade, desempenho e segurança: velocidade de torrent mais estável, remoção segura dos arquivos listados pelo torrent, janelas Torrent e Colunas aprimoradas, limitador redesenhado, tema escuro sem flash branco, menor uso de CPU em repouso e catálogos de idiomas completos. A suíte automatizada passou com 404 testes aprovados e nenhuma falha. Consulte as [notas da versão](docs/release-v0.1.7.md).

Windows 10 e 11 (x64). Prévia experimental sem assinatura digital; Linux e macOS são planos futuros.

## Versão 0.1.6 — histórico (prévia experimental)

A 0.1.6 aperfeiçoou Torrent/Magnet com janela própria, seleção de arquivos, pausa e retomada após reabrir o FlowDM, integração com filas e limitador global de velocidade, além de melhorias de estabilidade e privacidade. A suíte automatizada passou com 403 testes aprovados, sem falhas nem ignorados. A atualização da 0.1.5 para a 0.1.6 foi aprovada na VM, preservando uma tarefa pausada e atualizando a extensão.

Entre as limitações conhecidas estavam ajustes visuais finos no tema escuro e o fato de que remover uma tarefa Torrent da lista não apaga os arquivos baixados. Consulte as [notas da versão 0.1.6](docs/release-v0.1.6.md).

Windows 10 e 11 (x64). Prévia experimental sem assinatura digital; Linux e macOS são planos futuros.

## Versão 0.1.5 — histórico (prévia experimental)

A 0.1.5 aperfeiçoa a integração com Brave, Chrome e Microsoft Edge, com captura automática configurável, tamanho mínimo e regras e exceções compartilhadas. A segurança das mensagens entre a extensão e o FlowDM foi reforçada. A extensão continua sendo carregada manualmente e sem compactação; Firefox e Opera não são suportados nesta edição. A suíte automatizada passou com 376 testes aprovados, 0 falhas e 2 ignorados de fixtures locais de Torrent. Os testes manuais de captura e cancelamento foram aprovados nos três navegadores; o cold start e o tamanho mínimo também foram verificados no Brave. A instalação da 0.1.5 por cima da 0.1.4 foi validada em máquina virtual, preservando uma tarefa pausada.

Windows 10 e 11 (x64). Prévia experimental sem assinatura digital; Linux e macOS são planos futuros.

## Versão 0.1.4 — histórico (prévia experimental)

A versão 0.1.4 revisa o motor HTTP/HTTPS, com conexões configuráveis, limites de velocidade, pausa e retomada verificadas, retry limitado, filas com limites simultâneos e cota de volume com pausa e retomada automáticas. A suíte completa passou (338 aprovados, 2 ignorados de fixtures de Torrent). A instalação por cima da 0.1.3 foi verificada em máquina virtual com uma tarefa pausada preservada. Consulte as [notas da versão](docs/release-v0.1.4.md).

Windows 10 e 11 (x64). Prévia experimental sem assinatura digital; Linux e macOS são planos futuros.

## Versão 0.1.3 — histórico (prévia experimental)

A prévia experimental FlowDM 0.1.3 traz marca atualizada na interface, instalador, atalhos, extensão e ajuda; novas opções de fila e contexto; controles de pausa/cancelamento; recuperação de downloads; informações de servidor; e melhorias na janela de progresso. O instalador mantém o caminho por usuário em `%LOCALAPPDATA%\Programs\FluxoDM` e inclui o runtime oficial do Visual C++ quando necessário.

Instalação limpa e desinstalação foram verificadas em uma máquina virtual. O teste de atualização do instalador sobre a 0.1.2 foi adiado para mais perto da versão estável 1.0 e não bloqueia esta prévia. Os testes automatizados locais passaram (217 aprovados, 2 ignorados). Alguns textos novos usam fallback em inglês e ainda precisam de revisão linguística. Consulte as [notas da versão](docs/release-v0.1.3.md) e o [cronograma 0.1.3](docs/CRONOGRAMA-0.1.3.md).

O suporte é Windows 10 e 11 (x64). Linux e macOS são planos futuros, sem prazo anunciado. Esta é uma versão experimental, não a versão estável 1.0.

## Versão 0.1.2 — histórico (experimental)

A versão anterior foi o **FluxoDM 0.1.2**, com instalador e versão portátil para Windows x64 ainda disponíveis na [página da release](https://github.com/AndreLLuz/FluxoDM/releases/tag/v0.1.2). Na época, a prévia experimental sucessora era o **FlowDM 0.1.3**. O foco desta versão é a integração com o **Brave** por extensão Manifest V3 e Native Messaging, com confirmação dos downloads no programa e retorno do controle ao navegador em caso de falha. O instalador oferece preparação opcional apenas para o Brave; a extensão precisa ser carregada manualmente pelo usuário. Chrome e Edge continuam com histórico experimental, **sem certificação E2E nesta versão**.

A versão permanece experimental e sem assinatura digital. Windows 10, outros computadores e múltiplos monitores não foram testados nesta rodada. Não desative o Microsoft Defender ou o SmartScreen para executá-la.

**Atenção:** as seções de versões 0.0.x e 0.1.1 abaixo registram o histórico e podem descrever procedimentos antigos que **não devem ser usados para instalar a 0.1.2**. Para a 0.1.2, siga o `LEIA-ME.txt` do pacote. Consulte as [notas da 0.1.2](docs/release-v0.1.2.md).

## Recursos

- **HTTP/HTTPS:** downloads segmentados, pausa e retomada; opções de até 32 conexões por arquivo, conforme o tamanho do arquivo e o suporte seguro do servidor.
- **Magnet/Torrent:** tarefas BitTorrent em janela própria.
- **Filas e agendamento:** organize tarefas e programe horários locais.
- **Extensão para navegador:** integração com Brave, Chrome, Edge, Opera e Firefox, com captura automática configurável e regras/exceções compartilhadas. Situação atual: Chrome (também utilizada no Brave) 0.2.2 publicada e aprovada; Edge 0.1.9 publicada e 0.2.0 em análise; Firefox e Opera 0.2.2 aguardando análise. A 0.2.3 das extensões será enviada a cada loja conforme a situação dela.
- **Idiomas:** 39 catálogos validados, com 677 chaves cada.

## Prévia visual da versão 0.1.1

| Janela principal e ícones | Adicionar download HTTP/HTTPS |
|---|---|
| ![Janela principal do FlowDM 0.1.1 com barra de ferramentas e categorias](docs/images/showcase-v011/pt-BR-main.png) | ![Janela de inclusão de download com categoria, fila e conexões](docs/images/showcase-v011/pt-BR-add.png) |

| Torrent / Magnet | Filas e agendamento |
|---|---|
| ![Janela de tarefas Torrent e Magnet](docs/images/showcase-v011/pt-BR-magnet.png) | ![Gerenciador de filas, categorias e agendamento](docs/images/showcase-v011/pt-BR-schedule.png) |

## Código e compilação

Esta árvore contém a prévia experimental **0.2.3**, em preparação para publicação. Consulte [as notas da versão](docs/release-v0.2.3.md) e mantenha as [notas da versão 0.2.2](docs/release-v0.2.2.md) e anteriores no histórico.

## Executar

O executável principal compilado é `fluxodm.exe` (não exige instalador ou privilégios de administrador). Para compilar no Windows:

```powershell
cargo build --release --locked
```

O resultado padrão estará em `target\release\fluxodm.exe`. Os executáveis não são versionados no Git. Esta versão é um protótipo funcional **experimental**, não uma edição de produção.

## Idiomas — versão 0.1.1

39 idiomas ativos, com catálogos offline de 403 chaves cada. Árabe, persa e hebraico mantêm a leitura RTL dos caracteres sem espelhar o aplicativo. Português (Portugal) e Português (Brasil) possuem catálogos distintos. Consulte os relatórios de cobertura e revisão visual em docs/i18n-v011-status.md e docs/i18n-v011-visual-review.md. A revisão linguística humana e a verificação em todas as configurações ainda são pendentes.

## Ajuda offline — versão 0.1.1

O menu **Ajuda** contém Índice da ajuda, Tutoriais, Agendar filas, Ajuda sobre Torrent e Magnet, Dica do dia, Site do FlowDM, Entrar em contato, Verificar atualizações, Sobre o FlowDM e Indique a um amigo. O **manual nativo Win32** apresenta um índice navegável de 19 capítulos, conteúdo original em português e inglês, e um botão **Imprimir** que abre a edição HTML offline no navegador padrão (use Ctrl+P). As opções de link vão ao repositório/Issues/Releases no GitHub; a verificação de atualizações é **somente manual**, sem download ou instalação automática. A opção Indique a um amigo copia o endereço do projeto após um clique do usuário.

Os capítulos ficam em `help/pt-BR/manual.txt` e `help/en-US/manual.txt`; o programa inclui esses textos no próprio executável. Para impressão e leitura no navegador, a pasta **help** deve acompanhar o `.exe`; o projeto gera os arquivos HTML sem internet nem compilador CHM usando `node scripts/build-help-v011.cjs`. Para gerar e copiar na build: `node scripts/build-help-v011.cjs --release-dir target\help-v011\release` após compilar o executável. Os arquivos CHM proprietários do IDM não são necessários e não são distribuídos. Veja `docs/help-v011.md`.

## Atualização 0.1.1 — até 20 conexões e ajuda ajustada

O FlowDM agora permite configurar **qualquer quantidade de 1 a 20 conexões HTTP/HTTPS reais por arquivo**, mantendo 8 como padrão. O valor é definido em **Opções avançadas** (para novos downloads) ou na janela **Adicionar download** (para um arquivo individual). O motor utiliza apenas a quantidade que o tamanho do arquivo e o servidor permitem: para transferências pequenas, servidores sem `Range` confiável, sem ETag forte ou com outras restrições, pode operar com menos conexões, até uma única conexão. Retomadas preservam a divisão previamente validada. As 20 linhas de detalhes refletem atividades efetivas, sem simular segmentos adicionais.

O histórico `downloads-v1.dat` conserva o nome, mas usa **formato interno v3**, com compatibilidade de leitura dos registros v1 e v2 (que possuíam oito slots); os arquivos `.fluxresume` recuperáveis também aceitam até 20 segmentos. Não há sobrescrita de parciais desconhecidos. O menu Ajuda e o manual offline foram ajustados para acompanhar a nova configuração.

**Segurança:** HTTP não criptografa o tráfego; prefira HTTPS. O FlowDM utiliza WinHTTP com verificação TLS/certificados do Windows nas conexões HTTPS, sem desabilitar validação. HTTPS protege o transporte, mas não comprova que um arquivo baixado seja seguro: mantenha as proteções do Windows e só use fontes confiáveis.

## Downloads HTTP/HTTPS

1. Use **Adicionar** ou **Ctrl+N**.
2. Informe uma URL HTTP/HTTPS direta e selecione um caminho absoluto de arquivo em pasta existente.
3. O nome é sugerido a partir da parte final da URL, inclusive com decodificação de caracteres percent-encoded, desde que seja seguro para Windows; pode ser editado manualmente.
4. Inicie o download. A janela acompanha bytes recebidos, velocidade, estado e progresso real por conexão quando houver segmentação.
5. Pausa, continuação, cancelamento e limite de velocidade são operacionais. O arquivo temporário `.part` é preservado quando aplicável.

**Novidade 0.0.4:** arquivos HTTP/HTTPS elegíveis são transferidos com **até 8 conexões simultâneas por arquivo**, usando solicitações `Range` de bytes disjuntos; a janela exibe o progresso individual real de cada conexão. O servidor precisa responder ao teste com `206`, `Content-Range` exato, tamanho conhecido, codificação identidade e ETag forte. Se ignorar `Range` e responder `200`, o FlowDM consome essa mesma resposta em uma conexão, sem download duplicado.

A retomada HTTP depende de comprimento conhecido e de ETag forte. O cliente valida `Range`, `Content-Range` e os identificadores recebidos, recusando dados divergentes. A pausa preserva os offsets de cada segmento, permitindo **continuar após fechar e abrir novamente o FlowDM**, sem repetir as partes já gravadas e validadas. Não sobrescreve arquivo de destino nem `.part` preexistentes.

**Limitações HTTP (atualizadas em 0.1.1):** até 20 conexões reais configuráveis por novo arquivo; o servidor e o tamanho do arquivo podem permitir menos conexões. Redirecionamentos 3xx desabilitados; sem cookies, cabeçalhos de autenticação ou detecção de nomes via `Content-Disposition`. URLs sem nome útil exigem caminho manual. Servidores sem suporte seguro a segmentos operam em conexão única.

## Histórico e recuperação entre execuções — novidade 0.0.5

O FlowDM agora salva a lista de downloads HTTP/HTTPS da cópia independente em:

`%LOCALAPPDATA%\FluxoDM-Chat\downloads-v1.dat`

Para retomar um download interrompido, clique em **Pausar** e aguarde a operação terminar, ou **feche o FlowDM normalmente**, aguardando o encerramento das transferências. Ao reabrir, os downloads anteriores aparecem na lista. Selecione o arquivo e clique em **Continuar**. O download não começa sozinho. Os registros de downloads já concluídos e de tarefas ainda não iniciadas também são preservados.

Para downloads com ETag forte e tamanho conhecido, o programa salva um pequeno arquivo `.fluxresume` junto do `.part`. Ele contém os offsets e as validações necessários para reconstruir até vinte faixas sem rebaixar a verificação HTTP. Antes de retomar, o programa confere o tamanho, a data de modificação e o **SHA-256 de todos os bytes já recebidos**. Os metadados locais também têm checksum, e a gravação do histórico utiliza substituição atômica.

**Limitações importantes:** a recuperação é garantida somente quando o encerramento normal ou a pausa terminaram e os metadados foram gravados corretamente. Quedas de energia, encerramento forçado e falhas antes de salvar o checkpoint podem deixar um `.part` sem estado recuperável. O programa **não tenta adivinhar os segmentos**, nem sobrescreve arquivos existentes para forçar uma retomada. Servidores sem ETag forte e tamanho conhecido podem baixar normalmente, mas não permitem continuar um parcial depois de reiniciar. Mover ou modificar o `.part`/`.fluxresume` manualmente impede a recuperação. As URLs de download são armazenadas localmente em texto legível (inclusive parâmetros da URL), sem envio de telemetria.

Se o histórico estiver danificado, o FlowDM avisa e **bloqueia a sobrescrita do arquivo antigo**. Uma segunda instância usando o mesmo histórico também é impedida, para evitar gravações concorrentes.

## Filas, categorias e agendamento — novidade 0.0.6

O botão **Agendar** abre agora um gerenciador funcional de filas. A fila **Principal** e a fila **Sincronização** vêm configuradas; é possível criar filas adicionais (até oito), renomeá-las e excluí-las, mantendo a Principal. Cada fila tem **ordem de prioridade** e **limite de downloads simultâneos**, além de existir um **limite global** configurável de 1 a 16 downloads HTTP/HTTPS simultâneos. Os botões **Iniciar fila** e **Parar fila** da barra atuam na **fila padrão**; os botões da janela Agendar controlam a fila selecionada.

Para organizar: em **Adicionar**, selecione a fila na caixa ao lado de Categoria e use **Baixar mais tarde**. Na janela Agendar, selecione uma fila e use **Mover download selecionado da lista principal para esta fila**. As opções **Subir/Descer** alteram a prioridade das tarefas da fila; são iniciadas primeiro as tarefas no topo, respeitando os limites. Downloads já em execução não podem ser movidos. **Parar fila** pausa as transferências e devolve à fila as que foram interrompidas por esse comando. **Iniciar fila** inicia as tarefas ainda pendentes e permite continuar tarefas pausadas; tarefas com erro não são reiniciadas automaticamente. Downloads iniciados manualmente também respeitam os limites simultâneos.

A categoria pode ser **sugerida automaticamente pela extensão** do nome do arquivo obtido da URL (compactados, documentos, música, programas, vídeo, torrents). No primeiro uso, o FlowDM **cria dentro da pasta Downloads do usuário** as subpastas **Compactados**, **Documentos**, **Música**, **Programas**, **Vídeos** e **Torrents**, se ainda não existirem. Cada categoria usa sua subpasta para sugerir o destino de novos arquivos. Exemplos: `.zip` e `.rar` em Compactados, `.pdf` em Documentos, `.mp3` em Música, `.exe` e `.iso` em Programas, `.mp4` em Vídeos. A janela Agendar permite escolher **uma pasta existente por categoria** para substituir o padrão; pastas personalizadas não são alteradas automaticamente. Destinos editados manualmente nunca são mudados pelo classificador, e arquivos antigos não são movidos.

**Exclusão da lista:** o primeiro botão **Excluir** pede confirmação com **Sim/Não**, com **Não** como opção padrão. Ele remove o registro da lista, mas **não apaga o arquivo do disco**. Se a transferência estiver em andamento, primeiro solicita o cancelamento e preserva o parcial; a remoção definitiva da lista pode ser repetida quando o worker parar. O segundo botão **Concluídos** remove da lista todos os downloads já concluídos, também **sem apagar os arquivos baixados**. A opção de remover os arquivos físicos do disco, mostrada na referência do IDM, **não foi habilitada** nesta versão por segurança.

O agendador permite definir **horário de início, horário de parada e dias da semana por fila**, com relógio local do Windows no formato **HH:MM**. Agendamentos atravessando a meia-noite (ex.: segunda 23:00 até terça 07:30) utilizam o dia do início para determinar a parada. O FlowDM **precisa permanecer aberto**; horários perdidos com o programa fechado não são executados retroativamente. A opção **Iniciar esta fila automaticamente ao abrir** é opt-in, desativada por padrão. Fora dela, o programa não inicia automaticamente downloads restaurados após ser reaberto.

As configurações e atribuições de filas, prioridades, agendas e pastas são salvas em `%LOCALAPPDATA%\FluxoDM-Chat\queues-v1.dat`, independentemente do catálogo de downloads `downloads-v1.dat`. As gravações usam checksum SHA-256 e substituição atômica. Um arquivo de filas corrompido é preservado: o programa avisa e bloqueia a sobrescrita automática, em vez de apagar os dados. Após migração da 0.0.5, downloads históricos sem atribuição explícita são organizados na fila padrão.

**Limites da 0.0.6, preservados:** o agendamento é local e exige o FlowDM aberto, sem serviço Windows em segundo plano, sem execução retroativa de horários perdidos e sem reinício automático de downloads que apresentaram erro. As filas continuam funcionando exclusivamente com HTTP/HTTPS; na 0.0.9 os torrents aparecem na lista principal, mas mantêm sessões e comandos independentes do agendador HTTP. Os limites de simultaneidade se aplicam a **arquivos**, cada arquivo podendo utilizar até oito conexões HTTP/HTTPS independentes. Desde a 0.1.1, o número de conexões por arquivo é configurável de 1 a 20.

## Torrent / Magnet (experimental)

**Novidade 0.0.9:** o botão **Magnet** abre a janela de tarefas BitTorrent. Informe um link `magnet:?` ou o caminho absoluto de um arquivo `.torrent` local (até 16 MiB). Escolha uma **nova subpasta vazia** para cada tarefa, clique em **Ler metadados**, selecione os arquivos e clique em **Iniciar selecionados**. Para adicionar outro torrent simultaneamente, clique em **Nova tarefa** e repita. Cada tarefa aparece na **lista principal**, com progresso, velocidade, status, categoria Torrents e controles de iniciar/pausar/continuar; o botão de progresso abre seus detalhes.

Cada torrent possui sua própria sessão `librqbit`, com seleção de arquivos e limites de download e upload independentes. As transferências compartilham peças com peers durante o download e interrompem o envio ao concluir. Os torrents **não consomem vagas das filas HTTP** nem são iniciados pelo agendador HTTP. Os botões de exclusão removem o registro da lista, após confirmar, **sem apagar os arquivos baixados**, e os concluídos podem ser removidos da lista.

A versão 0.0.9 salva automaticamente os registros em `%LOCALAPPDATA%\FluxoDM-Chat\torrents-v1.dat` com checksum SHA-256 e substituição atômica, separadamente do histórico HTTP. Ao reabrir o programa, as tarefas anteriores são restauradas **sem downloads automáticos**; use **Continuar** na tarefa desejada. Uma retomada em pasta já existente só é permitida quando o diretório contém o marcador `.fluxodm-torrent-v009`, vinculado à origem e (no caso de `.torrent`) ao conteúdo dos metadados. O programa valida o marcador, rejeita links simbólicos/reparse points na árvore e o `librqbit` revalida as peças existentes antes de completar a transferência. Se a origem ou a pasta tiverem sido alteradas, a retomada é bloqueada para não sobrescrever conteúdo desconhecido.

**Limitações reais:** integração experimental; torrent/magnet exige peers, rastreadores e conectividade, e a obtenção de metadados pode não funcionar em redes restritivas. O estado de sessão é restaurado, mas a verificação das peças exige acesso à origem; não há retomada transparente de downloads interrompidos à força sem checkpoint seguro. Até 100 tarefas torrent podem ser cadastradas por sessão da interface (o histórico validado limita 200 registros); o agendamento e a prioridade automáticos continuam aplicados apenas aos arquivos HTTP/HTTPS. Testes locais de dois torrents simultâneos, pausa/fechamento, restauração, retomada e SHA-256 estão em `docs/testes/v0.0.9.md` e na fixture `src/bin/fluxodm-torrent-fixture.rs`.

## Interface

Temas claro/escuro; barra superior e categorias com ícones aprovados, criados para o FlowDM; painel de categorias; três abas de progresso; janelas compactas; linhas indicativas 1–20; janela de torrents com seleção múltipla de arquivos. O agendador gerencia filas, prioridades, categorias e horários de forma funcional. A integração com navegadores da 0.0.7–0.0.8 foi validada em perfis isolados; a observação opcional de downloads e a descoberta manual de mídia direta funcionam, mas a interceptação/substituição automática de transferências continua fora do escopo.

**Ícone do programa:** o logotipo 3D enviado pelo usuário foi convertido para `assets/fluxodm.ico` (16, 24, 32, 48, 64, 128 e 256 px) e incorporado ao executável pelo `build.rs` com o compilador de recursos do Windows SDK. Foi visualmente conferido no Windows, na barra de título e na barra de tarefas.

## Verificação

```powershell
cargo fmt --check
cargo test --locked --offline
cargo build --release --locked --offline
```

Os testes HTTP e de recuperação executam em loopback automaticamente, incluindo montagem exata do arquivo, pausa/retomada por segmento, reabertura real do parcial, ETag divergente, proteção de destino e detecção de corrupção dos metadados. Os testes integrados da 0.0.6 foram aprovados com três arquivos HTTP reais, prioridade reordenada, limite de um download simultâneo, SHA-256 idêntico, persistência após reinicialização e início/parada agendados em relógio real. Foram usados perfis temporários isolados: `docs/testes/check-queue-integration-v006.ps1` e `docs/testes/check-scheduler-v006.ps1`, além dos testes de exclusão e criação de pastas. O teste `local_torrent_and_magnet` permanece ignorado no comando padrão: exige iniciar a fixture loopback e indicar `FLUXODM_FIXTURE_ROOT`. Ver `docs/testes/v0.0.6.md` e os testes de recuperação anteriores em `docs/testes/v0.0.5.md`.

## Segurança e distribuição

O código desta versão mantém duas dependências transitivas com alertas conhecidos: `chrono 0.4.46` (RUSTSEC-2026-0543, manutenção descontinuada) e `ringbuf 0.4.8` (RUSTSEC-2026-0293, segurança de memória em condições específicas). Ver detalhes e riscos em `docs/testes/v0.0.3.md`. **Não considerar a auditoria encerrada nem o binário livre de vulnerabilidades.**

Não há instalação silenciosa, registro automático de links magnet, associação de protocolo, telemetria nem alterações de configuração de segurança do Windows. A extensão da 0.0.7 existe no repositório, mas NÃO é instalada automaticamente nos perfis de uso pessoal. O Native Messaging foi registrado no HKCU dos três navegadores somente após autorização expressa do usuário.

## Organização

- `src/ui.rs`, `src/ui_queues.rs`, `src/ui_torrent.rs`, `src/win32.rs`: interface nativa Windows, filas/agendamento e painel Torrent.
- `src/category_icons.rs`, `src/toolbar_icons.rs`, `assets/toolbar/`: recursos gráficos próprios.
- `src/transport.rs`, `src/transport_segmented.rs`, `src/transport_persistence.rs`: transporte HTTP/HTTPS, segmentos simultâneos, metadados de retomada e arquivos parciais; módulos `*_tests.rs`: testes em servidor HTTP local.
- `src/ui_persistence.rs`: histórico local, recuperação de tarefas e proteção contra execução simultânea.
- `src/queues.rs`: modelo, serialização validada e agenda semanal das filas.
- `src/engine.rs`, `src/model.rs`: worker e estados.
- `src/torrent.rs`: worker BitTorrent, metadados, seleção e progresso.
- `src/bin/`: utilitário HTTP e fixture local torrent.
- `docs/`: comparações e relatórios de testes.

A **0.0.7** entrega a extensão e Native Messaging testados realmente em Brave/Chrome/Edge com download HTTP confirmado em perfis isolados. Após autorização expressa, as chaves **HKCU do host** foram registradas para os três navegadores; as extensões **não** foram instaladas em perfis pessoais. A próxima etapa proposta é a **0.0.8**: captura aprimorada de downloads e mídia não protegida, somente após confirmação do usuário. Os Releases públicos ficarão reservados até a versão 1.0.0, salvo nova autorização explícita. O motor BitTorrent experimental da 0.0.3 foi mantido sem alterações funcionais.


## Integração Brave, Chrome e Edge — novidade experimental 0.0.7

Esta etapa inclui `browser-extension/` (extensão Chromium **Manifest V3**) e `fluxodm-native-host.exe` (host Native Messaging compilado separadamente em Rust). É uma **integração manual opt-in**: carregar a extensão e configurar IDs permitidos são etapas explícitas. Os testes carregam a extensão apenas em perfis descartáveis; o registro HKCU foi executado separadamente, após autorização expressa, e pode ser desfeito pelo script de desregistro.

A extensão oferece **Baixar com FlowDM** no menu de contexto de links HTTP/HTTPS e um popup com teste de comunicação, envio opcional da URL da aba atual, ativar/desativar a integração e exceções de domínio (por exemplo `example.com, *.privado.net`). Não há interceptação automática de downloads, acesso a cookies, leitura de cabeçalhos privados nem suporte a HLS/DASH. O envio de uma página HTML como URL é permitido apenas quando o usuário escolhe a ação, não equivale a captura de arquivo.

### Compilar e preparar

No PowerShell, dentro da pasta do projeto:

```powershell
cargo fmt --check
cargo check --locked --offline
cargo test --locked --offline
cargo build --release --locked --offline --target-dir target\release-v007
node docs/testes/check-extension-v007.cjs
powershell -NoProfile -ExecutionPolicy Bypass -File docs/testes/check-native-v007.ps1
```

O executável principal fica em `target\release-v007\release\fluxodm.exe` e o host no mesmo diretório: `fluxodm-native-host.exe`. Não mova apenas um deles: o host localiza `fluxodm.exe` ao lado do próprio arquivo.

### Ativação OPCIONAL e somente com autorização explícita

1. Abra `brave://extensions`, `chrome://extensions` ou `edge://extensions` conforme o navegador instalado; ative modo desenvolvedor e escolha **Carregar sem compactação / Load unpacked**, apontando para `C:\Users\AndreLL\Documents\FluxoDM-Chat\browser-extension`. É o usuário quem decide carregar; nenhum teste faz isso no perfil habitual.
2. Copie o **ID exato de 32 letras** exibido para cada instalação. Os IDs podem variar entre Brave, Chrome e Edge; a lista de permissões nunca aceita curinga.
3. Sem mudar o Registro, gere o manifesto do host com seus IDs (substitua os exemplos pelos IDs reais):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\Prepare-NativeHost-v007.ps1 -ExtensionIds 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb'
```

4. **Somente após autorização específica do usuário para alterar HKCU**, execute a etapa de registro; sem `-Register` o script apenas informa os registros atuais:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\Register-NativeHost-v007.ps1 -Browsers Brave,Chrome,Edge
# APENAS com autorizacao:
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\Register-NativeHost-v007.ps1 -Browsers Brave,Chrome,Edge -Register
```

O registro usa apenas `HKCU\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\br.com.fluxodm.bridge`, `HKCU\Software\Google\Chrome\NativeMessagingHosts\br.com.fluxodm.bridge` e `HKCU\Software\Microsoft\Edge\NativeMessagingHosts\br.com.fluxodm.bridge`, conforme os navegadores selecionados. Há confirmação de cada alteração, que foi dispensada somente na operação expressamente autorizada de teste. Não modifica Defender, firewall, associações de arquivos, protocolo magnet nem inicialização automática.

5. Reinicie o navegador cujo host foi registrado e clique em **Testar conexão** no popup. Em um link HTTP/HTTPS, clique com o botão direito e selecione **Baixar com FlowDM**. A janela existente do FlowDM (se aberta) recebe o link; caso esteja fechado, o host inicia a aplicação. **Nenhum download começa sem o usuário confirmar a janela do FlowDM e escolher destino e fila**.
6. Para desregistrar, só com autorização expressa:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\Register-NativeHost-v007.ps1 -Browsers Brave,Chrome,Edge -Unregister
```

O desregistro só remove as chaves próprias quando elas apontam para o manifesto esperado; não desinstala o navegador ou remove outras extensões. Para remover a extensão, desative/remova na página de extensões do respectivo navegador. O manifesto `native-host.json` fica no diretório do binário compilado (ignorado pelo Git). O script de preparação **não registra nada**, e atualizar a lista de IDs requer executar a preparação com `-Force` conscientemente.

### Segurança e limites reais

O host recebe JSON delimitado por **comprimento little-endian de 4 bytes** em stdin/stdout, com limite de 64 KiB, protocolo versão 1, tipos `hello`/`download`, origens exatas permitidas e somente URLs HTTP/HTTPS (até 8 KiB, sem credenciais ou caracteres de controle). Não aceita caminho de saída, comandos, parâmetros arbitrários, conteúdos de páginas ou execução por terminal. Se o FlowDM já estiver aberto, usa mensagem Win32 para pedir a janela de confirmação; janela ocupada retorna erro sem sobrescrever a edição do usuário. O mecanismo não garante autenticação criptográfica de processos locais; portanto é destinado a uso pessoal em Windows confiável, ainda em avaliação.

Testes integrados em `docs/testes/check-native-v007.ps1` cobrem handshake binário, rejeição de esquemas inseguros, GUI com app aberto/fechado e recusa do diálogo ocupado. **Validação efetiva nos três navegadores concluída** em 14/12/2026 com Chrome instalado pelo usuário e host registrado no HKCU mediante autorização: `node docs/testes/check-browser-integration-v007.cjs` (BROWSER_E2E PASS), usando perfis separados de Brave, Chrome e Edge. O teste carregou a extensão real, confirmou handshake via popup, bloqueios, confirmação Win32 e baixou 1024 bytes HTTP reais por navegador, conferidos byte a byte. O ID de teste da extensão foi `pnbiigcecedndhbepnobijmgnkhifmag`, liberado no manifesto `target/release-v007/release/native-host.json` (gerado localmente, fora do Git). **A extensão não foi adicionada aos perfis normais do usuário**: para uso permanente, carregá-la manualmente e ajustar o manifesto se o ID diferir. Essas validações são de desenvolvimento, não uma auditoria de segurança ou distribuição pública.

## 0.0.8 — Observação de downloads e mídias diretas (opcional)

O popup da extensão Chromium passou a oferecer **Observar novos downloads de arquivos no navegador**, **Observar downloads de mídia no navegador** e **Procurar mídia nesta aba**. As duas opções de observação vêm **desmarcadas por padrão**. É necessário abrir o popup, escolher as opções e clicar em **Salvar opções**. Nenhuma opção intercepta ou cancela um download: o navegador continua baixando normalmente e o FlowDM mantém uma lista de até 35 links recentes para envio **quando o usuário clicar em Enviar ao FlowDM**. A abertura da janela nativa exige confirmação do usuário e escolha de destino, como na 0.0.7.

A busca manual por mídias usa `chrome.scripting.executeScript` com a permissão `activeTab`, concedida ao clicar no ícone da extensão. Ela examina apenas URLs de elementos HTML `video`, `audio`, `source` e links diretos identificáveis na aba ativa; não inspeciona requisições de rede, cookies, senhas, cabeçalhos de autenticação nem corpo da mídia. O resultado é filtrado para URLs HTTP/HTTPS diretas: HLS `.m3u8`, DASH `.mpd`, `blob:`, `data:` e fontes com EME ativo não entram na lista. URLs capturadas com parâmetros `?...` ou fragmentos `#...` não são armazenadas automaticamente para evitar gravar credenciais ou assinaturas em texto claro. Por isso alguns links legítimos ficarão de fora; o envio **manual** de uma URL válida continua disponível.

Para guardar ou excluir os links, use **Atualizar lista**, **Limpar lista** ou o botão individual de envio. A lista fica somente no armazenamento local do navegador (`chrome.storage.local`), e pode ser apagada no próprio popup. Os filtros por domínio e a opção **Habilitar integração** da 0.0.7 continuam funcionando. O navegador pode avisar que a extensão tem permissão de gerenciar downloads porque agora usa `downloads`, mas ela não chama APIs de cancelamento/pausa. O Manifest V3 não solicita acesso geral a sites (`host_permissions`), a cookies nem a `webRequest`.

### Build e testes 0.0.8

```powershell
Set-Location 'C:\Users\AndreLL\Documents\FluxoDM-Chat'
cargo fmt --check
cargo check --locked --offline
cargo test --locked --offline
cargo build --release --locked --offline --target-dir target\release-v008
node docs/testes/check-extension-v008.cjs
node docs/testes/check-browser-capture-v008.cjs
node docs/testes/check-browser-media-v008.cjs
powershell -NoProfile -ExecutionPolicy Bypass -File docs/testes/check-native-v008.ps1
```

A versão 0.0.8 está em `target\release-v008\release\fluxodm.exe` e `fluxodm-native-host.exe`. O teste automatizado de mídia usa **somente uma cópia da extensão**, no diretório de testes, com permissão adicional exclusiva para `http://127.0.0.1/*`; **o manifesto da extensão de produção não concede essa permissão**. Veja os resultados de Brave, Chrome, Edge, regressões da GUI e avisos em `docs/testes/v0.0.8.md`.

### Ativação do Native Messaging na build 0.0.8

O manifesto da versão 0.0.8 pode ser preparado **sem alteração do Registro**:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\Prepare-NativeHost-v008.ps1 -ExtensionIds 'pnbiigcecedndhbepnobijmgnkhifmag'
```

**Atenção:** o ID acima foi obtido de **perfis isolados de teste**; instalações individuais em perfis reais podem ter outro ID. As chaves HKCU autorizadas para a versão anterior ainda apontam para o manifesto **0.0.7**. Não foi feita migração automática para a 0.0.8. O script `Register-NativeHost-v008.ps1` é intencionalmente somente consulta por padrão e recusa substituir um registro existente diferente sem `-Force`. Alteração de HKCU exige autorização explícita adicional. Não copie apenas um dos dois executáveis para substituir o host instalado.

A versão 0.0.8 é um **protótipo experimental**. O motor HTTP continua sem redirecionamentos 3xx, cookies/autenticação e Content-Disposition; mídias HLS/DASH ou DRM continuam fora do escopo. O trabalho da versão **0.0.9** (múltiplos torrents integrados) foi realizado em etapa posterior e está documentado abaixo.

## 0.0.9 — Múltiplos Torrent/Magnet e retomada independente

**Executável de testes:** `C:\Users\AndreLL\Documents\FluxoDM-Chat\target\release-v009\release\fluxodm.exe`. As versões 0.0.7 e 0.0.8 permanecem em suas pastas de build anteriores; não foram substituídas.

Para baixar vários torrents, abra **Magnet**, informe um arquivo `.torrent` absoluto ou link `magnet:?`, escolha uma pasta de destino **nova e separada** e clique em **Ler metadados**. Quando os arquivos aparecerem, selecione os desejados e clique em **Iniciar selecionados**. Para adicionar outro, clique em **Nova tarefa**. Cada torrent aparece na lista principal, e você pode selecioná-lo para pausar, continuar ou abrir seus detalhes. Os limites de download/upload de cada torrent são independentes.

Para retomar um torrent após fechar/reabrir o FlowDM, selecione a tarefa restaurada na lista principal e clique em **Continuar**. Nenhum torrent inicia automaticamente ao abrir o programa. A pasta original e o arquivo `.torrent` (ou link magnet) devem continuar disponíveis e associados ao marcador criado pelo FlowDM, para evitar misturar arquivos de torrents distintos. A retomada usa revalidação das peças pelo motor `librqbit`. Para excluir uma tarefa, use **Excluir** e confirme; somente o registro é retirado, **os arquivos físicos não são apagados**.

Os torrents agora compartilham a tabela de downloads, mas **não participam das filas, limites globais ou horários automáticos de HTTP/HTTPS**, pois possuem seu próprio mecanismo de transferência. O histórico Torrent fica em `%LOCALAPPDATA%\FluxoDM-Chat\torrents-v1.dat`, com verificação SHA-256, gravado de forma atômica. Se estiver corrompido, o aplicativo preserva o original e bloqueia substituição automática. O download BitTorrent pode enviar pedaços a outros peers enquanto baixa; ao concluir, encerra o compartilhamento.

Testes integrados da 0.0.9: dois torrents reais simultâneos em loopback, seleção de dois arquivos por tarefa, pausa, fechamento normal, reabertura da interface, retomada e conferência SHA-256 de **quatro arquivos** concluídos. Regressões HTTP, fila, agendamento, Native Messaging e extensão em Brave/Chrome/Edge também foram aprovadas. O teste Win32 confirmou que **Não** preserva a tarefa Torrent, e **Sim** exclui somente o registro (sem apagar arquivos físicos), mantendo a exclusão após reiniciar. Os detalhes estão em `docs/testes/v0.0.9.md`.

```powershell
Set-Location 'C:\Users\AndreLL\Documents\FluxoDM-Chat'
cargo fmt --check
cargo check --locked --offline
cargo test --locked --offline
cargo build --release --locked --offline --target-dir target\release-v009
node docs/testes/check-extension-v009.cjs
powershell.exe -NoProfile -ExecutionPolicy Bypass -File docs/testes/check-torrent-gui-v009.ps1
```

**Segurança e distribuição:** Esta é uma versão experimental; testes com torrents externos, redes restritivas, sistemas Windows diferentes e auditoria de dependências ainda são necessários para uma versão pública estável. Não houve registro de protocolo Magnet, mudanças no Windows Defender/firewall, push GitHub ou Release público. O Native Messaging registrado anteriormente no HKCU de Brave, Chrome e Edge continua apontando para a **0.0.7**; a preparação do manifesto 0.0.9 não altera o Registro. Para usar a versão 0.0.9 com extensão em perfis pessoais, será preciso aprovar uma migração posterior e conferir os IDs das extensões.

A próxima etapa prevista no roadmap é **0.1.0**, com opções avançadas, ajustes finos da interface e escolha manual do número de conexões HTTP/HTTPS; **nada disso foi iniciado** sem nova autorização.

## 0.1.0 — Opções avançadas, conexões HTTP configuráveis e botões de conclusão

**Executável de desenvolvimento:** `C:\Users\AndreLL\Documents\FluxoDM-Chat\target\release-v010\release\fluxodm.exe`. A pasta antiga v0.0.9 continua preservada. A versão 0.1.0 não é um instalador e continua experimental.

### Como ajustar as conexões

Abra **Configurações/Opções** na janela principal. Em **Configurações do FlowDM - Avançado**, escolha o padrão para **novos downloads**: **1, 2, 4 ou 8 conexões**. Também pode decidir se quer exibir a janela de download completo, usar tema escuro e lembrar a pasta por categoria. Clique **Salvar opções** para gravar; **Cancelar** não altera preferências. As configurações ficam em `%LOCALAPPDATA%\FluxoDM-Chat\options-v1.dat`, com checksum e gravação atômica.

Ao abrir a janela **Informação do arquivo de download**, o campo **Conexões HTTP** permite escolher 1, 2, 4 ou 8 **somente para aquele novo arquivo**. Quando há suporte a `Range` e ETag forte, o FlowDM divide o arquivo em até essa quantidade de segmentos. Se o servidor não permitir, utiliza uma conexão segura. Para um arquivo já parcialmente baixado e recuperável, conserva a divisão de segmentos anteriormente validada em vez de modificar a distribuição no meio da transferência. O catálogo local `downloads-v1.dat` agora tem formato v2; registros históricos v1 permanecem legíveis e são migrados ao salvar.

### Janela Download completo — correção solicitada no print do IDM

Depois que um download HTTP/HTTPS realmente termina, o programa apresenta **Download completo**. Agora:

- **Abrir:** solicita ao Windows abrir o arquivo pelo aplicativo padrão associado à extensão.
- **Abrir com...:** solicita ao Windows escolher outro aplicativo para abrir o arquivo.
- **Abrir pasta:** abre o Explorador na pasta de destino com o arquivo baixado selecionado.
- **Fechar:** fecha somente o diálogo de conclusão.

Os três primeiros botões são habilitados **apenas quando o arquivo final realmente existe**. Não são habilitados em uma simulação nem em downloads parciais/incompletos. Caso o arquivo seja removido e a lista seja restaurada, a tarefa torna-se um erro, não uma conclusão falsa. As ações verificam o caminho local antes de executar, e não passam URL para o shell.

**Testes concluídos:** simulações isoladas de interface e download PDF HTTP de 8 MiB com 4 conexões e SHA-256, botões habilitados no diálogo e após reiniciar, opções Salvar/Cancelar, verificação de segurança do caminho e regressões HTTP, filas, agendamento, Torrent/Magnet, Native Messaging e extensão MV3 Brave/Chrome/Edge. **Não** se clicou automaticamente em **Abrir** ou **Abrir com...** durante os testes para não iniciar aplicativos externos ou abrir seletores na área de trabalho pessoal; esses dois botões devem receber a avaliação visual do usuário com um arquivo conhecido.

### Comandos de teste e limites

```powershell
Set-Location 'C:\Users\AndreLL\Documents\FluxoDM-Chat'
cargo fmt --check
cargo check --locked --offline
cargo test --locked --offline
cargo build --release --locked --offline --target-dir target\release-v010
powershell -NoProfile -ExecutionPolicy Bypass -File docs/testes/check-options-v010.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File docs/testes/check-complete-v010.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File docs/testes/check-native-v010.ps1
```

O relatório de testes, a lista das alterações e as limitações restantes constam em `docs/testes/v0.1.0.md`. O GitHub continua sem push e sem Release público até aprovação explícita. O registro Native Messaging existente no Windows continua apontando para a **0.0.7**. Para a v0.1.0, foi apenas preparado `target\release-v010\release\native-host.json` localmente, sem gravar HKCU, instalar extensão em perfis de uso pessoal ou alterar o firewall/Defender.

**Próxima fase ainda depende de aprovação:** conferência visual de todas as abas do IDM pelo usuário com prints e um possível backup do código no GitHub, seguido de pequenas correções. Publicação estável e auditoria de distribuição não fazem parte da 0.1.0.

## Menu Tarefas — ciclo visual 0.1.1 em desenvolvimento

O menu Tarefas foi reorganizado com separadores e submenus Exportar e Importar, seguindo a referência visual fornecida do IDM sem copiar recursos proprietários. O FlowDM mantém Adicionar torrent / Magnet como comando próprio.

Nesta etapa, Adicionar novo download, Adicionar torrent / Magnet e Sair continuam ativos e ligados aos fluxos já existentes. As opções de download em lote, captura de site, coletor de links e importação/exportação estão visíveis, mas desabilitadas até que suas funções sejam implementadas e testadas. Isso evita apresentar comandos que parecem funcionais mas não executam uma operação real.

Executável de avaliação: target\release-v011\release\fluxodm.exe. A referência funcional 0.1.0 permanece em target\release-v010\release\fluxodm.exe.

### Menu Arquivo — refinamento 0.1.1

O menu Arquivo agora contém os quatro comandos da referência: Parar download, Apagar, Baixar agora e Baixar novamente. A disponibilidade acompanha a tarefa selecionada. Baixar novamente está disponível para downloads HTTP/HTTPS concluídos e abre a confirmação com a URL original e um novo destino numerado, preservando o arquivo concluído.

### Menu Downloads — refinamento 0.1.1

O menu Downloads oferece Pausar todos, Parar todos, Apagar todos os completos, Localizar (Ctrl+F), Localizar próxima (F3), Agendar, iniciar/parar as filas Principal e Sincronização, Limitador de Velocidade (Ligado/Desligado/Configurações) e Opções.

A busca percorre nome do arquivo, URL e descrição. O limitador global aceita 1 a 102400 KiB/s e distribui o teto entre os downloads HTTP/HTTPS ativos; limites individuais mais baixos continuam valendo. A configuração global é temporária e volta ao padrão ao reiniciar o FlowDM. Torrents/Magnets não entram nesse limitador.

## Idiomas — estado atual da 0.1.1

Na **cópia local de desenvolvimento**, o menu Visualizar > Idioma apresenta os 39 idiomas selecionáveis, com 403 entradas de interface em cada catálogo `locales/*.json`. Os textos se atualizam sem reiniciar o programa, e a preferência fica salva para a próxima abertura. Menus, barra, categorias, cabeçalhos, tooltips e diversas janelas já utilizam os catálogos.

**Os 39 catálogos têm cobertura estrutural completa, mas não estão linguisticamente homologados.** A Ajuda offline completa permanece disponível somente em português brasileiro e inglês. Consulte os relatórios de cobertura e revisão visual. Nenhuma versão com estes idiomas foi publicada no GitHub.

## Fechamento 0.1.1 — distribuição para testes (15/12/2026)

- Build Windows x64 completo com instalador Inno Setup (PT-BR/EN) e ZIP portátil; ambos incluem ajuda, extensão, host e scripts opt-in. O portátil usa o perfil Windows; nenhum registro de navegador é alterado automaticamente.
- Regenerar: cargo fmt --check; node scripts/check-locales.cjs; cargo test --locked --offline --target-dir target/i18n-work-v011; cargo build --release --locked --offline --target-dir target/i18n-unmirrored-v011; node scripts/build-help-v011.cjs --release-dir target/i18n-unmirrored-v011/release; powershell -NoProfile -File scripts/package-v011.ps1. Pacotes e SHA256SUMS em dist/.
- Testes finais: 107 aprovados, 2 ignorados, 0 falhas; 39 catálogos e 546 rótulos reais; geometria, menus, sem espelhamento. Instalação/desinstalação isolada: 22 arquivos idênticos ao ZIP; desinstalação limpa. Instalação silenciosa testada, assistente interativo não percorrido nesta rodada.
- Limitações: versão experimental, sem assinatura digital, loja de extensões ainda pendente, ajuda PT-BR/EN; revisão linguística por falantes nativos e teste em Windows 10 ainda pendentes. Branch de trabalho e tag 0.1.1, mantendo tag 0.1.0 e código main. Publicação autorizada pelo usuário.

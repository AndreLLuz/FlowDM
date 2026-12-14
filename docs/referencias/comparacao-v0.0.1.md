# Comparação visual — v0.0.1

Referências: IDM original instalado em `C:\Program Files (x86)\Internet Download Manager\IDMan.exe`, observado na área de trabalho, e capturas fornecidas pelo usuário. Mister Download Manager não foi usado. O vídeo anexado não pôde ser materializado nesta sessão; suas animações não foram avaliadas quadro a quadro.

## Observado e reproduzido parcialmente

- Janela principal: menu superior, faixa de ferramentas, árvore lateral, tabela com colunas e menu contextual.
- Tema escuro com áreas cinza, cabeçalhos escuros e cores distintas nas ferramentas; tema claro alternável.
- Confirmação: URL, categoria, destino, lembrança do caminho, descrição e três ações inferiores.
- Progresso: três abas, números de transferência, barra verde com brilho, oito faixas azuis, tabela de conexões, pausa/continuação e expansão de detalhes.
- Conclusão: endereço, destino e ações correspondentes, sem abrir arquivos inexistentes.
- O agendador do IDM observado apresenta painel de tarefas e opções de horários; a janela do FluxoDM ainda é uma prévia incompleta.

## Diferenças conhecidas / critérios ainda pendentes

Não há aprovação de equivalência visual. Faltam ícones próprios nas categorias e arquivos, refinamento de proporções e tipografia por DPI, todos os menus/submenus e seus estados, seletores de destino, configurações completas, agendador completo, painel de vídeos, arrastar arquivo concluído e persistência. A grade da lista necessita revisão de repintura/rolagem. Os marcadores verticais das conexões não foram implementados: sua função no original ainda deve ser confirmada. Não atribuir significado por suposição.

As dimensões foram aproximadas pelas capturas, não medidas sistematicamente em pixels no mesmo DPI. Próximo ciclo: capturar os dois aplicativos na mesma escala, comparar janela a janela e validar foco, teclado, hover, expansão e animação.

## Escolha tecnológica experimental

Rust + Win32 permite controles nativos, gerenciamento de foco e janelas independentes sem runtime adicional. Desenho próprio em GDI atende ícones e barras nesta etapa. Não houve comparação experimental com Slint; a escolha definitiva continua aberta conforme fidelidade. Craft Anything foi considerado para recursos gráficos, mas não foi necessário para os ícones geométricos originais desta versão e não resolveria as diferenças dos controles nativos; pode ser reavaliado para recursos posteriores.

Não foram extraídos código, logotipos ou recursos gráficos do IDM. Nenhuma dependência de download/torrent foi incorporada. Antes da escolha dessas bibliotecas, avaliar manutenção, segurança e licença em fontes atuais.

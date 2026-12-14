# FluxoDM

Objetivo: desenvolver um gerenciador de downloads Windows 10/11 com máxima fidelidade visual e comportamental ao IDM 6.43 Build 20, usando implementação independente, identidade e recursos gráficos próprios.

## Prioridades
- Registrar janelas, dimensões, estados, animações e fluxos observáveis do IDM original antes de implementar a interface.
- Comparar lado a lado em diferentes escalas DPI; medir duração das animações e validar comportamento com downloads reais autorizados.
- Implementar HTTP/HTTPS, segmentação, pausa, retomada, recuperação, filas, categorias e agendamento.
- Adicionar torrents e magnet; extensão própria para Brave, Chrome e Edge via Native Messaging; captura de mídia não protegida.
- Sem telemetria, publicidade ou atualização silenciosa; armazenamento local e privilégios mínimos.
- Rust como linguagem inicial; tecnologia de interface ainda a decidir após protótipos comparativos. Craft Anything opcional, apenas se melhorar a documentação observável. Não usar MDM como base nem copiar código ou recursos proprietários.

## Primeira entrega
Inventário visual e funcional do IDM, matriz de comparação e protótipo de interface. Não iniciar implementação completa antes dessa avaliação.

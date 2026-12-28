# FlowDM 0.2.1 — prévia experimental

A versão 0.2.1 está disponível para Windows 10 e 11 (x64) como prévia experimental. Linux e macOS continuam como planos futuros, sem prazo anunciado.

## Destaques

- Downloads do Google Drive seguem redirecionamentos com segurança, permitem segmentos e retomada quando o servidor fornece validadores compatíveis e reiniciam do byte zero quando uma retomada com `If-Range` recebe HTTP 200.
- A segunda abertura do FlowDM traz a janela existente para frente.
- A janela de atualização mostra o progresso, percentual e tamanho baixado; ao concluir, informa que a atualização está pronta para reiniciar.
- Preferências das abas Salvar, Downloads, Conexão e Sons foram conferidas. Controles ainda não ligados ao motor nas abas Proxy/Socks, Sites e Usuários e Dial Up/VPN aparecem desativados com avisos.
- As teclas especiais para impedir a captura automática são configuráveis. A opção de forçar a captura não foi confirmada nos testes com Chrome e Edge; o IDM apresentou o mesmo resultado.

## Extensão de navegador

A extensão 0.2.1 está preparada em ZIPs separados para envio à Chrome Web Store (Chrome e Brave) e à Microsoft Edge Add-ons (Edge), mas ainda não foi enviada nem publicada. As versões atualmente publicadas nas lojas são 0.1.7 na Chrome Web Store e 0.1.8 na Microsoft Edge Add-ons. Firefox e Opera não têm suporte.

## Validação

A suíte Cargo passou com 465 testes aprovados, sem falhas nem ignorados. Os testes da extensão, helper/instalador e catálogos de idiomas também passaram. A atualização automática de 0.2.0 para 0.2.1 ainda precisa ser validada na máquina virtual após a publicação.

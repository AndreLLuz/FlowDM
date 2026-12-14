# Ajustes visuais e início do motor — 13/12/2026

O usuário aprovou avançar para o motor, deixando refinamentos visuais posteriores. REA/Hydra não foi necessário nesta etapa: transporte independente baseado na API documentada WinHTTP.

## Ajustes solicitados

Mão de Parar tudo redesenhada com palma e cinco dedos. Janelas secundárias com escala de layout de 85%, respeitando o DPI do Windows. Confirmados visualmente confirmação (~595 px de área cliente em 96 DPI) e progresso (~697 px), sem cortes dos botões. Lista com números 1–20 e rolagem; 9–20 vazios quando a simulação usa somente oito conexões. A numeração não afirma o limite do IDM nem implementa vinte conexões reais.

## Motor inicial experimental

`target\release\fluxodm-fetch.exe <URL> <destino absoluto novo>` executa uma transferência real HTTP/HTTPS de conexão única. `fluxodm.exe` continua sendo a demonstração visual. Não há integração entre os executáveis ainda.

WinHTTP do Windows, sem novas dependências ou instalação. Não desabilita validação de certificados. Sem cookies e autenticação automática. Nesta etapa, redirecionamentos são recusados e apenas HTTP 200 é aceito. Timeouts de resolução/conexão de 15 s, envio/recepção de 30 s.

Grava em arquivo .part exclusivo. Confere Content-Length quando presente, sincroniza e publica por hard link sem sobrescrever destino existente. Requer sistema de arquivos com suporte a hard links (testado no volume local). Em erro, o .part pode permanecer; retomada ainda não implementada. Falha ao remover o .part depois da publicação pode reportar erro mesmo com destino concluído. Não cria pastas automaticamente.

## Evidência

`cargo test`: 9 testes aprovados (4 da simulação, 5 do transporte). Transporte verifica rejeição de credenciais/esquemas inválidos, preservação do destino existente, HTTP 404 sem arquivo, resposta truncada sem publicação e corpo exato com progresso. Fixtures HTTP usam somente 127.0.0.1 e arquivos temporários próprios.

Download HTTPS real de `https://static.rust-lang.org/dist/channel-rust-stable.toml.sha256`: 91 bytes recebidos e publicados, conteúdo lido após conclusão. Arquivo temporário de teste removido. Compilações release dos dois executáveis concluídas.

Pendentes: integração com UI por worker/eventos, cancelamento, pausa/retomada e validação de ETag/Last-Modified, redirecionamentos seguros, transferências segmentadas, limites reais, persistência e recuperação. Torrent/Brave e demais requisitos permanecem no roteiro.

Referências técnicas consultadas: https://learn.microsoft.com/en-us/windows/win32/api/winhttp/ns-winhttp-url_components ; https://learn.microsoft.com/en-us/windows/win32/api/winhttp/nf-winhttp-winhttpcrackurl ; https://learn.microsoft.com/en-us/windows/win32/api/winhttp/nf-winhttp-winhttpqueryheaders ; https://learn.microsoft.com/en-us/windows/win32/winhttp/option-flags

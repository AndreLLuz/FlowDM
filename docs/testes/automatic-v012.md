# Extensão simplificada e captura automática — 16/12/2026

> **Nota de atualização (16/12/2026):** este é o relatório histórico da etapa de captura automática. A revisão Cloud posterior alterou o fluxo para `downloads.onDeterminingFilename`, adicionou timeout/confirmação de entrega do host, correções de foco e classificação por `item.filename`. O estado vigente e a matriz Brave 24/24 PASS estão em `docs/testes/cloud-v012.md`.

Solicitado pelo usuário: clique no ícone alterna integração sem popup; detecção e captura automáticas habilitadas por padrão. Preferências existentes são preservadas.

## Implementado
- action.default_popup removido. Clique alterna enabled de forma serializada; estado desligado indica OFF e tooltip. Configurações/diagnóstico acessíveis pelo botão direito > Opções e diagnóstico.
- Página avançada mantida como options_ui; a aba de origem é guardada quando aberta pelo menu para permitir busca manual de mídia.
- Novos perfis usam enabled/observeDownloads/observeMedia/autoCapture=true. Opções avançadas permitem desativar captura sem desativar toda a integração.
- Ao surgir download HTTP/HTTPS compatível: pausa no navegador, confirma que ainda está em andamento, envia URL ao Native Messaging e cancela o download do navegador somente após resposta positiva do aplicativo (diálogo aberto). Falha de conexão/diálogo ocupado retoma no navegador. Desligado ou domínio excluído não interfere.
- URLs assinadas são enviadas integralmente ao aplicativo, mas não gravadas na lista de detecção da extensão. URLs sem parâmetros permanecem disponíveis na lista se não forem encaminhadas.
- Erros não abrem o painel: indicados por badge ! e tooltip; detalhes ficam no diagnóstico.

## Testes
- check-auto-v012.cjs PASS: pausa/aceite/cancelamento, fallback, desligado, exclusões, corrida com conclusão, URLs assinadas, ausência de armazenamento de segredo, playlists, eventos duplicados e alternância do ícone.
- check-extension-v012.cjs PASS: regressões de envio manual, política, histórico e mídia; modo automático desativado explicitamente nesse teste.
- check-auto-browser-v012.cjs PASS em Brave real/perfil isolado: clique comum no link, browser interrompido após aceite do host, diálogo do aplicativo instalado, download de PDF de 262144 bytes e SHA-256 correto. Nenhum envio manual na prova. Logs: target/automatic-v012.
- Instalador/ZIP recompilados com hashes em dist/v012. Alteração concentrada na extensão; motor Rust não alterado.

## Limites e semântica
- O aceite do host confirma que abriu o diálogo; o usuário ainda confirma destino/início no FluxoDM. Cancelar esse diálogo significa cancelar a transferência, sem retomar automaticamente no navegador.
- Se o download já terminar antes de poder ser pausado, ele permanece no navegador.
- Sem transferência de cookies/sessão/autorização HTTP; alguns sites autenticados exigirão download pelo navegador. DRM, blob, HLS/DASH e downloads criados por outra extensão ficam no navegador.
- O teste real foi no Brave; não declarar captura automática real homologada em todos os navegadores ou sites.
- Não há interceptação de requisições antes do início: usa downloads.onCreated e pausa/encaminhamento.
- Instalação de extensão ainda é manual. É necessário recarregar a extensão existente após atualizar os arquivos.
- Sem publicação no GitHub e sem iniciar 0.1.3.

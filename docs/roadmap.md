# FluxoDM — roteiro atualizado (14/12/2026)

O `PROJETO.md` preserva os objetivos originais. Este roteiro registra a sequência efetiva da cópia independente `FluxoDM-Chat`. A numeração após 0.0.5 é um planejamento, não uma promessa de funcionalidades já entregues.

| Versão / etapa | Situação | Entrega |
| --- | --- | --- |
| 0.0.1 | Feita | Interface Win32 inicial, comparação e demonstração dos fluxos. |
| 0.0.2 | Feita | HTTP/HTTPS real com pausa, retomada segura e limite de velocidade. |
| 0.0.3 | Feita | Ícones aprovados, refinamento da interface, BitTorrent/Magnet experimental e auditoria preliminar. |
| **0.0.4** | **Código e testes concluídos para avaliação** | Até 8 conexões HTTP/HTTPS reais por arquivo elegível, Range validado, progresso por conexão e retomada dos segmentos em memória; fallback a uma conexão para servidores sem Range. |
| **0.0.5** | **Código, testes e build local concluídos para avaliação** | Histórico HTTP/HTTPS persistido; pausa e fechamento normal guardam metadados de segmentos; após reabrir, lista e estado recuperável são restaurados com integridade SHA-256 e sem reinício automático de rede. |
| **0.0.6** | **✅ Implementação, integração e testes concluídos (prévia experimental)** | Filas reais HTTP/HTTPS, prioridades com seleção do primeiro arquivo, agendamento semanal com início/parada em relógio real, limites por fila e global, reinício de fila, três downloads consecutivos com SHA-256 exato, histórico e configurações persistentes, subpastas por categoria, exclusão confirmada e ícone próprio incorporado e conferido pelo usuário. |
| **0.0.7** | **✅ Concluída para desenvolvimento: integração E2E real aprovada em Brave/Chrome/Edge (perfis isolados)** | Native Messaging Rust + extensão MV3, menu contextual, envio manual de links, opções e exceções, IPC/GUI com confirmação. Com autorização, host registrado em HKCU nos três navegadores; testes reais de handshake, bloqueios e arquivo HTTP conferido byte a byte nos três. Extensões ainda não instaladas permanentemente nos perfis de uso diário. |
| **0.0.8** | **✅ Implementação e testes concluídos (prévia experimental; observação opt-in, sem substituição automática de downloads)** | Extensão MV3 observando downloads por `chrome.downloads.onCreated` sem cancelá-los, busca sob clique de mídia HTML5 direta com `activeTab` e `scripting`, histórico local limitado e envio manual via Native Messaging. Testes reais de observação e mídia em Brave/Chrome/Edge, host/GUI 0.0.8 e regressões de HTTP/filas. HKCU segue apontando para 0.0.7 até nova autorização de migração. |
| **0.0.9** | **✅ Implementação, build e testes locais concluídos (prévia experimental)** | Várias sessões `.torrent`/Magnet independentes integradas à lista principal e à janela detalhada, seleção e limites por tarefa, histórico `torrents-v1.dat` com checksum, retomada manual validada por marcador, preservação do agendador HTTP. Testes reais Win32 de dois torrents simultâneos, pausa, fechamento e restauração, SHA-256 de 4 arquivos; fixture BitTorrent local e regressões HTTP/navegadores aprovadas. Registro HKCU dos navegadores mantido na versão 0.0.7. |
| **0.1.0** | **✅ Implementação, build e testes locais concluídos (prévia experimental)** | Configuração real de 1/2/4/8 conexões HTTP por novo arquivo, seleção individual no diálogo, salvamento atômico das opções (conexões, tema, aviso de conclusão, pasta por categoria) e migração do histórico HTTP v1 para v2. Na janela **Download completo**, os botões **Abrir**, **Abrir com...** e **Abrir pasta** são habilitados somente quando o arquivo final realmente existe; ações via ShellExecuteW/Explorer, sem linha de comando. Testados os quatro modos de transporte com bytes exatos, opções da GUI com Cancelar/Salvar/reabrir, 8 MiB HTTP reais com 4 conexões e SHA-256, janela de conclusão/restauração, Native Messaging, filas, agendamento e dois torrents com SHA-256. Extensão MV3 validada em Brave/Chrome/Edge isolados. |
| Pré-lançamento | Pendente | Testes manuais Windows 10/11, DPI, estresse, segurança e tratamento das dependências com avisos. |
| 1.0.0 | Pendente | Estabilidade, distribuição, instalador/versão portátil e documentação. |

## Regras de desenvolvimento

- Modificar apenas `C:\Users\AndreLL\Documents\FluxoDM-Chat`; não editar o trabalho original do Work.
- Preservar os ícones e a identidade visual já aprovados.
- Git local permitido; GitHub apenas para backup após aprovação explícita.
- Não alterar associações de arquivos, Defender, firewall, inicialização automática ou permissões do Windows sem solicitação.
- Problemas no BitTorrent não devem paralisar as funcionalidades HTTP/HTTPS.
- Cada entrega requer testes automatizados, validação do executável e relatório dos limites reais.

## Critério de conclusão da 0.0.5

O motor 0.0.4 baixa arquivos elegíveis com conexões paralelas; a 0.0.5 salva tarefas e offsets verificados de cada faixa ao pausar/fechar normalmente e restaura estado após reiniciar sem iniciar a rede automaticamente. Se o parcial não puder ser validado, não o sobrescreve nem tenta adivinhar os bytes.

A validação visual interativa do usuário no Windows continua necessária antes de classificar o programa como estável para uso diário.

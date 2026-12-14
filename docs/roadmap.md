# FluxoDM — roteiro atualizado (14/12/2026)

O `PROJETO.md` preserva os objetivos originais. Este roteiro registra a sequência efetiva da cópia independente `FluxoDM-Chat`. A numeração após 0.0.4 é um planejamento, não uma promessa de funcionalidades já entregues.

| Versão / etapa | Situação | Entrega |
| --- | --- | --- |
| 0.0.1 | Feita | Interface Win32 inicial, comparação e demonstração dos fluxos. |
| 0.0.2 | Feita | HTTP/HTTPS real com pausa, retomada segura e limite de velocidade. |
| 0.0.3 | Feita | Ícones aprovados, refinamento da interface, BitTorrent/Magnet experimental e auditoria preliminar. |
| **0.0.4** | **Código e testes concluídos para avaliação** | Até 8 conexões HTTP/HTTPS reais por arquivo elegível, Range validado, progresso por conexão e retomada dos segmentos em memória; fallback a uma conexão para servidores sem Range. |
| 0.0.5 | Pendente | Persistência local durável dos downloads, incluindo metadados seguros de cada segmento, e recuperação após fechar o programa. |
| 0.0.6 | Pendente | Filas operacionais, categorias, agendamento e limites por fila. |
| 0.0.7 | Pendente | Native Messaging e extensão compatível com Brave/Chrome/Edge, com instalação e permissões explícitas do usuário. |
| 0.0.8 | Pendente | Captura de downloads do navegador e de mídias não protegidas, sem interceptação de conteúdo protegido. |
| 0.0.9 | Pendente | Integração de múltiplos torrents/Magnet na lista principal, sessões individuais e estado recuperável. |
| 0.1.0 | Pendente | Opções avançadas, ajustes de interface e configuração do número de conexões. |
| Pré-lançamento | Pendente | Testes manuais Windows 10/11, DPI, estresse, segurança e tratamento das dependências com avisos. |
| 1.0.0 | Pendente | Estabilidade, distribuição, instalador/versão portátil e documentação. |

## Regras de desenvolvimento

- Modificar apenas `C:\Users\AndreLL\Documents\FluxoDM-Chat`; não editar o trabalho original do Work.
- Preservar os ícones e a identidade visual já aprovados.
- Git local permitido; GitHub apenas para backup após aprovação explícita.
- Não alterar associações de arquivos, Defender, firewall, inicialização automática ou permissões do Windows sem solicitação.
- Problemas no BitTorrent não devem paralisar as funcionalidades HTTP/HTTPS.
- Cada entrega requer testes automatizados, validação do executável e relatório dos limites reais.

## Critério de conclusão da 0.0.4

O motor deve baixar um arquivo autorizado com várias conexões em paralelo, rejeitar inconsistências de Range/ETag, pausar e retomar sem retransmitir segmentos completos, preservar o arquivo original caso alguém crie o destino antes do término e mostrar o progresso de cada conexão. O servidor sem suporte a Range deve continuar funcionando com uma conexão.

A validação visual interativa do usuário no Windows continua necessária antes de classificar o programa como estável para uso diário.

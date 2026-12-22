# FlowDM 0.1.3 — versão experimental candidata

Nesta versão, FluxoDM passa a utilizar a marca FlowDM (Flow Download Manager), com licença MIT.

- Interface e progresso refinados, localização estimada do servidor, bandeja de downloads e controles de fila.
- Retomada HTTP verificada, preservação do progresso e confirmação de cancelamento.
- Integração opcional com Brave, com preparação do auxiliar pelo instalador e carregamento da extensão confirmado pelo usuário.
- Instalador Windows x64 por usuário, em AppData\Local\Programs\FluxoDM. Essa opção evita privilégios administrativos para o aplicativo e preserva o caminho da versão anterior. A instalação em Program Files será avaliada para a versão 1.0 estável.
- O Visual C++ Redistributable oficial é incluído no instalador e solicita autorização quando necessário. O pacote portátil inclui instruções para instalar o runtime, caso esteja ausente.

Validação da candidata: instalação e desinstalação na máquina virtual confirmadas pelo mantenedor. Testes automatizados: 217 aprovados, 2 ignorados, nenhuma falha. A atualização real sobre a 0.1.2 ainda deve ser validada. Alguns textos novos em idiomas adicionais usam fallback; a revisão linguística permanece pendente.

A versão pública continua sendo FluxoDM 0.1.2 até a publicação aprovada da 0.1.3.

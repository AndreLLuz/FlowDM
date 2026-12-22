# FlowDM 0.1.3 — versão experimental candidata

Nesta versão, FluxoDM passa a utilizar a marca FlowDM (Flow Download Manager), com licença MIT.

- Interface e progresso refinados, localização estimada do servidor, bandeja de downloads e controles de fila.
- Tela Sobre e ajuda offline atualizadas com a marca FlowDM, licença MIT e estado experimental da versão 0.1.3.
- Retomada HTTP verificada, preservação do progresso e confirmação de cancelamento.
- Integração opcional com Brave, com preparação do auxiliar pelo instalador e carregamento da extensão confirmado pelo usuário.
- Instalador Windows x64 por usuário, em AppData\Local\Programs\FluxoDM. Essa opção evita privilégios administrativos para o aplicativo e preserva o caminho da versão anterior. A instalação em Program Files será avaliada para a versão 1.0 estável.
- O Visual C++ Redistributable oficial é incluído no instalador e solicita autorização quando necessário. O pacote portátil inclui instruções para instalar o runtime, caso esteja ausente.

Validação: instalação limpa e desinstalação confirmadas pelo mantenedor em uma máquina virtual. Testes automatizados locais: 217 aprovados, 2 ignorados, nenhuma falha. Testar a atualização do instalador por cima da 0.1.2 não faz parte do escopo da 0.1.3; esse cenário será avaliado mais perto da versão estável 1.0. Os formatos de dados preservam a leitura de registros anteriores cobertos pelos testes automatizados.

Alguns textos novos em idiomas adicionais usam inglês como fallback; a revisão linguística permanece pendente. Esta é uma prévia experimental da 0.1.3, não a versão estável 1.0.

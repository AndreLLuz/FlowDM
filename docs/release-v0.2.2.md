# FlowDM 0.2.2 — prévia experimental pública

A versão 0.2.2 é a prévia experimental pública do **FlowDM — gerenciador de downloads** para Windows 10 e 11 (x64). Linux e macOS continuam como planos futuros, sem prazo anunciado.

## Destaques

- A extensão antecipa a captura de downloads no Firefox, inclusive arquivos `.7z`, para evitar que o gerenciador interno do navegador inicie primeiro.
- Magnet ganhou o fluxo “Ler e iniciar”: o FlowDM lê os metadados, apresenta os arquivos e deixa o usuário selecionar o conteúdo antes de iniciar.
- A retomada de downloads com endereço vencido aceita um novo endereço da mesma versão, valida os identificadores e intervalos existentes e preserva os dados parciais quando a validação falha.
- A regressão corrigiu o flash de 99,99% ao excluir uma tarefa Torrent.
- About e a ajuda identificam a 0.2.2 como prévia experimental pública; os 39 catálogos de idiomas passaram pela validação estrutural.

## Pacotes

A release contém o instalador x64, o ZIP portátil e `SHA256SUMS.txt`. Os pacotes de extensão para Chrome, Edge, Firefox e Opera foram enviados e estão em análise nas respectivas lojas; ainda não estão aprovados nem publicados.

## Validação e publicação

A suíte Cargo passou com 512 testes (392 + 84 + 36), sem falhas. Também passaram os testes automatizados de concorrência e captura do navegador, regras de captura, host Firefox e helper/instalador (68 verificações). Os 39 catálogos passaram com 677 chaves cada; os quatro pacotes de extensão e os hashes dos artefatos foram conferidos. Na máquina virtual, a instalação da 0.2.2 por cima da 0.2.1 foi aprovada; o histórico e os downloads pausados foram preservados.

Esta é uma prévia experimental, não a versão estável 1.0. O projeto é open source sob licença MIT. O repositório autorizado permanece [AndreLLuz/FluxoDM](https://github.com/AndreLLuz/FluxoDM).

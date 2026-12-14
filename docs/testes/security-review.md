# Revisao de seguranca local - 0.0.3

Data: 2026-12-14.

- 350 dependencias consultadas no OSV; inventarios JSON anexos.
- Alertas pendentes: chrono 0.4.46 (RUSTSEC-2026-0543), ringbuf 0.4.8 (RUSTSEC-2026-0293). Uso de ringbuf com u8 reduz a aplicabilidade do problema de Drop, sem garantia.
- Metadados torrent locais limitados a 16 MiB; nomes e componentes validados; links simbolicos recusados; conflitos arquivo/pasta e duplicatas sem distincao de caixa recusados.
- HTTP: ETag forte validado; redirecionamentos desativados; testes de retomada e nao sobrescrita.
- 39 execucoes de testes automatizados aprovadas, mais teste de integracao torrent e magnet com comparacao integral dos arquivos. Alguns testes de transporte executados em dois binarios.
- Build release offline aprovado. SHA256: 63ED3EB1084477B27DA6F9CC40B133A6F1778F692AE1DA228B8218A1BA95A244
- Defender: consulta de deteccoes correspondentes ao caminho retornou 0. Assinatura Authenticode: NotSigned.
- Configuracao torrent sem listener de entrada, UPnP ou descoberta local; DHT habilitado para magnet. IP visivel aos peers.
- Pendencias: teste dedicado de symlink, observacao independente de trafego, equivalencia completa de nomes Windows e corridas com reparse points locais. Inventario de licencas nao equivale a aprovacao juridica.
- Nao constitui certificacao de seguranca. Nenhuma publicacao remota nesta revisao.

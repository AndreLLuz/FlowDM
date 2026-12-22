# Dados geográficos e bandeiras

- IP to Country Lite, dezembro de 2026, por [DB-IP](https://db-ip.com/db/lite.php). Dados sob [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). O CSV original foi convertido em intervalos binários ordenados de IPv4 e IPv6, excluindo registros de país desconhecido (`ZZ`). Cada registro contém endereço inicial, endereço final (inclusive, em ordem de bytes de rede) e código ISO de duas letras. A atribuição é independente da licença MIT do código do FlowDM.
- Bandeiras PNG de 20 pixels de altura fornecidas por [Flagpedia](https://flagpedia.net/download/icons), em domínio público. Convertidas em registros contendo código ISO, largura, altura e pixels RGB, para desenho local na interface.

O FlowDM inclui os dados no executável. A identificação usa o DNS do host do download e apresenta um país estimado quando os endereços encontrados correspondem a um único país. A consulta geográfica é local. CDNs, proxies e mudanças de DNS podem afetar a estimativa. Quando não há endereço ou país identificável, a localização fica indisponível.

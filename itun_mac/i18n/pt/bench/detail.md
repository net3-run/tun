Dados brutos：[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), um relatório JSON por host, contendo todos os cenários e fingerprints determinísticos.

### Placas de rede reais

Coleta em pares na mesma máquina e na mesma frequência; os valores absolutos em hosts compartilhados variam conforme a carga externa.

Unidades: P50/P99 em ns, throughput em Gbps.

#### macOS

| Host | Implementação | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


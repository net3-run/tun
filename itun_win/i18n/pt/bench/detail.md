Dados brutos: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), um relatório JSON por host, contendo todos os cenários e fingerprints determinísticos.

### Placa de rede física

Coleta em pares na mesma máquina com a mesma frequência; os valores absolutos em hosts compartilhados variam conforme a carga externa.

Unidades: P50/P99 em ns, throughput em Gbps.

#### Windows

| Host | Implementação | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


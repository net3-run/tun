Datos orixinais: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un informe JSON por cada anfitrión, que inclúe todos os escenarios e as pegadas deterministas.

### Tarxetas de rede reais

Recollida en pares na mesma máquina e mesma frecuencia; nos anfitrións compartidos, os valores absolutos flutúan con a carga externa.

Unidades: P50/P99 en ns, throughput en Gbps.

#### macOS

| Anfitrión | Implementación | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


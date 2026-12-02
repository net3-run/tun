Datos crudos: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un informe JSON por host, con todos los escenarios y huellas determinísticas.

### Tarjeta de red real

Adquisición en pares, misma máquina y misma frecuencia; en hosts compartidos, los valores absolutos fluctúan según la carga externa.

Unidades: P50/P99 en ns, throughput en Gbps.

#### macOS

| Host | Implementación | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


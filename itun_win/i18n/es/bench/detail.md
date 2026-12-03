Datos originales: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un informe JSON por cada host, con todos los escenarios y huellas digitales determinísticas.

### NIC física

Adquisición en pares en el mismo host y a la misma frecuencia; en hosts compartidos, los valores absolutos varían según la carga externa.

Unidades: P50/P99 en ns, throughput en Gbps.

#### Windows

| Host | Implementación | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


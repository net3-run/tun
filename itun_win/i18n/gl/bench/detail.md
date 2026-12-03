Datos orixinais: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un informe JSON por host, que inclúe todos os cenarios e pegadas dixitais deterministas.

### Tarxeta de rede real

Recollida en parex na mesma máquina e na mesma frecuencia; os valores absolutos nun host compartido varían coa carga externa.

Unidades: P50/P99 en ns, ancho de banda en Gbps.

#### Windows

| Host | Implementación | P50 | P99 | Ancho de banda |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


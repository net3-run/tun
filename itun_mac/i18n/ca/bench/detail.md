Dades originals: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un informe JSON per a cada amfitrió, que inclou tots els escenaris i les empremtes deterministes.

### Interfície de xarxa real

Recollida en parelles al mateix amfitrió i a la mateixa freqüència; els valors absoluts en amfitrions compartits fluctuen segons la càrrega externa.

Unitats: P50/P99 en ns, throughput en Gbps.

#### macOS

| Amfitrió | Implementació | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


Dades originals: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un informe JSON per a cada host, amb tots els escenaris i empremtes digitals deterministes.

### Targetes de xarxa reals

Recollida en parelles al mateix host i a la mateixa freqüència; els valors absoluts en hosts compartits fluctuen segons la càrrega externa.

Unitats: P50/P99 en ns, throughput en Gbps.

#### Windows

| Host | Implementació | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


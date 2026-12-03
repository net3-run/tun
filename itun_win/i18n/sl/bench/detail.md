Izvirni podatki: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), en JSON poročilo na gostitelja, vsebuje vse scenarije in deterministične odtise.

### Prava omrežna kartica

Zbiranje podatkov v parih na istem stroju ob isti frekvenci; absolutne vrednosti na skupnih gostiteljih se spreminjajo glede na zunanje obremenitve.

Enote: P50/P99 v ns, prestop v Gbps.

#### Windows

| Gostitelj | Izvedba | P50 | P99 | Prestop |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


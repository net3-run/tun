Të dhënat bruto: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), një raport JSON për çdo host, që përfshin të gjitha skenarët dhe gjurmët deterministe.

### Linux

Njësia: Gbps.

Tabelat janë, me radhë, për analizimin, shumat e kontrollit, agregimin e pranimit dhe segmentimin e dërgimit.

| Hosti | Analizimi |
| --- | ---: |
| 6t | 51.4 |
| c1 | 126.5 |
| c2 | 270.8 |
| c3 | 131 |
| n1 | 307 |
| s1 | 139.7 |
| sea | 297 |

| Hosti | Shuma e kontrollit TCP | Shuma e kontrollit UDP |
| --- | ---: | ---: |
| 6t | 41.1 | 39.5 |
| c1 | 150.3 | 150 |
| c2 | 143.4 | 120.2 |
| c3 | 162.1 | 153.2 |
| n1 | 193.9 | 199.3 |
| s1 | 189.9 | 182 |
| sea | 133.5 | 114.1 |

| Hosti | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| 6t | 7 | 7.6 |
| c1 | 26.3 | 25.7 |
| c2 | 38.5 | 42.1 |
| c3 | 24.2 | 26.7 |
| n1 | 33.9 | 35.8 |
| s1 | 32.9 | 36.1 |
| sea | 31.2 | 21 |

| Hosti | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| 6t | 16.9 | 19.2 |
| c1 | 75 | 72.7 |
| c2 | 61.5 | 53.6 |
| c3 | 59.1 | 65.8 |
| n1 | 72.5 | 80.2 |
| s1 | 71.2 | 76.3 |
| sea | 68.4 | 71.7 |

### macOS

Njësia: Gbps.

Tabelat janë, me radhë, për analizimin, shumat e kontrollit, agregimin e pranimit dhe segmentimin e dërgimit.

| Hosti | Analizimi |
| --- | ---: |
| local | 736 |
| m2 | 660.5 |

| Hosti | Shuma e kontrollit TCP | Shuma e kontrollit UDP |
| --- | ---: | ---: |
| local | 478.1 | 466.8 |
| m2 | 560.2 | 520.6 |

| Hosti | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| local | 79.8 | 85.9 |
| m2 | 79.9 | 85.9 |

| Hosti | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| local | 124.4 | 125.4 |
| m2 | 170.8 | 174.7 |

### Windows

Njësia: Gbps.

Tabelat janë, me radhë, për analizimin, shumat e kontrollit, agregimin e pranimit dhe segmentimin e dërgimit.

| Hosti | Analizimi |
| --- | ---: |
| warm | 295.2 |
| winyx | 508.4 |

| Hosti | Shuma e kontrollit TCP | Shuma e kontrollit UDP |
| --- | ---: | ---: |
| warm | 213.7 | 38.9 |
| winyx | 198.8 | 199 |

| Hosti | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| warm | 6.1 | 7.2 |
| winyx | 45.8 | 44.8 |

| Hosti | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| warm | 12.2 | 17.4 |
| winyx | 98.8 | 99.6 |

### Kartë reale rrjeti

Të dhënat janë mbledhur në çifte, në të njëjtën makinë dhe me të njëjtën frekuencë; vlerat absolute në hostet e përbashkëta luhaten me ngarkesën e jashtme.

Njësitë: P50/P99 në ns, ndërsa kapaciteti kalues në Gbps.

#### Linux

| Hosti | Implementimi | P50 | P99 | Kapaciteti kalues |
| --- | --- | ---: | ---: | ---: |
| c2 | itun+vnet_hdr | 10316.6 | 16149.3 | 1.94 |
| c2 | itun | 9896.1 | 17775.7 | 2.02 |
| c2 | tun-rs | 10048.8 | 13034.6 | 1.99 |
| n1 | itun+vnet_hdr | 9811.4 | 10988.4 | 2.04 |
| n1 | itun | 9275.2 | 10709.5 | 2.15 |
| n1 | tun-rs | 7509.7 | 9783.7 | 2.66 |
| sea | itun+vnet_hdr | 7935.6 | 9730.8 | 2.52 |
| sea | itun | 8440.7 | 10234.2 | 2.37 |
| sea | tun-rs | 10708.9 | 16160.1 | 1.86 |

#### macOS

| Hosti | Implementimi | P50 | P99 | Kapaciteti kalues |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |

#### Windows

| Hosti | Implementimi | P50 | P99 | Kapaciteti kalues |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


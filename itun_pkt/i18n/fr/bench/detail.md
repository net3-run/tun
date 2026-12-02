Données brutes : [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un rapport JSON par hôte, couvrant tous les scénarios avec empreintes déterministes.

### Linux

Unité : Gbps.

Les tableaux correspondent, dans l'ordre, au parsing, aux sommes de contrôle, à l'agrégation en réception et à la segmentation en envoi.

| Hôte | Parsing |
| --- | ---: |
| 6t | 51.4 |
| c1 | 126.5 |
| c2 | 270.8 |
| c3 | 131 |
| n1 | 307 |
| s1 | 139.7 |
| sea | 297 |

| Hôte | Somme de contrôle TCP | Somme de contrôle UDP |
| --- | ---: | ---: |
| 6t | 41.1 | 39.5 |
| c1 | 150.3 | 150 |
| c2 | 143.4 | 120.2 |
| c3 | 162.1 | 153.2 |
| n1 | 193.9 | 199.3 |
| s1 | 189.9 | 182 |
| sea | 133.5 | 114.1 |

| Hôte | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| 6t | 7 | 7.6 |
| c1 | 26.3 | 25.7 |
| c2 | 38.5 | 42.1 |
| c3 | 24.2 | 26.7 |
| n1 | 33.9 | 35.8 |
| s1 | 32.9 | 36.1 |
| sea | 31.2 | 21 |

| Hôte | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| 6t | 16.9 | 19.2 |
| c1 | 75 | 72.7 |
| c2 | 61.5 | 53.6 |
| c3 | 59.1 | 65.8 |
| n1 | 72.5 | 80.2 |
| s1 | 71.2 | 76.3 |
| sea | 68.4 | 71.7 |

### macOS

Unité : Gbps.

Les tableaux correspondent, dans l'ordre, au parsing, aux sommes de contrôle, à l'agrégation en réception et à la segmentation en envoi.

| Hôte | Parsing |
| --- | ---: |
| local | 736 |
| m2 | 660.5 |

| Hôte | Somme de contrôle TCP | Somme de contrôle UDP |
| --- | ---: | ---: |
| local | 478.1 | 466.8 |
| m2 | 560.2 | 520.6 |

| Hôte | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| local | 79.8 | 85.9 |
| m2 | 79.9 | 85.9 |

| Hôte | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| local | 124.4 | 125.4 |
| m2 | 170.8 | 174.7 |

### Windows

Unité : Gbps.

Les tableaux correspondent, dans l'ordre, au parsing, aux sommes de contrôle, à l'agrégation en réception et à la segmentation en envoi.

| Hôte | Parsing |
| --- | ---: |
| warm | 295.2 |
| winyx | 508.4 |

| Hôte | Somme de contrôle TCP | Somme de contrôle UDP |
| --- | ---: | ---: |
| warm | 213.7 | 38.9 |
| winyx | 198.8 | 199 |

| Hôte | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| warm | 6.1 | 7.2 |
| winyx | 45.8 | 44.8 |

| Hôte | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| warm | 12.2 | 17.4 |
| winyx | 98.8 | 99.6 |


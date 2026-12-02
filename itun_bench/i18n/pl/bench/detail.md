Dane surowe: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), jeden raport JSON na hosta, zawierający wszystkie scenariusze i deterministyczne odciski palców.

### Linux

Jednostka: Gbps.

Tabele przedstawiają kolejno: parsowanie, suma kontrolna, agregacja odbiorcza i segmentacja nadawcza. Rozdział ruchu obejmuje dwie pozycje: trafienie w pamięci podręcznej i brak trafienia przedrostka.

| Host | Parsowanie |
| --- | ---: |
| 6t | 51.4 |
| c1 | 126.5 |
| c2 | 270.8 |
| c3 | 131 |
| n1 | 307 |
| s1 | 139.7 |
| sea | 297 |

| Host | Suma kontrolna TCP | Suma kontrolna UDP |
| --- | ---: | ---: |
| 6t | 41.1 | 39.5 |
| c1 | 150.3 | 150 |
| c2 | 143.4 | 120.2 |
| c3 | 162.1 | 153.2 |
| n1 | 193.9 | 199.3 |
| s1 | 189.9 | 182 |
| sea | 133.5 | 114.1 |

| Host | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| 6t | 7 | 7.6 |
| c1 | 26.3 | 25.7 |
| c2 | 38.5 | 42.1 |
| c3 | 24.2 | 26.7 |
| n1 | 33.9 | 35.8 |
| s1 | 32.9 | 36.1 |
| sea | 31.2 | 21 |

| Host | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| 6t | 16.9 | 19.2 |
| c1 | 75 | 72.7 |
| c2 | 61.5 | 53.6 |
| c3 | 59.1 | 65.8 |
| n1 | 72.5 | 80.2 |
| s1 | 71.2 | 76.3 |
| sea | 68.4 | 71.7 |

| Host | Trafienie w pamięci podręcznej | Brak trafienia przedrostka |
| --- | ---: | ---: |
| 6t | 5.8 | 3.5 |
| c1 | 41.5 | 21.8 |
| c2 | 25.1 | 13.5 |
| c3 | 41.8 | 21.5 |
| n1 | 22.8 | 17.1 |
| s1 | 44.7 | 23.7 |
| sea | 30.7 | 16.6 |

### macOS

Jednostka: Gbps.

Tabele przedstawiają kolejno: parsowanie, suma kontrolna, agregacja odbiorcza i segmentacja nadawcza. Rozdział ruchu obejmuje dwie pozycje: trafienie w pamięci podręcznej i brak trafienia przedrostka.

| Host | Parsowanie |
| --- | ---: |
| local | 736 |
| m2 | 660.5 |

| Host | Suma kontrolna TCP | Suma kontrolna UDP |
| --- | ---: | ---: |
| local | 478.1 | 466.8 |
| m2 | 560.2 | 520.6 |

| Host | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| local | 79.8 | 85.9 |
| m2 | 79.9 | 85.9 |

| Host | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| local | 124.4 | 125.4 |
| m2 | 170.8 | 174.7 |

| Host | Trafienie w pamięci podręcznej | Brak trafienia przedrostka |
| --- | ---: | ---: |
| local | 72.5 | 45.9 |
| m2 | 91.8 | 57.3 |

### Windows

Jednostka: Gbps.

Tabele przedstawiają kolejno: parsowanie, suma kontrolna, agregacja odbiorcza i segmentacja nadawcza. Rozdział ruchu obejmuje dwie pozycje: trafienie w pamięci podręcznej i brak trafienia przedrostka.

| Host | Parsowanie |
| --- | ---: |
| warm | 295.2 |
| winyx | 508.4 |

| Host | Suma kontrolna TCP | Suma kontrolna UDP |
| --- | ---: | ---: |
| warm | 213.7 | 38.9 |
| winyx | 198.8 | 199 |

| Host | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| warm | 6.1 | 7.2 |
| winyx | 45.8 | 44.8 |

| Host | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| warm | 12.2 | 17.4 |
| winyx | 98.8 | 99.6 |

| Host | Trafienie w pamięci podręcznej | Brak trafienia przedrostka |
| --- | ---: | ---: |
| warm | 6.8 | 3.8 |
| winyx | 41 | 22.9 |

### Prawdziwa karta sieciowa

Pomiar parzysty na tej samej maszynie i częstotliwości; wartości bezwzględne na hostach współdzielonych zmieniają się wraz z obciążeniem zewnętrznym.

Jednostki: P50/P99 w ns, przepustowość w Gbps.

#### Linux

| Host | Implementacja | P50 | P99 | Przepustowość |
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

| Host | Implementacja | P50 | P99 | Przepustowość |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |

#### Windows

| Host | Implementacja | P50 | P99 | Przepustowość |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


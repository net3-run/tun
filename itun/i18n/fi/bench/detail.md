Alkuperäiset tiedot: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), yksi JSON-raportti per isäntä, sisältäen kaikki skenaariot ja deterministiset sormenjäljet.

### Linux

Yksikkö: Gbps.

Taulukot järjestyksessä: jäsentäminen, tarkistussumma, vastaanoton aggregointi ja lähetyksen segmentointi.

| Isäntä | Jäsentäminen |
| --- | ---: |
| 6t | 51.4 |
| c1 | 126.5 |
| c2 | 270.8 |
| c3 | 131 |
| n1 | 307 |
| s1 | 139.7 |
| sea | 297 |

| Isäntä | TCP-tarkistussumma | UDP-tarkistussumma |
| --- | ---: | ---: |
| 6t | 41.1 | 39.5 |
| c1 | 150.3 | 150 |
| c2 | 143.4 | 120.2 |
| c3 | 162.1 | 153.2 |
| n1 | 193.9 | 199.3 |
| s1 | 189.9 | 182 |
| sea | 133.5 | 114.1 |

| Isäntä | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| 6t | 7 | 7.6 |
| c1 | 26.3 | 25.7 |
| c2 | 38.5 | 42.1 |
| c3 | 24.2 | 26.7 |
| n1 | 33.9 | 35.8 |
| s1 | 32.9 | 36.1 |
| sea | 31.2 | 21 |

| Isäntä | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| 6t | 16.9 | 19.2 |
| c1 | 75 | 72.7 |
| c2 | 61.5 | 53.6 |
| c3 | 59.1 | 65.8 |
| n1 | 72.5 | 80.2 |
| s1 | 71.2 | 76.3 |
| sea | 68.4 | 71.7 |

### macOS

Yksikkö: Gbps.

Taulukot järjestyksessä: jäsentäminen, tarkistussumma, vastaanoton aggregointi ja lähetyksen segmentointi.

| Isäntä | Jäsentäminen |
| --- | ---: |
| local | 736 |
| m2 | 660.5 |

| Isäntä | TCP-tarkistussumma | UDP-tarkistussumma |
| --- | ---: | ---: |
| local | 478.1 | 466.8 |
| m2 | 560.2 | 520.6 |

| Isäntä | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| local | 79.8 | 85.9 |
| m2 | 79.9 | 85.9 |

| Isäntä | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| local | 124.4 | 125.4 |
| m2 | 170.8 | 174.7 |

### Windows

Yksikkö: Gbps.

Taulukot järjestyksessä: jäsentäminen, tarkistussumma, vastaanoton aggregointi ja lähetyksen segmentointi.

| Isäntä | Jäsentäminen |
| --- | ---: |
| warm | 295.2 |
| winyx | 508.4 |

| Isäntä | TCP-tarkistussumma | UDP-tarkistussumma |
| --- | ---: | ---: |
| warm | 213.7 | 38.9 |
| winyx | 198.8 | 199 |

| Isäntä | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| warm | 6.1 | 7.2 |
| winyx | 45.8 | 44.8 |

| Isäntä | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| warm | 12.2 | 17.4 |
| winyx | 98.8 | 99.6 |

### Todellinen verkkokortti

Samalla koneella ja samalla taajuudella parina kerätty; jaetulla isännällä absoluuttiset arvot vaihtelevat ulkoisen kuorman mukana.

Yksiköt: P50/P99 ns, läpimeno Gbps.

#### Linux

| Isäntä | Toteutus | P50 | P99 | Läpimeno |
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

| Isäntä | Toteutus | P50 | P99 | Läpimeno |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |

#### Windows

| Isäntä | Toteutus | P50 | P99 | Läpimeno |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


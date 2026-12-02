Datu jatorrikoak: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), anfitrioi bakoitzeko JSON txosten bat, gertaera guztiak eta harkaitza determinista barne.

### Linux

Unitatea: Gbps.

Taula honek, jarraian, analisia, egiaztapen-batura, jasotze-agragazioa eta bidatze-segmentazioa erakusten ditu. Banaketan, cache-eraso eta aurrera-ezin bi zati hartzen dira.

| Anfitrioi | Analisia |
| --- | ---: |
| 6t | 51.4 |
| c1 | 126.5 |
| c2 | 270.8 |
| c3 | 131 |
| n1 | 307 |
| s1 | 139.7 |
| sea | 297 |

| Anfitrioi | TCP egiaztapena | UDP egiaztapena |
| --- | ---: | ---: |
| 6t | 41.1 | 39.5 |
| c1 | 150.3 | 150 |
| c2 | 143.4 | 120.2 |
| c3 | 162.1 | 153.2 |
| n1 | 193.9 | 199.3 |
| s1 | 189.9 | 182 |
| sea | 133.5 | 114.1 |

| Anfitrioi | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| 6t | 7 | 7.6 |
| c1 | 26.3 | 25.7 |
| c2 | 38.5 | 42.1 |
| c3 | 24.2 | 26.7 |
| n1 | 33.9 | 35.8 |
| s1 | 32.9 | 36.1 |
| sea | 31.2 | 21 |

| Anfitrioi | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| 6t | 16.9 | 19.2 |
| c1 | 75 | 72.7 |
| c2 | 61.5 | 53.6 |
| c3 | 59.1 | 65.8 |
| n1 | 72.5 | 80.2 |
| s1 | 71.2 | 76.3 |
| sea | 68.4 | 71.7 |

| Anfitrioi | Cache-eraso | Aurrera-ezin |
| --- | ---: | ---: |
| 6t | 5.8 | 3.5 |
| c1 | 41.5 | 21.8 |
| c2 | 25.1 | 13.5 |
| c3 | 41.8 | 21.5 |
| n1 | 22.8 | 17.1 |
| s1 | 44.7 | 23.7 |
| sea | 30.7 | 16.6 |

### macOS

Unitatea: Gbps.

Taula honek, jarraian, analisia, egiaztapen-batura, jasotze-agragazioa eta bidatze-segmentazioa erakusten ditu. Banaketan, cache-eraso eta aurrera-ezin bi zati

| Anfitrioi | Analisia |
| --- | ---: |
| local | 736 |
| m2 | 660.5 |

| Anfitrioi | TCP egiaztapena | UDP egiaztapena |
| --- | ---: | ---: |
| local | 478.1 | 466.8 |
| m2 | 560.2 | 520.6 |

| Anfitrioi | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| local | 79.8 | 85.9 |
| m2 | 79.9 | 85.9 |

| Anfitrioi | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| local | 124.4 | 125.4 |
| m2 | 170.8 | 174.7 |

| Anfitrioi | Cache-asmatzea | Aurrizki-hutsegitea |
| --- | ---: | ---: |
| local | 72.5 | 45.9 |
| m2 | 91.8 | 57.3 |

### Windows

Unitatea: Gbps.

Taulen ordena hau da: analisia, egiaztapen-batura, jasotze-agregazioa eta bidalketa-segmentazioa. Banaketan cache-asmatzea eta aurrizki-hutsegitea hartu dira.

| Anfitrioi | Analisia |
| --- | ---: |
| warm | 295.2 |
| winyx | 508.4 |

| Anfitrioi | TCP egiaztapena | UDP egiaztapena |
| --- | ---: | ---: |
| warm | 213.7 | 38.9 |
| winyx | 198.8 | 199 |

| Anfitrioi | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| warm | 6.1 | 7.2 |
| winyx | 45.8 | 44.8 |

| Anfitrioi | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| warm | 12.2 | 17.4 |
| winyx | 98.8 | 99.6 |

| Anfitrioi | Cache-asmatzea | Aurrizki-hutsegitea |
| --- | ---: | ---: |
| warm | 6.8 | 3.8 |
| winyx | 41 | 22.9 |

### Sare-txartel erreala

Datuak makina berean eta maiztasun berean binaka jaso dira; anfitrioi partekatuetan, balio absolutuak kanpoko kargaren arabera fluktuatzen dute.

Unitateak: P50/P99 ns-tan eta emanaldia Gbps-tan.

#### Linux

| Anfitrioi | Inplementazioa | P50 | P99 | Emanaldia |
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

| Anfitrioi | Inplementazioa | P50 | P99 | Emanaldia |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |

#### Windows

| Anfitrioi | Inplementazioa | P50 | P99 | Emanaldia |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


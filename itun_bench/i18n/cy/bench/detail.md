Data crai: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un adroddiad JSON fesul gwesteiwr, yn cynnwys pob senario a bysbrint pendant.

### Linux

Uned: Gbps.

Mae'r tablau, yn eu trefn, yn cwmpasu dosraniad, siecsym, cyfanredu derbyn a segmentu anfon. Mae dargyfeirio'n cymryd dwy eitem, sef trawiad y storfa faich a methu cyfateb y rhagddodiad.

| Gwesteiwr | Dosraniad |
| --- | ---: |
| 6t | 51.4 |
| c1 | 126.5 |
| c2 | 270.8 |
| c3 | 131 |
| n1 | 307 |
| s1 | 139.7 |
| sea | 297 |

| Gwesteiwr | Siecsym TCP | Siecsym UDP |
| --- | ---: | ---: |
| 6t | 41.1 | 39.5 |
| c1 | 150.3 | 150 |
| c2 | 143.4 | 120.2 |
| c3 | 162.1 | 153.2 |
| n1 | 193.9 | 199.3 |
| s1 | 189.9 | 182 |
| sea | 133.5 | 114.1 |

| Gwesteiwr | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| 6t | 7 | 7.6 |
| c1 | 26.3 | 25.7 |
| c2 | 38.5 | 42.1 |
| c3 | 24.2 | 26.7 |
| n1 | 33.9 | 35.8 |
| s1 | 32.9 | 36.1 |
| sea | 31.2 | 21 |

| Gwesteiwr | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| 6t | 16.9 | 19.2 |
| c1 | 75 | 72.7 |
| c2 | 61.5 | 53.6 |
| c3 | 59.1 | 65.8 |
| n1 | 72.5 | 80.2 |
| s1 | 71.2 | 76.3 |
| sea | 68.4 | 71.7 |

| Gwesteiwr | Trawiad y storfa faich | Methu cyfateb y rhagddodiad |
| --- | ---: | ---: |
| 6t | 5.8 | 3.5 |
| c1 | 41.5 | 21.8 |
| c2 | 25.1 | 13.5 |
| c3 | 41.8 | 21.5 |
| n1 | 22.8 | 17.1 |
| s1 | 44.7 | 23.7 |
| sea | 30.7 | 16.6 |

### macOS

Uned: Gbps.

Mae'r tablau, yn eu trefn, yn cwmpasu dosraniad, siecsym, cyfanredu derbyn a segmentu anfon. Mae dargyfeirio'n cymryd dwy eitem, sef trawiad y storfa faich a methu cyfateb y rhagddodiad.

| Gwesteiwr | Dosraniad |
| --- | ---: |
| local | 736 |
| m2 | 660.5 |

| Gwesteiwr | Siecsym TCP | Siecsym UDP |
| --- | ---: | ---: |
| local | 478.1 | 466.8 |
| m2 | 560.2 | 520.6 |

| Gwesteiwr | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| local | 79.8 | 85.9 |
| m2 | 79.9 | 85.9 |

| Gwesteiwr | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| local | 124.4 | 125.4 |
| m2 | 170.8 | 174.7 |

| Gwesteiwr | Trawiad y storfa faich | Methu cyfateb y rhagddodiad |
| --- | ---: | ---: |
| local | 72.5 | 45.9 |
| m2 | 91.8 | 57.3 |

### Windows

Uned: Gbps.

Mae'r tablau, yn eu trefn, yn cwmpasu dosraniad, siecsym, cyfanredu derbyn a segmentu anfon. Mae dargyfeirio'n cymryd dwy eitem, sef trawiad y storfa faich a methu cyfateb y rhagddodiad.

| Gwesteiwr | Dosraniad |
| --- | ---: |
| warm | 295.2 |
| winyx | 508.4 |

| Gwesteiwr | Siecsym TCP | Siecsym UDP |
| --- | ---: | ---: |
| warm | 213.7 | 38.9 |
| winyx | 198.8 | 199 |

| Gwesteiwr | GRO TCP | GRO UDP |
| --- | ---: | ---: |
| warm | 6.1 | 7.2 |
| winyx | 45.8 | 44.8 |

| Gwesteiwr | GSO TCP | GSO UDP |
| --- | ---: | ---: |
| warm | 12.2 | 17.4 |
| winyx | 98.8 | 99.6 |

| Gwesteiwr | Trawiad y storfa faich | Methu cyfateb y rhagddodiad |
| --- | ---: | ---: |
| warm | 6.8 | 3.8 |
| winyx | 41 | 22.9 |

### Cardiau rhwydwaith go iawn

Casglwyd y mesuriadau'n barau ar yr un peiriant ac ar yr un amledd; mae gwerthoedd absoliwt ar westeiwyr a rennir yn amrywio gyda llwyth allanol.

Unedau: ns ar gyfer P50/P99, a Gbps ar gyfer trwybwn.

#### Linux

| Gwesteiwr | Gweithrediad | P50 | P99 | Trwybwn |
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

| Gwesteiwr | Gweithrediad | P50 | P99 | Trwybwn |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |

#### Windows

| Gwesteiwr | Gweithrediad | P50 | P99 | Trwybwn |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


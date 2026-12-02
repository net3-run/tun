Původní data: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), jeden JSON report pro každý hostitel, obsahující všechny scénáře a deterministické otisky.

### Fyzické síťové adaptéry

Párový sběr na stejném hostiteli a stejné frekvenci; absolutní hodnoty na sdíleném hostiteli kolísají podle externí zátěže.

Jednotky: P50/P99 v ns, propustnost v Gbps.

#### Linux

| Hostitel | Implementace | P50 | P99 | Propustnost |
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


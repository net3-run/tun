Původní data: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), jeden JSON report pro každý host, obsahující všechny scénáře a deterministické otisky.

### Skutečná síťová karta

Sběr ve dvojicích na stejném hostu při stejné frekvenci; absolutní hodnoty na sdíleném hostu kolísají s vnější zátěží.

Jednotky: P50/P99 v ns, propustnost v Gbps.

#### Windows

| Host | Implementace | P50 | P99 | Propustnost |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


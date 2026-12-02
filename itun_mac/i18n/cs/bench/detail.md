Původní data: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), na každém hostiteli jeden JSON report, obsahující všechny scénáře a deterministické otisky.

### Skutečná NIC

Párové měření na stejném hostiteli za stejné frekvence; absolutní hodnoty na sdíleném hostiteli se s externí zátěží pohybují.

Jednotky: P50/P99 v ns, propustnost v Gbps.

#### macOS

| Hostitel | Implementace | P50 | P99 | Propustnost |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


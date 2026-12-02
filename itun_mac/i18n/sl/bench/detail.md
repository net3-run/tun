Izvorni podatki: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), po en JSON poročilo na gostitelja, z vsemi scenami in determinističnimi prstnimi odtisi.

### Resnične mrežne kartice

Zajem v parih na istem stroju in isti frekvenci; absolutne vrednosti na skupnem gostitelju nihanjo glede na zunanje obremenitve.

Jednostke: P50/P99 v ns, prepustnost v Gbps.

#### macOS

| Gostitelj | Implementacija | P50 | P99 | Prepustnost |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


Izvorni podaci: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), jedan JSON izvještaj po hostu, sa svim scenarijima i determinističkim otiscima.

### Stvarna mrežna kartica

Parno uzorkovanje na istom hostu pri istoj frekvenciji; apsolutne vrijednosti na dijeljenom hostu variraju ovisno o vanjskom opterećenju.

Jedinice: P50/P99 u ns, propusnost u Gbps.

#### macOS

| Host | Implementacija | P50 | P99 | Propusnost |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


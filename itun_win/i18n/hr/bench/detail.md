Izvorni podaci: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), jedan JSON izveštaj po domaćem računalu, sa svim scenarijima i determinističkim otiskovima.

### Fizičke mrežne kartice

Parni uzorak na istom domaćem računalu pri istoj učestalosti; apsolutne vrijednosti na dijeljenom domaćem računalu variraju s vanjskim opterećenjem.

Jedinice: P50/P99 u ns, propusnost u Gbps.

#### Windows

| Domaći računal | Implementacija | P50 | P99 | Propusnost |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


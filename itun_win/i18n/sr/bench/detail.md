Originalni podaci: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), jedan JSON izveštaj po domaćinu, sa svim scenarijima i determinističkim otiscima.

### Fizička mrežna kartica

Uzorci se prikupljaju upareno, na istom domaćinu i istoj frekvenciji; apsolutne vrednosti na podeljenom domaćinu fluktuiraju sa spoljašnjim opterećenjem.

Jedinice: P50/P99 u ns, protok u Gbps.

#### Windows

| Domaćin | Implementacija | P50 | P99 | Protok |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


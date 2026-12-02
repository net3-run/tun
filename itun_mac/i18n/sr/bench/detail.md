Sirovi podaci: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), po domaćinu po jedan JSON izveštaj, sa svim scenarijima i determinističkim otiscima.

### Stvarna mrežna kartica

Skuplja se u parovima na istom domaćinu i istoj frekvenciji; apsolutne vrednosti na deljenom domaćinu variraju u zavisnosti od spoljašnjeg opterećenja.

Jedinice: P50/P99 u ns, propusnost u Gbps.

#### macOS

| Domaćin | Implementacija | P50 | P99 | Propusnost |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


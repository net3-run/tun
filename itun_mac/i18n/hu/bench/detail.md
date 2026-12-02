Nyers adatok: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), házigénként egy JSON-jelentés, amely minden szcenát és determinisztikus ujjlenyomatot tartalmaz.

### Valódi hálózati kártya

Ugyanazon gépen, ugyanazon frekvencián páros mérés; a közös házigépen az abszolút értékek a külső terhelés változásai miatt ingadozhatnak.

Egységek: P50/P99 ns-ben, sávszélesség Gbps-ben.

#### macOS

| Házigépezet | Implementáció | P50 | P99 | Sávszélesség |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


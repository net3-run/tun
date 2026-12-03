Nyers adatok: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), minden hostra egy JSON-jelentés, az összes jelenettel és a determinisztikus ujjnyommal.

### Valódi hálózati kártya

Ugyanazon gépen, ugyanazon órajelre párral mérve; megosztott hoston az abszolút értékek a külső terheléssel ingadoznak.

Egységek: P50/P99 ns-ben, átviteli teljesítmény Gbps-ben.

#### Windows

| Host | Implementáció | P50 | P99 | Átviteli teljesítmény |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


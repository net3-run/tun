Pôvodné dáta: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), jeden JSON report pre každý hostiteľ, obsahujúci všetky scény a deterministické odtlačky.

### Skutočná síťová karta

Zdvojové meranie na rovnakom hostiteľovi a rovnakej frekvencii; absolútne hodnoty na zdieľaných hostiteľoch kolísajú v závislosti od vonkajšieho zaťaženia.

Jednotky: P50/P99 v ns, priepustnosť v Gbps.

#### Windows

| Hostiteľ | Implementácia | P50 | P99 | Priepustnosť |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


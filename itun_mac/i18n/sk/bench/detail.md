Pôvodné dáta: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), jeden JSON report na každý host, vč. všetkých scenárov a deterministických otlačkov.

### Skutočná sieťová karta

Zber vo dvojiciach na rovnakom hostovi pri rovnakej frekvencii; absolútne hodnoty na zdieľanom hostovi sa pohybujú s vonkajšou záťažou.

Jednotky: P50/P99 v ns, prietok v Gbps.

#### macOS

| Host | Implementácia | P50 | P99 | Prietok |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


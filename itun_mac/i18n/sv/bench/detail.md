Rådata: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), en JSON-rapport per värd, med alla scenarion och deterministiska fingeravtryck.

### Verkliga nätverkskort

Parvis insamling på samma maskin vid samma frekvens; absoluta värden på delade värdar varierar med extern belastning.

Enheter: P50/P99 i ns, genomströmning i Gbps.

#### macOS

| Värd | Implementering | P50 | P99 | Genomströmning |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


Rådata: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), en JSON-rapport per värd, med alla scenarier och deterministiska fingeravtryck.

### Verkliga nätverkskort

Parvis insamling på samma maskin och frekvens; absoluta värden på delade värdar fluktuerar med extern last.

Enheter: P50/P99 i ns, genomsats i Gbps.

#### Windows

| Värd | Implementation | P50 | P99 | Genomsats |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


Rådata: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), én JSON-rapport pr. vært, inkl. alle scenarier og deterministiske fingeraftryk.

### Fysisk netkort

Parvis opsamling på samme vært med samme frekvens; absolutte værdier på delte værter svinger med eksterne belastninger.

Enhed: P50/P99 i ns, gennemstrømning i Gbps.

#### macOS

| Vært | Implementation | P50 | P99 | Gennemstrømning |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


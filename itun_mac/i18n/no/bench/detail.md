Rådata: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), én JSON-rapport per vert, med alle scenarier og deterministiske avtrykk.

### Reelt nettverkskort

Parvis innsamling på samme vert og samme frekvens; absolutte verdier på delte vertsystemer svinger med ekstern last.

Enheter: P50/P99 i ns, gjennomputt i Gbps.

#### macOS

| Vert | Implementering | P50 | P99 | Gjennomputt |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


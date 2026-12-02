Rådata: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), éin JSON-rapport per vert, inneheldande alle scenario og deterministiske fingeravtrykk.

### Ekte nettverkskort

Innsamling i par på same vert ved same frekvens; absolutte verdiar på delte vertar vil variere med ytre last.

Einingar: P50/P99 i ns, gjennomsetjing i Gbps.

#### macOS

| Vert | Implementering | P50 | P99 | Gjennomsetjing |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


Rådata: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), én JSON-rapport per vert, med alle scenarioer og deterministiske fingeravtrykk.

### Ekte nettvertkort

Parsamling på samme vert og frekvens; absolutte verdier på delte vertere svinger med ekstern belastning.

Enheter: P50/P99 i ns, gjennomstrømning i Gbps.

#### Windows

| Vert | Implementering | P50 | P99 | Gjennomstrømning |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


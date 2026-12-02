Rådata: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), én JSON-rapport per vert, med alle scenarier og deterministiske fingeravtrykk.

### Ekte nettverkskort

Parvis innsamling på samme vert og samme frekvens; absolutte verdier på delt vert vil variere med ekstern belastning.

Enheter: P50/P99 i ns, gjennomstrømning i Gbps.

#### Linux

| Vert | Implementering | P50 | P99 | Gjennomstrømning |
| --- | --- | ---: | ---: | ---: |
| c2 | itun+vnet_hdr | 10316.6 | 16149.3 | 1.94 |
| c2 | itun | 9896.1 | 17775.7 | 2.02 |
| c2 | tun-rs | 10048.8 | 13034.6 | 1.99 |
| n1 | itun+vnet_hdr | 9811.4 | 10988.4 | 2.04 |
| n1 | itun | 9275.2 | 10709.5 | 2.15 |
| n1 | tun-rs | 7509.7 | 9783.7 | 2.66 |
| sea | itun+vnet_hdr | 7935.6 | 9730.8 | 2.52 |
| sea | itun | 8440.7 | 10234.2 | 2.37 |
| sea | tun-rs | 10708.9 | 16160.1 | 1.86 |


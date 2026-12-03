Rådata: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), éin JSON-rapport per vert, med alle scenarier og deterministiske fingaravtrykk.

### Rihtige nettverkskort

Parvis innsamling på same maskin og same frekvens; absolute verdiar på delte vertar svingar med ytre last.

Einings: P50/P99 i ns, gjennomstrøyming i Gbps.

#### Windows

| Vert | Implementering | P50 | P99 | Gjennomstrøyming |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


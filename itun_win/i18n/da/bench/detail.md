Rådata: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), ét JSON-rapport pr. vært, med alle scenerier og deterministiske fingeraftryk.

### Rigtigt netkort

Parvis optaget på samme vært ved samme frekvens; absolutte værdier på delte værter svinger med eksterne belastninger.

Enheder: P50/P99 er i ns, gennemsætning er i Gbps.

#### Windows

| Vært | Implementering | P50 | P99 | Gennemsætning |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


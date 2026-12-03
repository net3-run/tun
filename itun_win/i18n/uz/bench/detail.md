Dastlabki ma'lumotlar: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), har bir host uchun bitta JSON hisobot, barcha senariyalar va deterministik barmoq izlarini o'z ichiga oladi.

### Haqiqiy tarmoq interfeysi

Bir xil hostda, bir xil chastota bo'yicha juftlab to'planadi; ummumiy hostlardagi mutlaq qiymatlar tashqi yuk tufayli tebranib turadi.

Birligi: P50/P99 — ns, oqim hajmi — Gbps.

#### Windows

| Host | Implementatsiya | P50 | P99 | Oqim hajmi |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


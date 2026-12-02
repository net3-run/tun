Əsas məlumatlar: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), hər host üçün bir JSON hesabatı, bütün senarilər və deterministik parmak izləri daxildir.

### Həqiqi NIC

Eyni hostda eyni tezlikdə cüt halında toplanır; paylaşılan hostda mütləq qiyyətlər xarici yüklə dəyişə bilər.

Vahidlər: P50/P99 — ns, ötürmə — Gbps.

#### macOS

| Host | Realizasiya | P50 | P99 | Ötürmə |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


Ham veriler: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), her ana bilgisayar için bir JSON raporu, tüm senaryoları ve deterministik parmak izlerini içerir.

### Gerçek ağ kartı

Aynı makinede, aynı frekansta eşli toplama; paylaşılan ana makinelerde mutlak değerler dış yüke göre değişir.

Birimler: P50/P99 ns, giriş-çıkış Gbps.

#### macOS

| Host | Uygulama | P50 | P99 | Giriş-çıkış |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


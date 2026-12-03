Ham veri: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), her ana bilgisayar başına bir JSON raporu, tüm senaryoları ve deterministik parmak izlerini içerir.

### Gerçek ağ kartı

Aynı makinede, aynı frekansta eşli ölçüm; paylaşılan makinede mutlak değerler dış yüke bağlı olarak dalgalanır.

Birimler: P50/P99 ns, giriş-çıkış Gbps.

#### Windows

| Ana bilgisayar | Uygulama | P50 | P99 | Giriş-çıkış |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


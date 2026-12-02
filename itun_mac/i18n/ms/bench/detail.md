Data asal：[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data)，satu laporan JSON setiap hos，mengandungi semua senario dan cap jari deterministik。

### Kad rangkaian fizikal

Pengumpulan berpasangan pada hos dan frekuensi yang sama; nilai mutlak pada hos berkongsi akan berfluktuasi mengikut beban luaran.

Unit: P50/P99 dalam ns, throughput dalam Gbps.

#### macOS

| Hos | Implementasi | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


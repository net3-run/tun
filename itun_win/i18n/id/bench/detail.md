Data mentah: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), satu laporan JSON per host, mencakup semua skenario dan sidik jari deterministik.

### NIC fisik

Pengambilan data berpasangan pada host dan frekuensi yang sama; nilai absolut di host bersama akan berfluktuasi mengikuti beban eksternal.

Satuan: P50/P99 dalam ns, throughput dalam Gbps.

#### Windows

| Host | Implementasi | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


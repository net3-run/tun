Data mentah: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), satu laporan JSON per host, mencakup semua skenario dan fingerprint deterministik.

### NIC Nyata

Pengambilan data berpasangan pada mesin dan frekuensi yang sama; nilai absolut di host bersama akan berfluktuasi sesuai beban eksternal.

Satuan: P50/P99 dalam ns, throughput dalam Gbps.

#### macOS

| Host | Implementasi | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


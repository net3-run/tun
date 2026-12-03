Data mentah: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), satu laporan JSON untuk setiap pelayan, mengandungi semua senario dan cap jari deterministik.

### Kad rangkaian sebenar

Pengumpulan berpasangan pada mesin dan frekuensi yang sama; nilai mutlak pada pelayan bersama akan berfluktuasi mengikut beban luaran.

Unit: P50/P99 ialah ns, lewat gigitan ialah Gbps.

#### Windows

| Pelayan | Implementasi | P50 | P99 | Lewat gigitan |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


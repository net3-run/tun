Mencakup 11 host; throughput rata-rata geometris pemrosesan paket sebesar 80.82 Gbps, throughput rata-rata geometris loopback end-to-end sebesar 47.79 Gbps.

![Perbandingan throughput loopback end-to-end antar-host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Satuan: Gbps; untuk pemrosesan paket, rata-rata geometris diambil dari seluruh skenario pemrosesan paket; untuk steering, rata-rata geometris diambil dari dua skenario.

| Host | Platform | Pemrosesan Paket | Steering | Loopback |
| --- | --- | ---: | ---: | ---: |
| 6t | linux/aarch64 | 20.34 | 4.50 | 14.59 |
| c1 | linux/x86_64 | 72.48 | 30.11 | 69.79 |
| c2 | linux/x86_64 | 82.00 | 18.43 | 53.65 |
| c3 | linux/x86_64 | 69.92 | 29.99 | 34.07 |
| local | macos/aarch64 | 209.25 | 57.67 | 149.80 |
| m2 | macos/aarch64 | 234.91 | 72.54 | 87.68 |
| n1 | linux/aarch64 | 97.50 | 19.71 | 64.93 |
| s1 | linux/x86_64 | 84.67 | 32.59 | 39.83 |
| sea | linux/x86_64 | 75.91 | 22.58 | 64.12 |
| warm | windows/aarch64 | 30.20 | 5.09 | 8.07 |
| winyx | windows/x86_64 | 122.16 | 30.65 | 90.79 |

Pada NIC fisik yang dipasangkan dengan tun-rs di host yang sama, rasio percepatan rata-rata geometris untuk 5 host adalah 1.00 kali.

![Perbandingan throughput NIC fisik antar-host (itun dan tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Satuan: Gbps; rasio percepatan adalah rasio throughput itun terhadap tun-rs, di mana nilai >1 menunjukkan itun lebih cepat.

| Host | Platform | itun | tun-rs | Rasio Percepatan |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Rata-rata Geometris | - | - | - | 1.00 |

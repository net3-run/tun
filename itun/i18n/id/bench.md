Mencakup 11 host; rata-rata geometris throughput pipeline loopback end-to-end adalah 47,79 Gbps.

Di NIC asli, dipasangkan dengan tun-rs pada host yang sama, rasio akselerasi rata-rata geometris untuk 5 host adalah 1,00 kali.

![Perbandingan throughput loopback end-to-end tiap host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Perbandingan throughput NIC asli tiap host (itun vs tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Satuan: Gbps; rasio akselerasi adalah rasio throughput itun terhadap tun-rs, lebih besar dari 1 berarti itun lebih cepat.

| Host | Platform | itun | tun-rs | Rasio Akselerasi |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Rata-rata Geometris | - | - | - | 1,00 |

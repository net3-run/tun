Merangkumi 11 hos; throughput purata geometri paip loop hujung-ke-hujung ialah 47.79 Gbps.

Dipadankan dengan tun-rs pada hos yang sama menggunakan NIC sebenar, nisbah pecutan purata geometri bagi 5 hos ialah 1.00 kali.

![Perbandingan throughput loop hujung-ke-hujung setiap hos](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Perbandingan throughput NIC sebenar setiap hos (itun dan tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unit: Gbps; nisbah pecutan ialah nisbah throughput itun terhadap tun-rs, nilai melebihi 1 bermaksud itun lebih pantas.

| Hos | Platform | itun | tun-rs | Nisbah Pecutan |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Purata Geometri | - | - | - | 1.00 |

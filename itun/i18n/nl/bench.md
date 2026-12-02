Dekt 11 hosts; de geometrische gemiddelde throughput van de end-to-end loopback-pipeline is 47,79 Gbps.

Met een echte NIC, gepaard op dezelfde host als tun-rs, is de geometrisch gemiddelde versnelling over 5 hosts 1,00×.

![Einde-tot-einde loopback-throughputvergelijking per host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Echte NIC-throughputvergelijking per host (itun vs. tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Eenheid: Gbps; de versnelling is de verhouding van de itun- tot de tun-rs-throughput, groter dan 1 betekent dat itun sneller is.

| Host | Platform | itun | tun-rs | Versnelling |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrisch gemiddelde | - | - | - | 1,00 |

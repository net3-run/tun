Saklaw ng 11 host; ang geometric mean throughput ng packet processing ay 80.82 Gbps, at ang geometric mean throughput ng end-to-end loopback ay 47.79 Gbps.

![Paghahambing ng end-to-end loopback throughput sa bawat host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Yunit: Gbps; ang geometric mean ng packet processing ay nakuha mula sa lahat ng packet processing scenario, ang geometric mean ng traffic splitting ay nakuha mula sa dalawang scenario.

| Host | Platform | Packet Processing | Traffic Splitting | Loopback |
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

Sa real network interface card, pinare-pair sa tun-rs sa parehong host; ang geometric mean speedup ng 5 host ay 1.00x.

![Paghahambing ng real NIC throughput sa bawat host (itun vs tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Yunit: Gbps; ang speedup ratio ay ang ratio ng throughput ng itun at tun-rs; kung mas malaki kaysa 1, nangangahulugang mas mabilis ang itun.

| Host | Platform | itun | tun-rs | Speedup Ratio |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometric Mean | - | - | - | 1.00 |

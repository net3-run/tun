Saklaw ng 11 host; ang geometric mean throughput ng end-to-end loopback pipeline ay 47.79 Gbps.

Sa real NIC, naka-pair ang itun at tun-rs sa iisang host; ang geometric mean speedup ratio ng 5 host ay 1.00x.

![Paghahambing ng end-to-end loopback throughput bawat host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Paghahambing ng real NIC throughput bawat host (itun at tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unit: Gbps; ang speedup ratio ay ang ratio ng throughput ng itun at tun-rs, kung mas malaki sa 1, mas mabilis ang itun.

| Host | Platform | itun | tun-rs | Speedup ratio |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometric mean | - | - | - | 1.00 |

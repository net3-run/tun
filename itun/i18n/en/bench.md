Covers 11 hosts; the geometric mean throughput of the end-to-end loopback pipeline is 47.79 Gbps.

On real NICs, paired with tun-rs on the same host, the geometric-mean speedup across 5 hosts is 1.00×.

![End-to-end loopback throughput comparison across hosts](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Real NIC throughput comparison across hosts (itun vs. tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unit: Gbps; speedup is the throughput ratio of itun to tun-rs, values > 1 indicate itun is faster.

| Host | Platform | itun | tun-rs | Speedup |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometric Mean | - | - | - | 1.00 |

The 3 hosts on this platform run tun-rs on the same machine; the geometric mean speedup is 1.01×.

![Linux physical NIC throughput comparison (itun vs. tun-rs)](https://x-0.kdns.fr/KhtlioZcxC8KL3YLSWKjtinJQLCFXCGULRLjVFoiF0w)

Unit: Gbps; speedup is the throughput ratio of itun to tun-rs, where a value greater than 1 indicates itun is faster.

| Host | itun | tun-rs | Speedup |
| --- | ---: | ---: | ---: |
| c2 | 2.02 | 1.99 | 1.02 |
| n1 | 2.15 | 2.66 | 0.81 |
| sea | 2.37 | 1.86 | 1.27 |
| Geometric Mean | - | - | 1.01 |

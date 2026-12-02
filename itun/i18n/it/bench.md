Copre 11 host; il throughput medio geometrico della pipeline di loop end-to-end è di 47,79 Gbps.

Sul NIC reale, accoppiato con tun-rs sullo stesso host, il rapporto di accelerazione medio geometrico su 5 host è di 1,00.

![Confronto del throughput di loop end-to-end per host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Confronto del throughput sul NIC reale per host (itun e tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unità: Gbps; il rapporto di accelerazione è il rapporto tra il throughput di itun e tun-rs, un valore superiore a 1 indica che itun è più veloce.

| Host | Piattaforma | itun | tun-rs | Rapporto di accelerazione |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Media geometrica | - | - | - | 1,00 |

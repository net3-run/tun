Copre 11 host; il throughput medio geometrico per l'elaborazione pacchetti è 80.82 Gbps, quello per il loopback end-to-end è 47.79 Gbps.

![Confronto del throughput di loopback end-to-end per host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Unità: Gbps; per l'elaborazione pacchetti si considera il valore medio geometrico di tutti gli scenari, per la distribuzione traffico si considera il valore medio geometrico dei due scenari.

| Host | Piattaforma | Elaborazione pacchetti | Distribuzione traffico | Loopback |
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

Sul NIC reale, abbinato a tun-rs sullo stesso host, il fattore di accelerazione medio geometrico sui 5 host è 1.00.

![Confronto del throughput su NIC reali per host (itun e tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unità: Gbps; il fattore di accelerazione è il rapporto tra i throughput di itun e tun-rs, un valore >1 indica che itun è più veloce.

| Host | Piattaforma | itun | tun-rs | Fattore di accelerazione |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Medio geometrico | - | - | - | 1.00 |

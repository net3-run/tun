Acoperă 11 gazde; throughput-ul geometric mediu pentru procesarea pachetelor este de 80.82 Gbps, iar throughput-ul geometric mediu end-to-end pentru buclă este de 47.79 Gbps.

![Comparație a throughput-ului de buclă end-to-end între gazde](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Unitate: Gbps; pentru procesarea pachetelor se ia media geometrică a tuturor scenariilor de procesare a pachetelor, iar pentru distribuire media geometrică a celor două scenarii.

| Gazdă | Platformă | Procesare pachete | Distribuire | Buclă |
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

Pe plăci de rețea fizice, în pereche cu tun-rs pe același computer, raportul de accelerare mediu geometric pentru 5 gazde este de 1,00 ori.

![Comparație a throughput-ului pe plăci de rețea fizice între gazde (itun și tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unitate: Gbps; raportul de accelerare este raportul dintre throughput-ul itun și tun-rs, o valoare mai mare decât 1 indică faptul că itun este mai rapid.

| Gazdă | Platformă | itun | tun-rs | Raport de accelerare |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Media geometrică | - | - | - | 1.00 |

Obuhvaćeno je 11 hostova; geometrijska sredina propusnosti obrade paketa iznosi 80,82 Gbps, a geometrijska sredina end-to-end loopback propusnosti 47,79 Gbps.

![Usporedba end-to-end loopback propusnosti po hostovima](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Jedinica: Gbps; obrada paketa uzima geometrijsku sredinu svih scenarija obrade paketa, a podjela prometa geometrijsku sredinu dvaju scenarija.

| Host | Platforma | Obrada paketa | Podjela prometa | Loopback |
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

Na stvarnim mrežnim karticama, u uparivanju s tun-rs na istom računalu, geometrijska sredina ubrzanja za 5 hostova iznosi 1,00×.

![Usporedba propusnosti stvarnih mrežnih kartica po hostovima (itun i tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Jedinica: Gbps; ubrzanje je omjer propusnosti itun i tun-rs; vrijednost veća od 1 znači da je itun brži.

| Host | Platforma | itun | tun-rs | Ubrzanje |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrijska sredina | - | - | - | 1,00 |

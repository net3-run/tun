Zahŕňa 11 hostiteľov; geometrický priemer priepustnosti spracovania paketov je 80,82 Gbps a geometrický priemer priepustnosti end-to-end loopback je 47,79 Gbps.

![Porovnanie priepustnosti end-to-end loopback jednotlivých hostiteľov](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Jednotka: Gbps; pre spracovanie paketov sa používa geometrický priemer všetkých scenárov spracovania paketov, pre distribúciu toku geometrický priemer dvoch scenárov.

| Hostiteľ | Platforma | Spracovanie paketov | Distribúcia toku | Loopback |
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

Pri spárovaní s tun-rs na tom istom stroji s fyzickou sieťovou kartou je geometrický priemer zrýchlenia pre 5 hostiteľov 1,00×.

![Porovnanie priepustnosti jednotlivých hostiteľov cez fyzickú sieťovú kartu (itun a tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Jednotka: Gbps; pomer zrýchlenia je podiel priepustnosti itun a tun-rs, hodnota väčšia ako 1 znamená, že itun je rýchlejší.

| Hostiteľ | Platforma | itun | tun-rs | Pomer zrýchlenia |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrický priemer | - | - | - | 1,00 |

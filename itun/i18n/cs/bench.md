Pokrývá 11 hostitelů; geometrický průměr propustnosti end-to-end smyčkového potrubí je 47,79 Gbps.

Na skutečných síťových kartách spárované s tun-rs na stejném hostiteli; geometrický průměr poměru urychlení pro 5 hostitelů je 1,00.

![Srovnání end-to-end smyčkové propustnosti na jednotlivých hostitelích](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Srovnání propustnosti skutečných síťových karet na jednotlivých hostitelích (itun a tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Jednotka: Gbps; poměr urychlení je poměr propustnosti itun k tun-rs, hodnota vyšší než 1 znamená, že itun je rychlejší.

| Hostitel | Platforma | itun | tun-rs | Poměr urychlení |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrický průměr | - | - | - | 1,00 |

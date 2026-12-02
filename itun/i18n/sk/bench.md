Pokrýva 11 hostí; geometrický priemer prostupnosti end-to-end loopback pipeline je 47,79 Gbps.

Na skutočných sieťových kartách, sparených s tun-rs na rovnakom hostovi, je geometrický priemer zrýchlenia pre 5 hostí 1,00×.

![Porovnanie end-to-end loopback prostupnosti podľa hosta](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Porovnanie prostupnosti skutočných sieťových kariet podľa hosta (itun a tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Jednotka: Gbps; zrýchlenie je pomer prostupnosti itun k tun-rs, hodnota vyššia ako 1 znamená, že itun je rýchlejší.

| Host | Platforma | itun | tun-rs | Zrýchlenie |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrický priemer | - | - | - | 1,00 |

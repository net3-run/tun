Obuhvaća 11 domaćina; geometrijski prosjek propusne sposobnosti end-to-end petlje iznosi 47,79 Gbps.

Na stvarnim mrežnim karticama, upareno s tun-rs na istom stroju; geometrijski prosjek ubrzanja za 5 domaćina iznosi 1,00.

![Usporedba end-to-end propusne sposobnosti petlje po domaćinu](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Usporedba propusne sposobnosti stvarnih mrežnih kartica po domaćinu (itun i tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Jedinica: Gbps; omjer ubrzanja predstavlja omjer propusne sposobnosti itun i tun-rs, vrijednost veća od 1 označava da je itun brži.

| Domaćin | Platforma | itun | tun-rs | Omjer ubrzanja |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrijski prosjek | - | - | - | 1,00 |

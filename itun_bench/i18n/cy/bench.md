Yn cwmpasu 11 o westeiwyr; y trwybwn cymedrig geometrig prosesu pecynnau yw 80.82 Gbps, a thrwybwn cymedrig geometrig dolen ôl pen-i-ben yw 47.79 Gbps.

![Cymharu trwybwn dolen ôl pen-i-ben pob gwesteiwr](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Uned: Gbps; ar gyfer prosesu pecynnau, cymerir cymedrig geometrig yr holl senarios prosesu pecynnau, ac ar gyfer dosbarthu traffig, cymerir cymedrig geometrig y ddau senario.

| Gwesteiwr | Platfform | Prosesu pecynnau | Dosbarthu traffig | Dolen ôl |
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

Wrth eu paru â tun-rs ar yr un peiriant ar gerdyn rhwydwaith go iawn, mae cymhareb cyflymu cymedrig geometrig y 5 gwesteiwr yn 1.00×.

![Cymharu trwybwn cardiau rhwydwaith go iawn pob gwesteiwr (itun a tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Uned: Gbps; y gymhareb cyflymu yw cymhareb trwybwn itun i tun-rs, ac mae gwerth sy'n fwy nag 1 yn golygu bod itun yn gyflymach.

| Gwesteiwr | Platfform | itun | tun-rs | Cymhareb cyflymu |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Cymedrig geometrig | - | - | - | 1.00 |

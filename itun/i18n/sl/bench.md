Zajetih je 11 gostiteljev; geometrična srednja vrednost prepustnosti povratnega voda od konca do konca znaša 47.79 Gbps.

Pri uporabi dejanskih mrežnih kartic in parjenju s tun-rs na istem gostitelju geometrična srednja vrednost faktorja pospešitve na 5 gostiteljih znaša 1.00.

![Primerjava prepustnosti povratne zanke od konca do konca po gostiteljih](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Primerjava prepustnosti dejanskih mrežnih kartic po gostiteljih (itun in tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Enota: Gbps; faktor pospešitve je razmerje med prepustnostjo itun in tun-rs, vrednost, večja od 1, pa pomeni, da je itun hitrejši.

| Gostitelj | Platforma | itun | tun-rs | Faktor pospešitve |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrična srednja vrednost | - | - | - | 1.00 |

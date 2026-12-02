Nær yfir 11 hýsitölvur; geómetrískt meðaltal gegnumstreymis pakkaúrvinnslu er 80.82 Gbps, geómetrískt meðaltal gegnumstreymis enda-til-enda lykkju er 47.79 Gbps.

![Samanburður á enda-til-enda lúpagagnflæði yfir alla höfundar](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Eining: Gbps; pökkun tekur geómetrískt meðaltal allra pökkunartilvillna, umleiðsla tekur geómetrískt meðaltal tveggja tilvillna.

| Höfundur | Gagngrunnur | Pökkun | Umleiðsla | Lúpa |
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

Á raunverulegri netgögn, parðað á sömu höfundi og tun-rs, er geómetrískt meðaltal hraðaukkunar á 5 höfundum 1.00×.

![Samanburður á gagnflæði raunverulegra netgagna yfir alla höfundar (itun og tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Eining: Gbps; hraðaukkun er hlutfall gagnflæðis milli itun og tun-rs, stærri en 1 gefur til kynna að itun sé hraðari.

| Höfundur | Gagngrunnur | itun | tun-rs | Hraðaukkun |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geómetrískt meðaltal | - | - | - | 1.00 |

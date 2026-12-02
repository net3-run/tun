Dekkjer 11 vertar; gjennomstrøyminga for pakkehandsaming er 80.82 Gbps i geometrisk gjennomsnitt, og gjennomstrøyminga for ende-til-ende-tilbakesløyfe er 47.79 Gbps i geometrisk gjennomsnitt.

![Samanlikning av ende-til-ende-tilbakesløyfe-gjennomstrøyming per vert](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Eining: Gbps; pakkehandsaming nyttar geometrisk gjennomsnitt for alle pakkehandsamingstilfelle, splitting nyttar geometrisk gjennomsnitt for to scenario.

| Vert | Plattform | Pakkehandsaming | Splitting | Tilbakesløyfe |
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

På fysiske nettverkskort, para saman med tun-rs på same maskin, er det geometriske gjennomsnittet av akselerasjonsforholdet for 5 vertar 1.00 gonger.

![Samanlikning av gjennomstrøyming på fysiske nettverkskort per vert (itun og tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Eining: Gbps; akselerasjonsforholdet er tilhøvet mellom gjennomstrøyminga til itun og tun-rs; større enn 1 tyder at itun er raskare.

| Vert | Plattform | itun | tun-rs | Akselerasjonsforhold |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrisk gjennomsnitt | - | - | - | 1.00 |

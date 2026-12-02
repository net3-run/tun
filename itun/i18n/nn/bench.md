Deckkjer 11 vertskarar; den geometrisk gjennomsnittlege gjennomstrøminga for ende-til-ende ringrørs-pipe er 47,79 Gbps.

Med ekte nettverkskort, paring med tun-rs på same maskin; den geometrisk gjennomsnittlege hastigheitsfaktoren for 5 vertskarar er 1,00 gonger.

![Samanlikning av ende-til-ende ringrørs-gjennomstrøming for kvar vertskar](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Samanlikning av gjennomstrøming med ekte nettverkskort for kvar vertskar (itun og tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Eining: Gbps; hastigheitsfaktoren er forholdet mellom itun- og tun-rs-gjennomstrøming, større enn 1 tyder at itun er raskare.

| Vertskar | Plattform | itun | tun-rs | Hastigheitsfaktor |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrisk gjennomsnitt | - | - | - | 1,00 |

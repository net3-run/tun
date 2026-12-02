Dekker 11 vertsmaskiner; den geometrisk gjennomsnittlige gjennomputten for slutt-til-slutt-loopback-pipe er 47,79 Gbps.

Med ekte nettverkskort, parret med tun-rs på samme maskin, er den geometrisk gjennomsnittlige hastighetsforholdet for 5 vertsmaskiner 1,00.

![Sammenligning av slutt-til-slutt-loopback-gjennomputt per vertsmaskin](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Sammenligning av gjennomputt med ekte nettverkskort per vertsmaskin (itun og tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Enhet: Gbps; hastighetsforholdet er forholdet mellom itun-gjennomputt og tun-rs-gjennomputt, der en verdi over 1 betyr at itun er raskere.

| Vertsmaskin | Plattform | itun | tun-rs | Hastighetsforhold |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrisk gjennomsnitt | - | - | - | 1,00 |

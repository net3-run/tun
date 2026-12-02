Dækker 11 værter; den geometriske gennemsnitlige gennemsats for end-to-end loopback-pipeline er 47,79 Gbps.

Med fysisk netkort i par med tun-rs på samme maskine er den geometriske gennemsnitlige acceleration for 5 værter 1,00.

![Sammenligning af end-to-end loopback-gennemsats pr. vært](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Sammenligning af fysisk netkortsgennemsats pr. vært (itun og tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Enhed: Gbps; acceleration er forholdet mellem ituns gennemsats og tun-rs' gennemsats, hvor over 1 betyder at itun er hurtigere.

| Vært | Platform | itun | tun-rs | Acceleration |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrisk gennemsnit | - | - | - | 1,00 |

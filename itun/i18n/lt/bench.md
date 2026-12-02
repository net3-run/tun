Apimta 11 pagrindinių kompiuterių; nuo galo iki galo grįžtamojo ryšio konvejerio geometrinis vidutinis pralaidumas – 47.79 Gbps.

Naudojant fizinę tinklo plokštę ir tame pačiame kompiuteryje suporuojant su tun-rs, 5 pagrindinių kompiuterių geometrinis vidutinis pagreitėjimo koeficientas – 1.00 karto.

![Pagrindinių kompiuterių nuo galo iki galo grįžtamojo ryšio pralaidumo palyginimas](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Pagrindinių kompiuterių fizinės tinklo plokštės pralaidumo palyginimas（itun ir tun-rs）](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Matavimo vienetas: Gbps; pagreitėjimo koeficientas yra itun ir tun-rs pralaidumo santykis; didesnis nei 1 reiškia, kad itun yra greitesnis.

| Pagrindinis kompiuteris | Platforma | itun | tun-rs | Pagreitėjimo koeficientas |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrinis vidurkis | - | - | - | 1.00 |

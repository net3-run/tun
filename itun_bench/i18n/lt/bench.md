Apimta 11 mazgų; paketų apdorojimo pralaidumo geometrinis vidurkis yra 80.82 Gbps, o nuo galo iki galo grįžtamojo ryšio pralaidumo geometrinis vidurkis – 47.79 Gbps.

![Įvairių mazgų nuo galo iki galo grįžtamojo ryšio pralaidumo palyginimas](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Vienetai: Gbps; paketų apdorojimo pralaidumui naudojamas visų paketų apdorojimo scenarijų geometrinis vidurkis, o srauto paskirstymo pralaidumui – dviejų scenarijų geometrinis vidurkis.

| Mazgas | Platforma | Paketų apdorojimas | Srauto paskirstymas | Grįžtamasis ryšys |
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

Naudojant realią tinklo plokštę ir lyginant su tun-rs tame pačiame mazge, 5 mazgų spartinimo koeficiento geometrinis vidurkis yra 1.00 karto.

![Įvairių mazgų realių tinklo plokščių pralaidumo palyginimas (itun ir tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Vienetai: Gbps; spartinimo koeficientas yra itun ir tun-rs pralaidumo santykis, o reikšmė, didesnė nei 1, rodo, kad itun yra greitesnis.

| Mazgas | Platforma | itun | tun-rs | Spartinimo koeficientas |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrinis vidurkis | - | - | - | 1.00 |

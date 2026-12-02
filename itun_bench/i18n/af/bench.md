Dek 11 gashere; geometriese gemiddelde deurset vir pakketverwerking is 80.82 Gbps, end-tot-end teruglus se geometriese gemiddelde deurset is 47.79 Gbps.

![Vergelyking van end-tot-end teruglus deurset per gasheer](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Eenheid: Gbps; pakketverwerking neem die geometriese gemiddelde van alle pakketverwerkingscenario's, splitsing neem die geometriese gemiddelde van twee scenario's.

| Gasheer | Platform | Pakketverwerking | Splitsing | Teruglus |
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

Op 'n werklike netwerkkaart gepaar met tun-rs op dieselfde masjien, is die geometriese gemiddelde versnellingverhouding vir 5 gashere 1.00 keer.

![Vergelyking van werklike netwerkkaart deurset per gasheer (itun en tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Eenheid: Gbps; versnellingverhouding is die verhouding van itun en tun-rs se deurset; groter as 1 beteken itun is vinniger.

| Gasheer | Platform | itun | tun-rs | Versnellingverhouding |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometriese gemiddelde | - | - | - | 1.00 |

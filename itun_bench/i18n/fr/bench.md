11 hôtes couverts ; le débit moyen géométrique du traitement des paquets est de 80,82 Gbps, et celui du bouclage de bout en bout de 47,79 Gbps.

![Comparaison du débit de bouclage de bout en bout entre les hôtes](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Unité : Gbps ; le traitement des paquets correspond à la moyenne géométrique de tous les scénarios de traitement des paquets, et la répartition des flux à celle des deux scénarios.

| Hôte | Plateforme | Traitement des paquets | Répartition des flux | Bouclage |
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

Sur des cartes réseau physiques, en appariement avec tun-rs sur la même machine, le facteur d’accélération moyen géométrique pour 5 hôtes est de 1,00.

![Comparaison des débits sur cartes réseau physiques entre les hôtes (itun et tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unité : Gbps ; le facteur d’accélération correspond au rapport du débit d’itun à celui de tun-rs, une valeur supérieure à 1 indiquant qu’itun est plus rapide.

| Hôte | Plateforme | itun | tun-rs | Facteur d’accélération |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Moyenne géométrique | - | - | - | 1,00 |

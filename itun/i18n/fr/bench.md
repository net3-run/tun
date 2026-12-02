11 hôtes couverts ; le débit moyen géométrique de la boucle de test bout en bout est de 47,79 Gbps.

Sur interface réseau physique, appariement sur la même machine avec tun-rs ; le facteur d'accélération moyen géométrique sur 5 hôtes est de 1,00.

![Comparaison des débits de boucle de test bout en bout par hôte](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Comparaison des débits sur interface réseau physique par hôte (itun et tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unité : Gbps ; le facteur d'accélération est le rapport des débits de itun et tun-rs, une valeur supérieure à 1 indique que itun est plus rapide.

| Hôte | Plateforme | itun | tun-rs | Facteur d'accélération |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Moyenne géométrique | - | - | - | 1,00 |

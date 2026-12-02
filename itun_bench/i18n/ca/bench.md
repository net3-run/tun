Cobreix 11 màquines; el rendiment mitjà geomètric del processament de paquets és de 80,82 Gbps, i el rendiment mitjà geomètric del bucle de retorn d'extrem a extrem és de 47,79 Gbps.

![Comparació del rendiment del bucle de retorn d'extrem a extrem per màquina](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Unitats: Gbps; per al processament de paquets, es pren la mitjana geomètrica de tots els escenaris de processament de paquets, i per a la bifurcació, la mitjana geomètrica dels dos escenaris.

| Màquina | Plataforma | Processament de paquets | Bifurcació | Bucle de retorn |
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

Amb targetes de xarxa reals emparellades amb tun-rs a la mateixa màquina, la mitjana geomètrica de la relació d'acceleració de 5 màquines és de 1,00 vegades.

![Comparació del rendiment de les targetes de xarxa reals de cada màquina (itun i tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unitats: Gbps; la relació d'acceleració és el quocient entre el rendiment d'itun i el de tun-rs; un valor superior a 1 indica que itun és més ràpid.

| Màquina | Plataforma | itun | tun-rs | Relació d'acceleració |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Mitjana geomètrica | - | - | - | 1,00 |

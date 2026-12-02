Cobre 11 hosts; o rendemento medio xeométrico do procesamento de paquetes é de 80,82 Gbps e o rendemento medio xeométrico do bucle de ida e volta extremo a extremo é de 47,79 Gbps.

![Comparación do rendemento do bucle de ida e volta extremo a extremo entre hosts](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Unidades: Gbps; o procesamento de paquetes toma a media xeométrica de todos os escenarios de procesamento de paquetes, e a repartición toma a media xeométrica dos dous escenarios.

| Host | Plataforma | Procesamento de paquetes | Repartición | Bucle |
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

Con tarxetas de rede reais emparelladas con tun-rs na mesma máquina, a media xeométrica da relación de aceleración de 5 hosts é de 1,00 veces.

![Comparación do rendemento das tarxetas de rede reais entre hosts (itun e tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unidades: Gbps; a relación de aceleración é o cociente entre o rendemento de itun e o de tun-rs, e un valor maior que 1 indica que itun é máis rápido.

| Host | Plataforma | itun | tun-rs | Relación de aceleración |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Media xeométrica | - | - | - | 1,00 |

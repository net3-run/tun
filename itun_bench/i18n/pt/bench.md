Cobre 11 hosts; a taxa de transferência média geométrica de processamento de pacotes é de 80,82 Gbps e a taxa de transferência média geométrica de loopback ponta a ponta é de 47,79 Gbps.

![Comparação da taxa de transferência de loopback ponta a ponta por host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Unidade: Gbps; processamento de pacotes utiliza a média geométrica de todos os cenários de processamento de pacotes; desvio utiliza a média geométrica dos dois cenários.

| Host | Plataforma | Processamento de pacotes | Desvio | Loopback |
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

Emparelhamento na mesma máquina com tun-rs usando NICs reais; o fator de aceleração médio geométrico de 5 hosts é 1,00.

![Comparação da taxa de transferência em NICs reais por host (itun e tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unidade: Gbps; o fator de aceleração é a razão entre as taxas de transferência de itun e tun-rs; um valor maior que 1 indica que itun é mais rápido.

| Host | Plataforma | itun | tun-rs | Fator de aceleração |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Média geométrica | - | - | - | 1,00 |

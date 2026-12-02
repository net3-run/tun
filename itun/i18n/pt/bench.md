Cobre 11 hosts; a média geométrica do throughput do pipeline de loopback ponta a ponta é de 47,79 Gbps.

Emparelhados no mesmo host com o tun-rs em NICs reais, a média geométrica da aceleração em 5 hosts é de 1,00×.

![Comparação do throughput de loopback ponta a ponta por host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Comparação do throughput em NICs reais por host (itun vs. tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unidade: Gbps; a aceleração é a razão entre o throughput de itun e o de tun-rs; valores maiores que 1 indicam que o itun é mais rápido.

| Host | Plataforma | itun | tun-rs | Aceleração |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Média geométrica | - | - | - | 1,00 |

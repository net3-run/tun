Cobre 11 hosts; o throughput medio xeométrico da canle de bucle de extremo a extremo é de 47.79 Gbps.

Con tarxetas de rede reais, emparellado no mesmo host co tun-rs, o factor medio xeométrico de aceleración en 5 hosts é de 1.00 veces.

![Comparación da taxa de transferencia de bucle de extremo a extremo por host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Comparación da taxa de transferencia con tarxetas de rede reais (itun e tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unidade: Gbps; o factor de aceleración é a razón entre a taxa de transferencia de itun e a de tun-rs, e un valor superior a 1 indica que itun é máis rápido.

| Host | Plataforma | itun | tun-rs | Factor de aceleración |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Media xeométrica | - | - | - | 1.00 |

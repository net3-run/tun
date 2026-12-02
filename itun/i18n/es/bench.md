Cobertura de 11 hosts; el rendimiento medio geométrico del pipeline de loopback de extremo a extremo es de 47.79 Gbps.

Con NIC reales, emparejado con tun-rs en el mismo host, la aceleración media geométrica en 5 hosts es de 1.00x.

![Comparación del rendimiento de loopback de extremo a extremo por host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Comparación del rendimiento con NIC reales por host (itun y tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unidad: Gbps; la aceleración es el cociente entre el rendimiento de itun y el de tun-rs, y un valor mayor que 1 indica que itun es más rápido.

| Host | Plataforma | itun | tun-rs | Aceleración |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Media geométrica | - | - | - | 1.00 |

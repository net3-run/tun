Cubre 11 hosts; la media geométrica del rendimiento en el procesamiento de paquetes es de 80.82 Gbps, y la del loopback de extremo a extremo, de 47.79 Gbps.

![Comparativa del rendimiento de loopback de extremo a extremo entre hosts](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Unidad: Gbps; para el procesamiento de paquetes se toma la media geométrica de todos los escenarios de procesamiento de paquetes, y para la distribución de tráfico, la de los dos escenarios.

| Host | Plataforma | Procesamiento de paquetes | Distribución de tráfico | Loopback |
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

Con NIC reales y emparejado con tun-rs en la misma máquina, la media geométrica del factor de aceleración en 5 hosts es de 1.00×.

![Comparativa del rendimiento con NIC reales entre hosts (itun y tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unidad: Gbps; el factor de aceleración es el cociente entre el rendimiento de itun y el de tun-rs, y un valor superior a 1 indica que itun es más rápido.

| Host | Plataforma | itun | tun-rs | Factor de aceleración |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Media geométrica | - | - | - | 1.00 |

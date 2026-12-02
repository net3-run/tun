Cubre 11 hosts; la media geométrica del rendimiento en los escenarios de procesamiento de paquetes es de 80.82 Gbps.

![Comparación del rendimiento de procesamiento de paquetes de itun_pkt entre los distintos hosts](https://x-0.kdns.fr/dliDANq0uQI0fK28SPwm2k7V2gg0hlNjWSplzzOTJ0I)

Unidad: Gbps; para la suma de comprobación, la agregación de recepción y la segmentación de envío, se toma en cada caso la media geométrica de los dos valores correspondientes a TCP y UDP.

| Host | Plataforma | Análisis | Suma de comprobación |
| --- | --- | ---: | ---: |
| 6t | linux/aarch64 | 51.4 | 40.3 |
| c1 | linux/x86_64 | 126.5 | 150.2 |
| c2 | linux/x86_64 | 270.8 | 131.3 |
| c3 | linux/x86_64 | 131 | 157.6 |
| local | macos/aarch64 | 736 | 472.4 |
| m2 | macos/aarch64 | 660.5 | 540 |
| n1 | linux/aarch64 | 307 | 196.6 |
| s1 | linux/x86_64 | 139.7 | 185.9 |
| sea | linux/x86_64 | 297 | 123.5 |
| warm | windows/aarch64 | 295.2 | 91.2 |
| winyx | windows/x86_64 | 508.4 | 198.9 |

| Host | Plataforma | Agregación de recepción | Segmentación de envío |
| --- | --- | ---: | ---: |
| 6t | linux/aarch64 | 7.3 | 18 |
| c1 | linux/x86_64 | 26 | 73.8 |
| c2 | linux/x86_64 | 40.3 | 57.4 |
| c3 | linux/x86_64 | 25.4 | 62.3 |
| local | macos/aarch64 | 82.8 | 124.9 |
| m2 | macos/aarch64 | 82.9 | 172.7 |
| n1 | linux/aarch64 | 34.9 | 76.2 |
| s1 | linux/x86_64 | 34.5 | 73.7 |
| sea | linux/x86_64 | 25.6 | 70 |
| warm | windows/aarch64 | 6.6 | 14.6 |
| winyx | windows/x86_64 | 45.3 | 99.2 |

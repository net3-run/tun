11 host əhatə olunur; paket emalının həndəsi orta ötürmə qabiliyyəti 80.82 Gbps, uçdan-uca loopback həndəsi orta ötürmə qabiliyyəti 47.79 Gbps-dir.

![Hostlar üzrə uçdan-uca loopback ötürmə qabiliyyətinin müqayisəsi](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Vahid: Gbps; paket emalı üçün bütün paket emalı ssenarilərinin həndəsi ortası, trafik bölüşdürməsi üçün isə iki ssenarinin həndəsi ortası götürülür.

| Host | Platforma | Paket emalı | Trafik bölüşdürməsi | Dövrə |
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

Real şəbəkə kartında tun-rs ilə eyni maşında cütləşdirildikdə, 5 hostun həndəsi orta sürətləndirmə nisbəti 1.00 dəfədir.

![Hostlar üzrə real şəbəkə kartı ötürmə qabiliyyətinin müqayisəsi (itun və tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Vahid: Gbps; sürətləndirmə nisbəti itun ilə tun-rs ötürmə qabiliyyətinin nisbətidir, 1-dən böyük olması itun-un daha sürətli olduğunu göstərir.

| Host | Platforma | itun | tun-rs | Sürətləndirmə nisbəti |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Həndəsi orta | - | - | - | 1.00 |

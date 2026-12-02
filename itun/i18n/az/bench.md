11 hostu əhatə edir; uçdan-uca loopback borunun həndəsi orta keçiriciliyi 47.79 Gbps-dir.

Həqiqi şəbəkə interfeysi ilə tun-rs eyni hostda cütləndirildikdə, 5 host üçün həndəsi orta sürətlənmə əmsalı 1.00 dəfədir.

![Hostlara görə uçdan-uca loopback keçiriciliyi müqayisəsi](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Hostlara görə həqiqi şəbəkə interfeysi keçiriciliyi müqayisəsi (itun və tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Vahid: Gbps; sürətlənmə əmsalı itun ilə tun-rs keçiriciliyinin nisbətidir, 1-dən böyük olması itun-un daha sürətli olduğunu göstərir.

| Host | Platforma | itun | tun-rs | Sürətlənmə əmsalı |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Həndəsi orta | - | - | - | 1.00 |

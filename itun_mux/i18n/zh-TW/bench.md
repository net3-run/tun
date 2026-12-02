覆蓋 11 台主機；流快取命中分流的幾何平均吞吐為 22.39 Gbps。

![itun_mux 各主機流快取分流吞吐對比](https://x-0.kdns.fr/VU9lRGlg88KwOmlkZuL5iUjyJibLS0fC8G2Z6H9VXiI)

單位：Gbps。

| 主機 | 平台 | 快取命中 | 前綴未命中 |
| --- | --- | ---: | ---: |
| 6t | linux/aarch64 | 5.8 | 3.5 |
| c1 | linux/x86_64 | 41.5 | 21.8 |
| c2 | linux/x86_64 | 25.1 | 13.5 |
| c3 | linux/x86_64 | 41.8 | 21.5 |
| local | macos/aarch64 | 72.5 | 45.9 |
| m2 | macos/aarch64 | 91.8 | 57.3 |
| n1 | linux/aarch64 | 22.8 | 17.1 |
| s1 | linux/x86_64 | 44.7 | 23.7 |
| sea | linux/x86_64 | 30.7 | 16.6 |
| warm | windows/aarch64 | 6.8 | 3.8 |
| winyx | windows/x86_64 | 41 | 22.9 |

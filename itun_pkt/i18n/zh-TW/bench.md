涵蓋 11 台主機；封包處理情境的幾何平均吞吐量為 80.82 Gbps。

![itun_pkt 各主機封包處理吞吐量對比](https://x-0.kdns.fr/dliDANq0uQI0fK28SPwm2k7V2gg0hlNjWSplzzOTJ0I)

單位：Gbps；校驗和、接收聚合與發送分段各取 TCP/UDP 兩項的幾何平均。

| 主機 | 平台 | 解析 | 校驗和 |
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

| 主機 | 平台 | 接收聚合 | 發送分段 |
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

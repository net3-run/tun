覆盖 11 台主机；包处理几何平均吞吐为 80.82 Gbps，端到端回环几何平均吞吐为 47.79 Gbps。

![各主机端到端回环吞吐对比](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

单位：Gbps；包处理取全部包处理场景的几何平均，分流取两项场景的几何平均。

| 主机 | 平台 | 包处理 | 分流 | 回环 |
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

真实网卡上与 tun-rs 同机配对，5 台主机的几何平均加速比为 1.00 倍。

![各主机真实网卡吞吐对比（itun 与 tun-rs）](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

单位：Gbps；加速比为 itun 与 tun-rs 吞吐的比值，大于 1 表示 itun 更快。

| 主机 | 平台 | itun | tun-rs | 加速比 |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| 几何平均 | - | - | - | 1.00 |

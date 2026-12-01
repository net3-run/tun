覆盖 11 台主机；端到端回环管线的几何平均吞吐为 47.79 Gbps。

真实网卡上与 tun-rs 同机配对，5 台主机的几何平均加速比为 1.00 倍。

![各主机端到端回环吞吐对比](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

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

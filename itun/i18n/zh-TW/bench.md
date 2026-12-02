覆蓋 11 台主機；端到端迴圈管線的幾何平均吞吐為 47.79 Gbps。

真實網卡上與 tun-rs 同機配對，5 台主機的幾何平均加速比為 1.00 倍。

![各主機端到端迴圈吞吐對比](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![各主機真實網卡吞吐對比（itun 與 tun-rs）](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

單位：Gbps；加速比為 itun 與 tun-rs 吞吐的比值，大於 1 表示 itun 更快。

| 主機 | 平台 | itun | tun-rs | 加速比 |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| 幾何平均 | - | - | - | 1.00 |

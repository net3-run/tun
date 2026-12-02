本平台 3 台主机与 tun-rs 同机配对，几何平均加速比为 1.01 倍。

![Linux 真实网卡吞吐对比（itun 与 tun-rs）](https://x-0.kdns.fr/KhtlioZcxC8KL3YLSWKjtinJQLCFXCGULRLjVFoiF0w)

单位：Gbps；加速比为 itun 与 tun-rs 吞吐的比值，大于 1 表示 itun 更快。

| 主机 | itun | tun-rs | 加速比 |
| --- | ---: | ---: | ---: |
| c2 | 2.02 | 1.99 | 1.02 |
| n1 | 2.15 | 2.66 | 0.81 |
| sea | 2.37 | 1.86 | 1.27 |
| 几何平均 | - | - | 1.01 |

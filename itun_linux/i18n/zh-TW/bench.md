本平台 3 台主機與 tun-rs 同機配對，幾何平均加速比為 1.01 倍。

![Linux 真實網卡吞吐對比（itun 與 tun-rs）](https://x-0.kdns.fr/KhtlioZcxC8KL3YLSWKjtinJQLCFXCGULRLjVFoiF0w)

單位：Gbps；加速比為 itun 與 tun-rs 吞吐的比值，大於 1 表示 itun 更快。

| 主機 | itun | tun-rs | 加速比 |
| --- | ---: | ---: | ---: |
| c2 | 2.02 | 1.99 | 1.02 |
| n1 | 2.15 | 2.66 | 0.81 |
| sea | 2.37 | 1.86 | 1.27 |
| 幾何平均 | - | - | 1.01 |

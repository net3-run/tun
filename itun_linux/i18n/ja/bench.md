本プラットフォームの 3 台のホストは、tun-rs と同一マシンでペアリングされており、幾何平均の加速比は 1.01 倍です。

![Linux 実 NIC スループット比較（itun と tun-rs）](https://x-0.kdns.fr/KhtlioZcxC8KL3YLSWKjtinJQLCFXCGULRLjVFoiF0w)

単位：Gbps；加速比は itun と tun-rs のスループットの比であり、1 を超えると itun が速いことを示す。

| ホスト | itun | tun-rs | 加速比 |
| --- | ---: | ---: | ---: |
| c2 | 2.02 | 1.99 | 1.02 |
| n1 | 2.15 | 2.66 | 0.81 |
| sea | 2.37 | 1.86 | 1.27 |
| 幾何平均 | - | - | 1.01 |

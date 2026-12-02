本プラットフォームでは 1 台のホストが tun-rs と同一マシンでペアリングされ、幾何平均加速比は 1.52 倍である。

![macOS 実 NIC スループット比較（itun と tun-rs）](https://x-0.kdns.fr/UeRg0508PXfedUK6VqPS-x1V65KgmaKdwkKdwPg8U_Y)

単位：Gbps；加速比は itun と tun-rs のスループットの比であり、1 を超える場合は itun が高速であることを示す。

| ホスト | itun | tun-rs | 加速比 |
| --- | ---: | ---: | ---: |
| local | 1.98 | 1.31 | 1.52 |
| 幾何平均 | - | - | 1.52 |

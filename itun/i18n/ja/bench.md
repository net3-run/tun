11台のホストをカバー；エンドツーエンドのループバックパイプラインの幾何平均スループットは47.79 Gbps。

実際のNIC上でtun-rsと同機ペアリング、5台のホストの幾何平均アクセラレーション比は1.00倍。

![各ホストのエンドツーエンド・ループバックスループット比較](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![各ホストの実際のNICスループット比較（itun と tun-rs）](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

単位：Gbps；アクセラレーション比はitunとtun-rsのスループットの比であり、1を超える場合itunの方が高速であることを示す。

| ホスト | プラットフォーム | itun | tun-rs | アクセラレーション比 |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| 幾何平均 | - | - | - | 1.00 |

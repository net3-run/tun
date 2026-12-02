元のデータ：[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data)、各ホストにつき1つの JSON レポート、すべてのシーンと決定論的フィンガープリントを含む。

### 物理 NIC

同一ホスト・同一周波数でペア採集；共有ホスト上の絶対値は外部負荷に応じて変動する。

単位：P50/P99 は ns、スループットは Gbps。

#### macOS

| ホスト | 実装 | P50 | P99 | スループット |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


生データ：[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data)、各ホストに1つの JSON レポートがあり、全シナリオと決定論的フィンガープリントを含む。

### 実 NIC

同機・同周波数でペア採集；共有ホスト上の絶対値は外部負荷に応じて変動する。

単位：P50/P99 は ns、スループットは Gbps。

#### Windows

| ホスト | 実装 | P50 | P99 | スループット |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


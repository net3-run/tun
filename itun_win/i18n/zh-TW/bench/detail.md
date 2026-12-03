原始數據：[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data)，每台主機一個 JSON 報告，含全部場景與確定性指紋。

### 真實網卡

同機同頻成對採集；共享主機上的絕對值會隨外部負載浮動。

單位：P50/P99 為 ns，吞吐為 Gbps。

#### Windows

| 主機 | 實作 | P50 | P99 | 吞吐 |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


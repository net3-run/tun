原始數據：[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data)，每台主機一個 JSON 報告，含全部場景與確定性指紋。

### 真實網卡

同機同頻成對採集；共享主機上的絕對值會隨外部負載浮動。

單位：P50/P99 為 ns，吞吐為 Gbps。

#### macOS

| 主機 | 實現 | P50 | P99 | 吞吐 |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


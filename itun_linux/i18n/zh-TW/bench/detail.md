原始資料：[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data)，每台主機一份 JSON 報告，含全部場景與確定性指紋。

### 實體網卡

同機同頻成對採集；共享主機上的絕對值會隨外部負載浮動。

單位：P50/P99 為 ns，吞吐為 Gbps。

#### Linux

| 主機 | 實作 | P50 | P99 | 吞吐 |
| --- | --- | ---: | ---: | ---: |
| c2 | itun+vnet_hdr | 10316.6 | 16149.3 | 1.94 |
| c2 | itun | 9896.1 | 17775.7 | 2.02 |
| c2 | tun-rs | 10048.8 | 13034.6 | 1.99 |
| n1 | itun+vnet_hdr | 9811.4 | 10988.4 | 2.04 |
| n1 | itun | 9275.2 | 10709.5 | 2.15 |
| n1 | tun-rs | 7509.7 | 9783.7 | 2.66 |
| sea | itun+vnet_hdr | 7935.6 | 9730.8 | 2.52 |
| sea | itun | 8440.7 | 10234.2 | 2.37 |
| sea | tun-rs | 10708.9 | 16160.1 | 1.86 |


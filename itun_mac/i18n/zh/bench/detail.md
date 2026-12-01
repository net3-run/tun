原始数据：[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data)，每台主机一个 JSON 报告，含全部场景与确定性指纹。

### 真实网卡

同机同频成对采集；共享主机上的绝对值会随外部负载浮动。

单位：P50/P99 为 ns，吞吐为 Gbps。

#### macOS

| 主机 | 实现 | P50 | P99 | 吞吐 |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


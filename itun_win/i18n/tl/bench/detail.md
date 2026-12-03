Raw data: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), isang JSON report bawat host, na naglalaman ng lahat ng scenario at deterministic na fingerprint.

### Tunay na NIC

Pairwise na pagkuha sa iisang host, iisang frequency; ang mga absolute value sa shared host ay magsisimba depende sa external load.

Yunit: P50/P99 ay ns, throughput ay Gbps.

#### Windows

| Host | Implementasyon | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


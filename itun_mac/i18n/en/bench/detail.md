Raw data: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), one JSON report per host, covering all scenarios and deterministic fingerprints.

### Physical NIC

Paired collection on the same host at the same frequency; absolute values on shared hosts will fluctuate with external load.

Units: P50/P99 in ns, throughput in Gbps.

#### macOS

| Host | Implementation | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


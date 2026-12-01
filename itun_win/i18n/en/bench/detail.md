Raw data: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), one JSON report per host, covering all scenarios with deterministic fingerprints.

### Physical NIC

Paired collection on the same host at the same frequency; absolute values on shared hosts fluctuate with external load.

Units: P50/P99 in ns, throughput in Gbps.

#### Windows

| Host | Implementation | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


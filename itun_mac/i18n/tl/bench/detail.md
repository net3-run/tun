Mga orihinal na datos: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), isang JSON report bawat host, kasama ang lahat ng scenario at deterministic fingerprint.

### Tunay na network interface

Paired collection sa parehong makina at frequency; ang absolute values sa shared host ay mag-uusba ayon sa external load.

Yunit: P50/P99 ay ns, throughput ay Gbps.

#### macOS

| Host | Implementation | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


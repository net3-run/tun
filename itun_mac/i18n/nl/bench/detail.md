Rauwe data: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), één JSON-rapport per host, met alle scenario's en deterministische vingerafdrukken.

### Echte netwerkkaarten

Paarsgewijs verzameld op dezelfde host bij dezelfde frequentie; absolute waarden op gedeelde hosts variëren met de externe belasting.

Eenheden: P50/P99 in ns, doorput in Gbps.

#### macOS

| Host | Implementatie | P50 | P99 | Doorput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


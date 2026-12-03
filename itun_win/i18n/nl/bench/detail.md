Ruwe data：[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), één JSON-rapport per host, met alle scenario's en deterministische vingerafdrukken.

### Fysieke NIC

Gepaard verzamelen op dezelfde host met dezelfde frequentie; de absolute waarden op gedeelde hosts variëren met de externe belasting.

Eenheden: P50/P99 in ns, doorvoer in Gbps.

#### Windows

| Host | Implementatie | P50 | P99 | Doorvoer |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


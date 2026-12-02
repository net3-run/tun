Rohdaten: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), ein JSON-Bericht pro Host mit allen Szenarien und deterministischen Fingerprints.

### Physische Netzwerkkarte

Paarweise Datenerfassung auf derselben Maschine bei gleicher Taktfrequenz; auf geteilten Hosts variieren die absoluten Werte mit der externen Last.

Einheiten: P50/P99 in ns, Durchsatz in Gbps.

#### macOS

| Host | Implementierung | P50 | P99 | Durchsatz |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


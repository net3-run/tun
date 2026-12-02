Dati grezzi: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un report JSON per host, con tutti i scenari e le impronte digitali deterministiche.

### Scheda di rete reale

Raccolta in coppie sulla stessa macchina alla stessa frequenza; sui host condivisi i valori assoluti fluttuano in base al carico esterno.

Unità: P50/P99 in ns, throughput in Gbps.

#### macOS

| Host | Implementazione | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


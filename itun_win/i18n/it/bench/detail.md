Dati grezzi: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un report JSON per host, con tutti i scenari e le impronte deterministiche.

### NIC reali

Raccolta a coppie su stessa macchina e a stessa frequenza; sui host condivisi, i valori assoluti variano con il carico esterno.

Unità: P50/P99 in ns, throughput in Gbps.

#### Windows

| Host | Implementazione | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


Rohdaten: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), ein JSON-Bericht pro Host mit allen Szenarien und deterministischen Fingerabdrücken.

### Reale Netzwerkkarten

Paarweise Erfassung auf demselben Host bei gleicher Frequenz; die Absolutwerte auf gemeinsam genutzten Hosts schwanken mit der externen Last.

Einheiten: P50/P99 in ns, Durchsatz in Gbps.

#### Windows

| Host | Implementierung | P50 | P99 | Durchsatz |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


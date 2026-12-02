Date brute: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un raport JSON pe fiecare gazdă, conținând toate scenariile și amprentele deterministe.

### Interfață de rețea fizică

Culegere în perechi, pe aceeași mașină și aceeași frecvență; valorile absolute pe gazde partajate variază odată cu sarcina externă.

Unități: P50/P99 în ns, debit în Gbps.

#### macOS

| Gazdă | Implementare | P50 | P99 | Debit |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


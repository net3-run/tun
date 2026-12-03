Date brute: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un raport JSON per gazdă, care conține toate scenariile și amprentele deterministe.

### Interfață de rețea reală

Culegere pereche, pe aceeași mașină și aceeași frecvență; pe gazduitorii partajați, valorile absolute fluctuează în funcție de sarcina externă.

Unități: P50/P99 în ns, debit în Gbps.

#### Windows

| Gazdă | Implementare | P50 | P99 | Debit |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


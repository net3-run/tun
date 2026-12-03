Oriģinālie dati: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), katram saimniekam viens JSON ziņojums ar visiem scenārijiem un deterministiskiem pirkstu nospiedumiem.

### Reāla tīkla karte

Pāru veidā savākts uz viena resursa ar vienādu frekvenci; kopīgo resursu vidē absolūtās vērtības svārstās atkarībā no ārējās slodzes.

Mērvienības: P50/P99 – ns, caurplūde – Gbps.

#### Windows

| Resurss | Implementācija | P50 | P99 | Caurplūde |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


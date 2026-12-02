Oriģinālie dati: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), katram hostam viens JSON pārskats, kas satur visus scenārijus un deterministiskās pirkstu nospīdras.

### Reālas tīkla kartes

Pāru veidā savākti uz viena un tā paša hosta ar vienādu frekvenci; kopīgo hostu absolūtās vērtības svāras atbilstoši ārējai noslodzei.

Mērvienības: P50/P99 — ns, caurlaides ātrums — Gbps.

#### macOS

| Hosts | Implementācija | P50 | P99 | Caurlaides ātrums |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


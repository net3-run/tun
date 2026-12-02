Pirminiai duomenys: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), kiekvienam kompiuteriui – viena JSON ataskaita, apimanti visus scenarijus ir deterministiškus pirštų atspaudus.

### Tikroji tinklo kortelė

Tuo pačiu kompiuteriu ir tuo pačiu dažniu – imama poromis; bendrinamoje mašinoje absoliučiosios vertės svyruoja pagal išorinę apkrovą.

Vienetai: P50/P99 – ns, pralaidumas – Gbps.

#### macOS

| Kompiuteris | Implementacija | P50 | P99 | Pralaidumas |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


Algsandmed: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), iga masina kohta üks JSON-aruanne, sisaldab kõiki stsenaariume ja deterministlikke sõrmemustreid.

### Tegelik võrgukaart

Paarikaupa kogutud samal masinal ja samal sagedusel; jagatud masinal võnkuvad absoluutsed väärtused välise koormuse mõjul.

Ühikud: P50/P99 on ns, läbitulemus on Gbps.

#### macOS

| Host | Implementatsioon | P50 | P99 | Läbitulemus |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


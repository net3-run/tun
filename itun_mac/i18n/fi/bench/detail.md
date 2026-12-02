Raakadata:[itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), yksi JSON-raportti per isäntäkone, sisältäen kaikki skenaariot ja deterministiset sormenjäljet.

### Todellinen verkkokahta

Parittain kerätty samalta isäntäkoneelta samalla taajuudella; jaetun isäntäkoneen absoluuttiset arvot vaihtelevat ulkoisen kuormituksen mukaan.

Yksiköt: P50/P99 ns, läpäisy Gbps.

#### macOS

| Isäntäkone | Toteutus | P50 | P99 | Läpäisy |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


Alkuperäiset tiedot: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), yksi JSON-raportti per isäntäkone, sisältäen kaikki skenaariot ja deterministiset sormenjäljet.

### Aito verkkokortti

Kerätty parittain samalla isäntäkoneella samalla taajuudella; yhteiskäyttöisillä isäntäkoneilla absoluuttiset arvot vaihtelevat ulkoisen kuorman mukaan.

Yksiköt: P50/P99 ns, läpimeno Gbps.

#### Windows

| Isäntäkone | Toteutus | P50 | P99 | Läpimeno |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


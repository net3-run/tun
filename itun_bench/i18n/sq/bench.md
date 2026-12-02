Mbulon 11 hoste; xhirosja mesatare gjeometrike e përpunimit të paketave është 80.82 Gbps, ndërsa xhirosja mesatare gjeometrike e loopback-ut nga skaji në skaj është 47.79 Gbps.

![Krahasimi i xhirosës së loopback-ut nga skaji në skaj për secilin host](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Njësia: Gbps; përpunimi i paketave merr mesataren gjeometrike të të gjitha skenarëve të përpunimit të paketave, ndërsa shpërndarja merr mesataren gjeometrike të dy skenarëve.

| Host | Platformë | Përpunimi i paketave | Shpërndarja | Loopback |
| --- | --- | ---: | ---: | ---: |
| 6t | linux/aarch64 | 20.34 | 4.50 | 14.59 |
| c1 | linux/x86_64 | 72.48 | 30.11 | 69.79 |
| c2 | linux/x86_64 | 82.00 | 18.43 | 53.65 |
| c3 | linux/x86_64 | 69.92 | 29.99 | 34.07 |
| local | macos/aarch64 | 209.25 | 57.67 | 149.80 |
| m2 | macos/aarch64 | 234.91 | 72.54 | 87.68 |
| n1 | linux/aarch64 | 97.50 | 19.71 | 64.93 |
| s1 | linux/x86_64 | 84.67 | 32.59 | 39.83 |
| sea | linux/x86_64 | 75.91 | 22.58 | 64.12 |
| warm | windows/aarch64 | 30.20 | 5.09 | 8.07 |
| winyx | windows/x86_64 | 122.16 | 30.65 | 90.79 |

Kur çiftohet me tun-rs në të njëjtin host në karta reale të rrjetit, mesatarja gjeometrike e raportit të përshpejtimit për 5 hoste është 1.00 herë.

![Krahasimi i xhirosës në karta reale të rrjetit për secilin host (itun dhe tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Njësia: Gbps; raporti i përshpejtimit është raporti i xhirosës së itun ndaj tun-rs; një vlerë më e madhe se 1 tregon se itun është më i shpejtë.

| Host | Platformë | itun | tun-rs | Raporti i përshpejtimit |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Mesatarja gjeometrike | - | - | - | 1.00 |

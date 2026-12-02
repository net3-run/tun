Erfasst 11 Hosts; der geometrische Mittelwert des End-zu-Ende-Loopback-Durchsatzes beträgt 47,79 Gbps.

Auf echten Netzwerkadaptern, mit tun-rs auf demselben Host gepaart, beträgt der geometrische Mittelwert der Beschleunigungsverhältnisse für 5 Hosts 1,00-fach.

![Vergleich der End-zu-Ende-Loopback-Durchsätze aller Hosts](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Vergleich der Durchsätze über echte Netzwerkadapter aller Hosts (itun und tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Einheit: Gbps; das Beschleunigungsverhältnis ist der Quotient der Durchsätze von itun und tun-rs – größer als 1 bedeutet, dass itun schneller ist.

| Host | Plattform | itun | tun-rs | Beschleunigungsverhältnis |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrisches Mittel | - | - | - | 1,00 |

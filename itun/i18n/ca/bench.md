Cobreix 11 hosts; el rendiment mitjà geomètric del tub de bucle de punta a punta és de 47,79 Gbps.

Amb una NIC real, aparellat amb tun-rs al mateix host; el factor d'acceleració mitjà geomètric de 5 hosts és de 1,00 vegades.

![Comparació del rendiment de bucle de punta a punta entre hosts](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Comparació del rendiment amb NIC real entre hosts (itun i tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unitat: Gbps; el factor d'acceleració és el quocient del rendiment d'itun respecte a tun-rs; un valor superior a 1 indica que itun és més ràpid.

| Host | Plataforma | itun | tun-rs | Factor d'acceleració |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Mitjana geomètrica | - | - | - | 1,00 |

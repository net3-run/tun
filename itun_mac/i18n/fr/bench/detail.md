Données brutes : [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un rapport JSON par hôte, incluant l'ensemble des scénarios et l'empreinte déterministe.

### Interface réseau matérielle

Collecte par paires sur le même hôte et à la même fréquence ; sur un hôte partagé, les valeurs absolues fluctuent en fonction de la charge externe.

Unités : P50/P99 en ns, débit en Gbps.

#### macOS

| Hôte | Implémentation | P50 | P99 | Débit |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


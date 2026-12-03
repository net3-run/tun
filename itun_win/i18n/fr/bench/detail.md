Données brutes : [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), un rapport JSON par hôte, contenant tous les scénarios et l'empreinte déterministe.

### Carte réseau physique

Collecte par paires sur la même machine et à la même fréquence ; sur un hôte partagé, les valeurs absolues varient en fonction de la charge externe.

Unités : P50/P99 en ns, débit en Gbps.

#### Windows

| Hôte | Implémentation | P50 | P99 | Débit |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


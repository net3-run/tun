Raw data: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), isang JSON na ulat bawat host, kasama ang lahat ng senaryo at deterministic na fingerprint.

### Mga real na NIC

Paired ang koleksyon sa parehong machine at frequency; ang absolute values sa shared host ay mag-fluctuate base sa external load.

Yunit: P50/P99 ay ns, throughput ay Gbps.

#### Linux

| Host | Implementasyon | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| c2 | itun+vnet_hdr | 10316.6 | 16149.3 | 1.94 |
| c2 | itun | 9896.1 | 17775.7 | 2.02 |
| c2 | tun-rs | 10048.8 | 13034.6 | 1.99 |
| n1 | itun+vnet_hdr | 9811.4 | 10988.4 | 2.04 |
| n1 | itun | 9275.2 | 10709.5 | 2.15 |
| n1 | tun-rs | 7509.7 | 9783.7 | 2.66 |
| sea | itun+vnet_hdr | 7935.6 | 9730.8 | 2.52 |
| sea | itun | 8440.7 | 10234.2 | 2.37 |
| sea | tun-rs | 10708.9 | 16160.1 | 1.86 |


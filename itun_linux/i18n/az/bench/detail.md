Xam data: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), hər host üçün bir JSON hesabatı, bütün ssenarilər və deterministik imzaları ehtiva edir.

### Gerçək şəbəkə kartı

Eyni maşında, eyni tezlikdə cüt-cüt toplanır; ortaq hostda mütləq dəyərlər xarici yüklə əlaqədar dalğalanır.

Vahidlər: P50/P99 ns, ötürmə Gbps.

#### Linux

| Host | Tətbiq | P50 | P99 | Ötürmə |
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


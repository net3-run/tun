Surowe dane: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), jeden raport JSON na host, zawierający wszystkie scenariusze i deterministyczne odciski palców.

### Fizyczna karta sieciowa

Pomiar w parach na tym samym hostzie i z tą samą częstotliwością; wartości bezwzględne na hostach współdzielonych wahają się wraz ze zewnętrznym obciążeniem.

Jednostki: P50/P99 w ns, przepustowość w Gbps.

#### macOS

| Host | Implementacja | P50 | P99 | Przepustowość |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


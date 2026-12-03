Surowe dane: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), po jednym raporcie JSON na hosta, zawierającym wszystkie scenariusze i deterministyczne sygnatury.

### Fizyczna karta sieciowa

Pomiar parowy na tym samym hoście przy identycznej częstotliwości; wartości bezwzględne na hoście współdzielonym wahają się wraz z obciążeniem zewnętrznym.

Jednostki: P50/P99 w ns, przepustowość w Gbps.

#### Windows

| Host | Implementacja | P50 | P99 | Przepustowość |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


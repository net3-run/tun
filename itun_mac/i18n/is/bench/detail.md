Upprunagögn: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), ein JSON-skýrsla fyrir hvera vél, með öllum atvikum og fastum fingraförum.

### Raunveruleg netkort

Safnað í pörum á sömu vél og sama frekvensi; hlutlæg gildi á sameiginlegum vélum munu breyta eftir ytri hleðslu.

Einingar: P50/P99 eru í ns, gegnumflæði er í Gbps.

#### macOS

| Vél | Gerð | P50 | P99 | Gegnumflæði |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


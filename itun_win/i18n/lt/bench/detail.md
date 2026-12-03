Pradiniai duomenys: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), kiekvienam prietaisui – po vieną JSON ataskaitą su visais scenariais ir deterministiniu atspalviu.

### Tikras tinklo adapteris

Renkama poromis – ta pačia mašina, to paties dažnio; bendrinamame prietaise absoliutios reikšmės svyruos pagal išorinę apkrovą.

Vienetai: P50/P99 – ns, pralaidumas – Gbps.

#### Windows

| Prietas | Įgyvendinimas | P50 | P99 | Pralaidumas |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |


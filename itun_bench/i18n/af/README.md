# itun_bench

Die pakketsverwerking- en eindtot-eind-prestasie-benchmark-suite vir `itun`.

Versamel ingeslote deursetting, per-eenheid P50/P99-latenheid, RSS, konteks-skakel-tellings en deterministiese uitvoer-vingerafdrukke; kan op nie-voorregte geheue-apparate loop asook op werklike TUN-apparate teen ander implementasies vergelyk word.

Dit is 'n hulpmiddel wat binne die werkruimte gebruik word en nie buite-aanbieding nie; die inskripsie is `examples/bench.rs` en twee `harness = false` `[[bench]]`-inskripsies.

## Prestasie-evaluering

${ ./bench.md }

## Basisgebruik

```sh
# Voer beide suites uit en druk in JSON uit
cargo run --profile bench --example bench -p itun_bench -- --json all

# Meet slegs pakketsverwerking
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Voeg werklike TUN-teruglus toe; vereis toestemming om /dev/net/tun, utun of Wintun oop te maak
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

'n Enkele harness kan ook direk geloop word:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suite

### Pakketsverwerking-suite

Sonder om 'n apparaat oop te maak, meet die warm pfade van `itun_pkt` en `itun_mux` direk.

| Scenario | Inhoud | Eenheid |
| --- | --- | --- |
| `ipv6_parse` | Ontleed vaslengte-IPv6-koppe en filtreer volgens bestemmingsadres, met 'n mengsel van routeerbare, skakelplaaslike en multicast-pakette | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Herskryf TCP/UDP-toetssomme | `pkt` |
| `gro_tcp` / `gro_udp` | Ontvange-aggregasie van 'n batch segmente in dieselfde stroom | `batch` |
| `gso_tcp` / `gso_udp` | Segmentering van 'n superpakket by versending | `split` |
| `mux_cache_hit` | Verkeerverdeling na stroom-kas-tref | `batch` |
| `mux_lpm_miss` | Langste voorvoegsel-toepassing na kas-opskudding | `batch` |

### Eindtot-eind-suite

Die verstekte scenario `serve_local` voer 'n volledige teruglus op `MockTunPair` uit: die peer voer versoekies in, die virtuele netwerk ruil adresse en porteur uit voordat dit teruggestuur word, en die peer verbruik die antwoord. 'n Enkeletot-terugreis dek apparaat-ontvange, filtrering, poel-toewysing, netwerkverspreiding en apparaat-versending.

`--real-tun` voeg scenario `real_tun` toe en voer dieselfde teruglus op 'n werklike apparaat uit:

- Linux: twee konfigurasies – `itun+vnet_hdr` en `itun`.
- macOS: `itun` op `utun`.
- Windows: `itun` op Wintun.

Met die `cmp`-eigenskap geaktiveer, voer werklike scenario's ook `tun-rs`-vergelykingsrye uit.

### Meetkriteria

Elke scenario kalibreer eers 'n batch werklaai sodat een monster die tevenster nader, daarna word 31 monsters versamel.

Beide suites tell volgens die werklike belasting-byte wat die apparaat beweeg, dus kan rye van verskillende platformme direk teen mekaar gelees word.

Elke ry verslag:

- `p50_ns` / `p99_ns`: mediaan- en 99ste persentasie-duur per eenheid werk.
- `mpps` / `throughput_gbps`: afgelei van die mediaan-monster se pakket-aantal en byte-aantal.
- `rss_kib`: piek-resedende geheue van die proses.
- `sys_cnt` / `ctx_sw`: vrywillige en onvrywillige konteks-skakels; Windows het geen ooreenkoms tellers nie, beide kolomme is altyd nul.
- `parity`: die deterministiese vingerafdruk van daardie scenario se uitvoer.

Die vingerafdrukke van beide eindtot-eind-scenario's word geneem uit die byte wat die apparaat werklik terugstuur; verkeerde pakkette wat teruggekeer word verander die vingerafdruk, en nie-pakkette wat teruggekeer word maak die ry tot 'n oorslaan-ry.

Rye wat die te-terugreis-aantal nie bereik nie, wat misluk om die apparaat oop te maak, of wat tydens meting foute, word heeltemal as oorslaan-rye gemerk en neem nie deel aan verslag-vingerafdruk-vergelyking nie.

## Bevellyn-parameters

Uitvoertyd-parameters is geleë na `--`:

- Posisie-argumente `pkt`, `tun`, `all`: kies suite, verstek `all`.
- `--json`: druk 'n JSON-verslag na standaard-uitvoer, vir multi-gasheer-versamel-skripte om te ontleed.
- `--real-tun`: voeg werklike apparaat-scenario's wat voorregte vereis, toe.
- `--sec <sekondes>`: tevenster vir 'n enkele monster, reeks `0.001` tot `1.0`, verstek `0.05`.
- `--filter <onderstring>`: behou slegs rye waarvan die scenario-naam of implementasie-naam daardie onderstring bevat.
- `--bench`: 'n merkie wat Cargo na `harness = false`-doelwitte deurgee; die program ignoreer dit.

`--features cmp` is 'n Cargo-kompilasietyd-eigenskap, nie 'n uitvoertyd-parameter nie; dit kompilieer die `tun-rs`-vergelykingsimplementasie in die binêre.

Onbekende parameters word na standaard-fout gedruk en dan genegeer; omskikkings-skripte kan hul eie parameters aanheg sonder om lang versameling af te breek.

## JSON-verslag

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU-model"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

Numeriese velde wys slegs posisie, nie meetresultate nie.

Veldbeskrywings:

- `parity`: dek slegs `scenario/implikasie:uitvoer-vingerafdruk` van nie-oorslaan-rye, gehasj nadat gesorteer is, onafhanklik van duurstyd, dus verskillende gasheer en boue kry dieselfde waarde solank die uitvoer ooreenstem.
- `meta`: bedryfstelsel, argitektuur, beskikbare parallelisme en besteffort-ontdekte CPU-model.
- `unit`: die aantal uitvoerings per getyde eenheid, byvoorbeeld een pakket, een batch of een segmentering.
- `iter`: die aantal eenhede wat een monster bevat.
- `skip`: nie-leeg dui aan dat die ry nie gemeet is nie; oorblywende numeriese velde is nul.

Oorslaan-rye kom nie in die verslag-vingerafdruk voor nie: 'n voorreg-ontkenning of besige apparaat beteken nie onseker uitvoer nie; die versamel-skrip vergelyk aparte watter scenario's oorslaan is en waarom.

## Multi-gasheer-versameling

`bench/bench.js` volg `~/.config/action/bench.js` se gaslys, kompyleer inheems per gas en versamel data, skryf die rauwe verslae na `bench/data/<gas>.json`, valideer die gas-kruisvingerafdrukke voor grafieke opgelaai word, en beeld die oorsig en besonderhede in elke getoetsde crate se `i18n/zh/bench.md` en `bench/detail.md` af: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` asook `itun_linux`, `itun_mac` en `itun_win` wat aan werklike netwerkkarte ooreenkom.

```sh
./itun_bench/bench/bench.js                 # alle gasheer in die lys
./itun_bench/bench/bench.js --local         # slegs plaaslik
./itun_bench/bench/bench.js --host n1,winyx # spesifieke gasheer
./itun_bench/bench/bench.js --real-tun      # voeg werklike apparaat-rye toe, en gebruik --features cmp
./itun_bench/bench/bench.js --render        # geen versameling nie, her-weergawe volgens kas
./itun_bench/bench/bench.js --offline       # behou bestaande SVG-skakels, geen oplaaai nie
./itun_bench/bench/bench.js --timeout 1800  # per-gasheer muurklok-beperking, verstek 1800 sekondes
```

Versameling skryf deur 'n voorlopige gids, dus word die laaste goeie resultaat behou as 'n gasheer misluk of tydsverloop, en half-geskrywe lêers word nie in hierdie ronde vermeng nie.

- Mislukte gasheer word uit hierdie ronde se samevoeging uitgeskakel; oorblywende gasheer gaan voort met verifikasie en weergawe; slegs wanneer geen oor is nie, word die hele ronde afgeblaas.
- Vergelyk oorslaan-sets, verslag-vingerafdrukke, vingerafdrukke van rye wat deur teruglus-familie en werklike apparaat-familie gedeel word, en interne vingerafdrukke van werklike apparaat-rye.
- `--render --offline` lees slegs kas om tabelle en grafieke weer te genereer.

## Werklike apparate en vergelyking

Werklike scenario's vereis toestemming om `/dev/net/tun` (Linux), `utun` (macOS) of Wintun (Windows) oop te maak, en sal die gasheer se adres- en roetetafels aanpas. Loop op 'n toewysde gasheer of geïsoleerde naamruimte aanbeveel.

- Linux vereis gewoonlik `CAP_NET_ADMIN`, macOS vereis root, Windows vereis bestuurdersvoorregte.
- Nie-geoutoriseerde gasheer sal werklike rye as oorslaan merk in plaas van die hele versamelronde af te breek.
- Beide Windows-kant implementasies ontleed `wintun.dll` op hulle eie; wanneer 'n nie-verstek ligging nodig is, stel `ITUN_WINTUN_DLL` in, die versamel-skrip sal dit na die verre uitvoeringsomgewing deurgee.

`tun-rs`-vergelyking bestaan slegs wanneer die `cmp`-eigenskap geaktiveer is. Dit gebruik dieselfde IPv6-adresse, MTU en UDP-teruglus-verkeer; meetkriteria is ooreenstemmend met `itun`-rye, dus kan rye op dieselfde gasheer direk teen mekaar gelees word.

Sien die oorsig van hierdie stelsel onder 'Prestasietoetse' bo-aan die dokument; die volledige senario's en werklike netwerkkarte-gegewens verskyn onder 'Prestasietoetse-gegewens' onderaan; die ooreenstemende afdelings in elke crate word deur dieselfde datasteekproef gegenereer.

## Toetse

Die rekenkundige operasies wat die maklikste stilsus foute in die verslag veroorsaak, word deur `tests/` gedek: P50/P99-interpolasie, tempo-omskakeling, en oorslaan-rye wat nie aan die verslag-vingerafdruk deelneem nie. Voer uit nadat die `test-util`-eigenskap geaktiveer is:

```sh
cargo test -p itun_bench --features test-util
```

## Prestasie-evaluering besonderhede

${ ./bench/detail.md }

# itun_bench

Pakkebehandlings- og ende-til-ende ytelsesreferansesett for `itun`.

Samler uniformt gjennomstrømning, P50/P99-responstid per enhet, RSS, kontekstskiftningsantall og deterministisk utdata-fingeravtrykk. Kan kjøre på uprivilegerte minnebaserte enheter, og sammenlikne med andre implementeringer på ekte TUN-enheter.

Dette er et verktøy for internt bruk i arbeidsrommet som ikke publiseres eksternt. Inngangen er `examples/bench.rs` og to `[[bench]]`-oppføringer med `harness = false`.

## Ytelsesmåling

${ ./bench.md }

## Grunnleggende bruk

```sh
# Kjør begge suittene og skriv ut JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Test bare pakkebehandling
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Legg til ekte TUN-loopback; krever rettigheter til å åpne /dev/net/tun, utun eller Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Du kan også kjøre en enkelt harness direkte:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suitt

### Pakkebehandlings-suitt

Åpner ikke enheten, men måler direkte de varme stiene i `itun_pkt` og `itun_mux`.

| Scenario | Innhold | Enhet |
| --- | --- | --- |
| `ipv6_parse` | Parser fastlengde IPv6-hoder og filtrerer etter destinasjonsadresse, med blanding av ruterbare, lenke-lokale og multicast-pakker | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Reskriver TCP/UDP-kontrollsummer | `pkt` |
| `gro_tcp` / `gro_udp` | Mottaksagregering av en serie segmenter i samme strøm | `batch` |
| `gso_tcp` / `gso_udp` | Sendsegmentering av en superpakke | `split` |
| `mux_cache_hit` | Ruting etter cache-treff i strømmecache | `batch` |
| `mux_lpm_miss` | Lengste prefikssamtall etter at cache er ryddet | `batch` |

### Ende-til-ende suitt

Standardscenarioet `serve_local` kjører en fullstendig loopback på `MockTunPair`: motparten injiserer forespørsler, det virtuelle nettverket bytter adresse og port før det sender tilbake, og motparten forbruker svaret. Én runde dekker enhetsmottak, filtrering, pool-allokering, nettverksdistribusjon og enhetssending.

`--real-tun` legger til scenarioet `real_tun` og kjører samme loopback på en ekte enhet:

- Linux: to konfigurasjoner, `itun+vnet_hdr` og `itun`.
- macOS: `itun` på `utun`.
- Windows: `itun` på Wintun.

Når `cmp`-funksjonen er aktivert, kjører ekte scenarier også `tun-rs`-sammenligningslinjer.

### Målestandard

Hvert scenario kalibrerer først en jobbpart slik at ett uttak nærmer seg målvervet, deretter samles 31 uttak.

Begge suittene teller ut fra lastebyttene som enheten faktisk flytter, slik at linjer på ulike plattformer kan leses direkte mot hverandre.

Hver linje rapporterer:

- `p50_ns` / `p99_ns`: median- og 99.-persentiltid per arbeidseenhet.
- `mpps` / `throughput_gbps`: avledet fra antall pakker og byte i medianutaket.
- `rss_kib`: toppverdi for resident minne for prosessen.
- `sys_cnt` / `ctx_sw`: frivillige og ufrivillige kontekstskift; Windows har ikke tilsvarende tellere, begge kolonnene er alltid null.
- `parity`: deterministisk fingeravtrykk for scenarioets utdata.

Fingeravtrykkene for begge ende-til-ende-scenarier hentes fra byte som enheten faktisk sender tilbake. Feilaktige pakker endrer fingeravtrykket, og manglede pakker markerer linjen som hoppet over.

Linjer som ikke oppnår målantall runder, hvor enhetsåpning feiler, eller hvor målingen feiler, markeres helt som hoppet over og medtas ikke i rapportens fingeravtrykkssammenligning.

## Kommandolinjeargumenter

Kjøreidsargumenter ligger etter `--`:

- Posisjonelle argumenter `pkt`, `tun`, `all`: velger suitt, standard er `all`.
- `--json`: skriver ut en JSON-rapport til standardutdata for at flergjeninnsamlingsskript skal kunne parsе den.
- `--real-tun`: legger til ekte enhetsscenarier som krever privilegier.
- `--sec <sekunder>`: målverv for ett uttak, område fra `0.001` til `1.0`, standard `0.05`.
- `--filter <delstreng>`: beholder bare linjer der scenarionavnet eller implementeringsnavnet inneholder delstrengen.
- `--bench`: en marker som Cargo videreformidler til mål med `harness = false`; programmet ignorerer den.

`--features cmp` er en Cargo-kompileringsfasefunksjon, ikke et kjøreidsargument; den kompilerer `tun-rs`-referanseimplementeringen inn i binærfilen.

Ukjente argumenter skrives til standardfeil og ignoreres deretter, slik at inneskrivende skript kan tilføye egne argumenter uten å avbryte lange innsamlingsøkter.

## JSON-rapport

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU-modell"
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

Tallfeltene er kun illustrative, ikke måleresultater.

Feltebeskrivelser:

- `parity`: dekker kun ikke-hoppede linjers `scenarie/impl:utdatafingeravtrykk`, sortert og hasjet, uavhengig av responstid. Ulike maskiner og builds gir samme verdi så lenge utdataene stemmer.
- `meta`: operativsystem, arkitektur, tilgjengelig parallellitet og CPU-modell bestemt på beste innsats.
- `unit`: antall eksekveringer per tidsenhet, f.eks. én pakke, én batch eller én segmentering.
- `iter`: antall enheter per uttak.
- `skip`: ikke-tom betyr at linjen ikke er målt; øvrige tallfelt er null.

Hoppede linjer medtas ikke i rapportens fingeravtrykk: ett privilegiumssvikt eller opptatt enhet betyr ikke at utdataene er usikre. Innsamlingsskriptet sammenligner separat hvilke scenarier som er hoppet over og årsaken.

## Flergjeninnsamling

`bench/bench.js` kompilerer innfødt og innhenter data på hver vert, i samsvar med vertslisten i `~/.config/action/bench.js`, skriver ut rårapporten til `bench/data/<vert>.json`, validerer fingeravtrykk mellom verts og laster deretter opp diagrammer, og renderiserer oversikt og detaljer i `i18n/zh/bench.md` og `bench/detail.md` for hver evaluert crate: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` samt de faktiske nettverkskortlinjene som svarer til `itun_linux`, `itun_mac` og `itun_win`.

```sh
./itun_bench/bench/bench.js                 # Alle maskiner i listen
./itun_bench/bench/bench.js --local         # Kun lokal maskin
./itun_bench/bench/bench.js --host n1,winyx # Angitte maskiner
./itun_bench/bench/bench.js --real-tun      # Legger til ekte enhetslinjer, bruker --features cmp
./itun_bench/bench/bench.js --render        # Ingen innsamling, re-renderer fra cache
./itun_bench/bench/bench.js --offline       # Beholder eksisterende SVG-lenker, laster ikke opp
./itun_bench/bench/bench.js --timeout 1800  # Veggklokkegrense per maskin, standard 1800 sek
```

Innsamlingen skriver via en midlertidig katalog, slik at ved feil eller tidsuttøpning beholdes forrige gode resultater, og halvskte filer ikke blander seg inn i omgangen.

- Mislykkede maskiner utelates fra sammenslåingen for omgangen; øvrige maskiner fortsetter validering og rendering. Hele omgangen stanses kun når ingen maskiner er igjen.
- Sammenligner hoppesettet, rapportfingeravtrykk, fingeravtrykk for felles linjer mellom loopback- og ekte enhetsgruppene, samt fingeravtrykk innenfor ekte enhetslinjer.
- `--render --offline` leser kun cache og genererer på nytt tabeller og grafer.

## Ekte enheter og referanser

Ekte scenarier krever rettigheter til å åpne `/dev/net/tun` (Linux), `utun` (macOS) eller Wintun (Windows), og endrer vertsens adresser og rutingstabeller. Det anbefales å kjøre på en dedikert maskin eller i et isolert navnerom.

- Linux krever vanligvis `CAP_NET_ADMIN`, macOS krever root, Windows krever administratorrettigheter.
- Uautoriserte maskiner markerer ekte linjer som hoppet over i stedet for å avbryte hele omgangen.
- Begge Windows-implementeringene laster `wintun.dll` selv. Ved ikke-standardsti, sett `ITUN_WINTUN_DLL`; innsamlingsskriptet videreformidler den til den fjerne kjøreomgivelsen.

`tun-rs`-referansen finnes kun når `cmp`-funksjonen er aktivert. Den bruker samme IPv6-adresse, MTU og UDP-loopbackstrøm, og målestandarden er identisk med `itun`-linjene, slik at linjer på samme maskin kan leses direkte mot hverandre.

Oversikten over suiteen finnes under «Ytelsesbenchmark» øverst i dokumentet; alle scenarioer og detaljer for faktiske nettverkskort finnes under «Ytelsesbenchmark – detaljer» nederst i dokumentet; de respektive crate-avsnittene genereres fra samme datarunde.

## Tester

De regnestykkene som lettest kan feile stille i rapporten dekkes av `tests/`: P50/P99-interpolering, hastighetsomregning, og at hoppede linjer ikke medtas i rapportens fingeravtrykk. Kjør etter å ha aktivert `test-util`-funksjonen:

```sh
cargo test -p itun_bench --features test-util
```

## Ytelsesmålingsdetaljer

${ ./bench/detail.md }

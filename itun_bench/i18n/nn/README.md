# itun_bench

Pakkebehandling og ende-til-ende ytelsesreferanssett for `itun`.

Samlar inn trekkast, P50/P99-lys per eining, RSS, kontekstskifteteljingar og deterministiske utgangsfingeravtryk; køyrer både på uprivilegerte minnedeicer og på sanne TUN-deicer for å samanlikne med andre implementasjonar.

Verktøyet er for bruk i arbeidsområdet og er ikkje publisert eksternt; inngangen er `examples/bench.rs` og to `[[bench]]` med `harness = false`.

## Ytelsesvurdering

${ ./bench.md }

## Grunnleggjande bruk

```sh
# Kjøyre dei to settava og skrive ut i JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Berre måle pakkebehandling
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Legge til san TUN-rundgang; krev opning av /dev/net/tun, utun eller Wintun med rettar
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Kan òg køyre éin enkelt harness direkte:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Sett

### Pakkebehandlingsett

Opnar ikkje deis, måler den varme veggen i `itun_pkt` og `itun_mux` direkte.

| Scenario | Innhald | Eining |
| --- | --- | --- |
| `ipv6_parse` | Tolk fastlengd IPv6-hod og filtrer etter måladresse, blanda ruterbare, lenke-locale og gruppekastpakk | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Skriv om TCP/UDP-kontrollsum | `pkt` |
| `gro_tcp` / `gro_udp` | Mottaksaggregering av ei balle med segment frå same straum | `batch` |
| `gso_tcp` / `gso_udp` | Sendingsegmentering av éin superpakke | `split` |
| `mux_cache_hit` | Ruting etter treff i straumcache | `batch` |
| `mux_lpm_miss` | Rydd cache og bruk lengste prefix-samtjing | `batch` |

### Ende-til-ende sett

Standardscenariot `serve_local` køyrer full rundgang på `MockTunPair`: motparten injiserer forespurnader, det virtuelle nettverket byter adresse og port før det sender tilbake, og motparten konsumerer svaret. Éin rundgang dekkjer pakkeopptak, filtrering, puggjeld, nettverksdistribusjon og utsending frå deisen.

`--real-tun` legg til scenariot `real_tun` som køyrer same rundgang på sanne deicer:

- Linux: to konfigurasjonar, `itun+vnet_hdr` og `itun`.
- macOS: `itun` på `utun`.
- Windows: `itun` på Wintun.

Når `cmp`-egenskapen er slått på, køyrer dei sanne scenariene òg ein `tun-rs`-samanlikning.

### Målemetode

Kvart scenario får fyrst kalibrert ei arbeidsmengd slik at éin prøve nærmar seg målsokna, før 31 prøver blir innsamla.

Begge settava tel ut frå antall lastbyte deisen faktisk transporterer, slik at rader frå ulike plattformer kan lesast saman direkte.

Kvart rad rapporterer:

- `p50_ns` / `p99_ns`: median- og 99. persentil-lys per einingsarbeid.
- `mpps` / `throughput_gbps`: utleidd frå pakketal og bytetall i medianprøven.
- `rss_kib`: topp vedvarande minne for prosessen.
- `sys_cnt` / `ctx_sw`: frivillige og ufrivillige kontekstskifte; Windows har ikkje samsvarande teljingar, begge kolonnene er alltid null.
- `parity`: deterministisk fingeravtrykk for utgangen i dette scenarioet.

Fingeravtrykka for begge ende-til-ende-scenariene tek frå byte deisen faktisk sender tilbake; så feilpakk endrar fingeravtrykket, og manglande svar gjer at rada blir skipt.

Rader som ikkje når målrundtalen, deisopninga feilar, eller som feilar under måling, blir merkja som skipt heile rada og deltek ikkje i rapportfingeravtrykk-samanlikning.

## Kommandolinjeargument

Kjøringsparameter ligg etter `--`:

- Plaksargument `pkt`, `tun`, `all`: vel settet, standard `all`.
- `--json`: skriv ut éin JSON-rapport til standardut for at innsamlingsskript på fleire vertsnemner kan analysere.
- `--real-tun`: legg til deisscenarar som krev rettar.
- `--sec <sekund>`: målsokn per prøve, område `0.001` til `1.0`, standard `0.05`.
- `--filter <delstreng>`: behald berre rader der scenarionamn eller implementasjonsnamn inneheld delstrengen.
- `--bench`: merkelapp som Cargo gjev til mål med `harness = false`, programmet ignorerer han.

`--features cmp` er ei Cargo-kompilereigenskap, ikkje ein kjøringsparameter; han kompilerer `tun-rs`-samanliknaren inn i binæret.

Ukjende parameter skrivast til standardfeil og ignoreres, slik at pakkskript kan legge eigne parameter utan å avbryte lange innsamlingar.

## JSON-rapport

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU-type"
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

Talet felt viser berre plass, ikkje måleresultat.

Feltforklaring:

- `parity`: dekkjer berre `scenarionamn/implementasjon:utgangsfingeravtrykk` for ikkje-skippte rader, sortert og hasja, uavhengig av lys; ulike vertsnemner og bygg gjev same verdi så lenge utgangen er like.
- `meta`: operativsystem, arkitektur, tilgjengeleg parallellisering og forsøksvis utforska CPU-type.
- `unit`: tal eksekveringar per tidseiningsenheit, t.d. éin pakke, ei balle eller éin segmentering.
- `iter`: tal einingar per prøve.
- `skip`: ikkje-tom betyr at rada ikkje er målt, alle andre taletfelt er null.

Skipte rader går ikkje inn i rapportfingeravtrykket: éin rettarfeil eller opptatt deis betyr ikkje uavklart utgang; innsamlingsskriptet samanliknar skildt kva scenarar som er skippte og kvifor.

## Fleire vertsnemner

`bench/bench.js` kompilar innfødt på kvar vert i følgje vertsslista i `~/.config/action/bench.js` og samlar inn data, skriv dei råe rapportane til `bench/data/<vert>.json`, validerer kryssverte-fingeravtrykk og lastar deretter opp diagramma, og renderiserer oppsummering og detaljar i `i18n/zh/bench.md` og `bench/detail.md` for kvar crate som blir testad: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` og `itun_linux`, `itun_mac`, `itun_win` som svarar til radene for sanne nettverkskort.

```sh
./itun_bench/bench/bench.js                 # alle vertsnemner i lista
./itun_bench/bench/bench.js --local         # berre lokale maskin
./itun_bench/bench/bench.js --host n1,winyx # specificerte vertsnemner
./itun_bench/bench/bench.js --real-tun      # legg til sanne deisirader og bruk --features cmp
./itun_bench/bench/bench.js --render        # ikkje innsamling, render på nytt frå buffer
./itun_bench/bench/bench.js --offline       # behald eksisterande SVG-lenkar, last ikkje opp
./itun_bench/bench/bench.js --timeout 1800  # veggstøkk per vertsnemn, standard 1800 sekund
```

Innsamling skriftst via ei midlertidig mappe, så ved feil eller tidsutløp på ein vertsnemn blir det forrige gode resultatet bevart; halvskrivne filer blir ikkje blanda med denne runden.

- Feila vertsnemner fjernast frå samanslåinga i denne runden, dei andre vertsnemnene fortset med validering og rendering; berre når ingen vertsnemn er att blir heile runden avbroten.
- Jamfører skipptmengd, rapportfingeravtrykk, rundgangsfamilien og sanne deicer-familien sin delte radfingeravtrykk, samt fingeravtrykk innanfor sanne deisirader.
- `--render --offline` les berre buffer og gjenopprettar tabellar og grafar.

## Sanne deicer og samanlikning

Sanne scenarar krev rettar for å opne `/dev/net/tun` (Linux), `utun` (macOS) eller Wintun (Windows), og endrar adressene og rutesporet på vertsmaskinen. Målstikkjort å køyre på ein dedikert vertsnemn eller i ein isolert navnerom.

- Linux krev som regel `CAP_NET_ADMIN`, macOS krev root, Windows krev administratortillar.
- Uautoriserte vertsnemner merkjer sanne deisirader som skipt i staden for å avbryte heile runden.
- Både implementasjonane på Windows parsar `wintun.dll` sjølve; ved ikkje-standardsetjing setjast `ITUN_WINTUN_DLL`, og innsamlingsskriptet handslar det vidare til fjernkjøringsmiljøet.

`tun-rs`-samanliknaren finst berre når `cmp`-egenskapen er slått på. Han brukar same IPv6-adresse, MTU og UDP-rundgangstraum; målemetoden er i samsvar med `itun`-rader, slik at rader på same vertsnemn kan lesast saman direkte.

Oversikta over dette verktøysettet finst under «Yttingstesting» ved starten av dokumentet, medan alle scenario og detaljar for sanne nettverkskort finst under «Yttingstesting – detaljar» ved slutten; den tilsvarande seksjonen for kvar crate er generert frå same datarunde.

## Testar

Arithmetic som lettast kan feile stille er dekka av `tests/`: P50/P99-interpolering, hastigheitsoverføring, og at skippte rader ikkje deltek i rapportfingeravtrykket. Slå på `test-util`-egenskapen og køyr:

```sh
cargo test -p itun_bench --features test-util
```

## Ytelsesvurdering i detalj

${ ./bench/detail.md }

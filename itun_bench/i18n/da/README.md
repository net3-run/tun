# itun_bench

`itun`s pakkebehandling- og ende-til-ende-ydeevnebenchmark-sæt.

Samler ensartet gennemstrømning, P50/P99-latens pr. enhed, RSS, kontekstsiftetal og deterministiske output-fingerprints. Kan køre på uautoriserede hukommelsesbaserede enheder og sammenligne med andre implementationer på ægte TUN-enheder.

Dette er et internt værktøj i arbejdsområdet, der ikke offentliggøres eksternt. Indgange er `examples/bench.rs` og to `[[bench]]` med `harness = false`.

## Ydeevnevurdering

${ ./bench.md }

## Basisbrug

```sh
# Kør de to sæt og udskriv som JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Mål kun pakkebehandling
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Tilføj ægte TUN-loopback; kræver adgang til /dev/net/tun, utun eller Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Du kan også køre et enkelt harness direkte:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Sæt

### Pakkebehandlingssæt

Åbner ikke en enhed, men måler direkte de varme stier i `itun_pkt` og `itun_mux`.

| Scenario | Indhold | Enhed |
| --- | --- | --- |
| `ipv6_parse` | Parses fastlængde IPv6-headers og filtrerer efter destinationadresse; blandet med routerbare, linklokale og multicast-pakker | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Skriver TCP/UDP-ekskontrolsumme om | `pkt` |
| `gro_tcp` / `gro_udp` | Modtageaggregatoring af et batch segmenter fra samme strøm | `batch` |
| `gso_tcp` / `gso_udp` | Sendsegmentering af et superpakke | `split` |
| `mux_cache_hit` | Strømfordeling efter cache-hit | `batch` |
| `mux_lpm_miss` | Efter cacheudryddning bruges længste præfiks-match | `batch` |

### Ende-til-ende-sæt

Det forudvalgte scenario `serve_local` kører fuld loopback på `MockTunPair`: modparten injicerer en anmodning, det virtuelle netværk udskifter adresser og porte og sender tilbage, modparten forbruger svaret. En enkelt runde dækker enhedsmodtagelse, filtrering, poolallokering, netværksdistribuering og enhedssending.

`--real-tun` tilføjer scenarioet `real_tun`, som kører den samme loopback på en ægte enhed:

- Linux: to konfigurationer, `itun+vnet_hdr` og `itun`.
- macOS: `itun` på `utun`.
- Windows: `itun` på Wintun.

Med `cmp`-featuret aktiveret kører det reelle scenario også en `tun-rs`-referencelinje.

### Måleparametre

Hvert scenario kalibrerer først en batch af arbejde, så et sample ligger tæt på målrummet, og indsamler derefter 31 samples.

Begge sæt tæller ud fra de faktiske lastbyte, enheden flytter, så linjer fra forskellige platforme kan læses direkte sammen.

Hver linje rapporterer:

- `p50_ns` / `p99_ns`: median- og 99. procenttil tid pr. arbejdsn enhed.
- `mpps` / `throughput_gbps`: udledt fra antallet af pakker og bytes i median-samplet.
- `rss_kib`: procesens spidsresidenthukommelse.
- `sys_cnt` / `ctx_sw`: frivillige og ufrivillige kontekstsift; Windows har ikke tilsvarende tællere, begge kolonner er konstant nul.
- `parity`: deterministisk fingerprint for scenariets output.

Fingerprints i begge ende-til-ende-scenarier stammer fra de bytes, enheden faktisk sender tilbage. Et forkert pakkesvar ændrer fingerprintet, mens fravær af svar markerer linjen som udelagt.

Linjer, der ikke når målantallet af runder, fejler ved enhedsåbning eller fejler under måling, markeres som udelagt i deres helhed og indgår ikke i rapportfingerprint-sammenligning.

## Kommandolinjeargumenter

Runtime-argumenter placeres efter `--`:

- Positionale argumenter `pkt`, `tun`, `all`: vælger sættet, standard er `all`.
- `--json`: udskriver en JSON-rapport til standardud, som multivært-indsamlingsskriptet kan fortolke.
- `--real-tun`: tilføjer privilegerede ægteenhedsscenarioer.
- `--sec <sek>`: målrum for et enkelt sample, interval `0.001` til `1.0`, standard `0.05`.
- `--filter <delstreng>`: bevar kun linjer, hvis scenariets eller implementationens navn indeholder delstrengen.
- `--bench`: en flag, Cargo sender til `harness = false`-mål, som programmet ignorerer.

`--features cmp` er en Cargo-kompilerings-tid feature, ikke et runtime-argument; den kompilérer `tun-rs`-referencen ind i binærfilen.

Ukendte argumenter udskrives til standardfejl og ignorerer; wrapper-scripts kan tilføje deres egne argumenter uden at afbryde lange indsamlinger.

## JSON-rapport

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

Tallige felter angiver kun positioner, ikke måleresultater.

Feltbeskrivelser:

- `parity`: dækker kun `scenario/implementation:output-fingerprint` for ikke-udladede linjer, hashet efter sortering, uafhængigt af tidsforbrug. Dermed får forskellige værter eller byggerier den samme værdi, så længe output er identisk.
- `meta`: operativsystem, arkitektur, tilgængelig parallelgrad og CPU-model, bestemt på bedste forsøg.
- `unit`: antal eksekveringer pr. tidsmål-enhed, f.eks. en pakke, et batch eller en segmentering.
- `iter`: antal enheder i et sample.
- `skip`: ikke-tom betyder, at linjen ikke er målt; øvrige tallige felter er nul.

Udelagte linjer indgår ikke i rapportfingerprintet: et tilladelsesfejl eller en optaget enhed betyder ikke usikkert output. Indsamlingsskriptet sammenligner adskilt, hvilke scenarier der er udelagt og hvorfor.

## Multivært-indsamling

`bench/bench.js` compiler og indsamler nativt for hver enkelt vært efter værtlisten i `~/.config/action/bench.js`, skriver de rå rapporter til `bench/data/<vært>.json`, validerer fingeraftryk tværs af værter, uploader diagrammer og renderer oversigt og detaljer i hver evalueret crates `i18n/zh/bench.md` og `bench/detail.md`: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` samt `itun_linux`, `itun_mac` og `itun_win` for faktiske NIC-linjer.

```sh
./itun_bench/bench/bench.js                 # Alle værter på listen
./itun_bench/bench/bench.js --local         # Kun lokal vært
./itun_bench/bench/bench.js --host n1,winyx # Angivte værter
./itun_bench/bench/bench.js --real-tun      # Tilføj ægte enheds-linjer og brug --features cmp
./itun_bench/bench/bench.js --render        # Ingen indsamling, genrender fra cache
./itun_bench/bench/bench.js --offline       # Bevar eksisterende SVG-links, upload ikke
./itun_bench/bench/bench.js --timeout 1800  # Værtens væg-ur grænse, standard 1800 sek
```

Indsamlingen skriver via en midlertidig mappe, så en værtfejl eller timeout bevarer forrige gode resultat og blander ikke halvskrivne filer ind i runden.

- Fejlende værter udelades fra runden; øvrige værter fortsætter med validering og rendering. Kun når ingen er tilbage, afbrydes hele runden.
- Sammenlign udeladte sæt, rapportfingerprint, fingerprints for fælles linjer mellem loopback-familien og ægteenhed-familien samt interne fingerprints i ægteenhedslinjer.
- `--render --offline` læser kun cache og genskaber tabeller og grafer.

## Ægte enheder og sammenligning

Reelle scenarier kræver tilladelse til at åbne `/dev/net/tun` (Linux), `utun` (macOS) eller Wintun (Windows) og ændrer værtens adresser- og routingtabeller. Det anbefales at køre på en dedikeret vært eller i et isoleret namespace.

- Linux kræver typisk `CAP_NET_ADMIN`, macOS kræver root, Windows kræver administratorrettigheder.
- Uautoriserede værter markerer reelle linjer som udelagt i stedet for at afbryde hele indsamlingstrunden.
- Begge implementationer på Windows fortolker `wintun.dll` selv; sæt `ITUN_WINTUN_DLL` hvis en ikke-udgangspunktet placering er nødvendig; indsamlingsskriptet videresender det til den fjernruntime.

`tun-rs`-sammenligning findes kun når `cmp`-featuret er aktiveret. Den bruger samme IPv6-adresser, MTU og UDP-loopback-trafik; måleparametrene er identiske med `itun`-linjer, så linjer på samme vært kan læses direkte sammen.

Suiteens oversigt finder du under「Præstationsvurdering」i dokumentets begyndelse; alle scenarier og detaljer for faktiske NIC'er finder du under「Præstationsvurdering – detaljer」ved dokumentets slutning; hver crates tilsvarende sektion genereres fra samme dataomgang.

## Test

Den aritmetik, der lettest kan fejle stilhedst i rapporten, dækkes af `tests/`: P50/P99-interpolation, hastighedskonvertering og at udelagte linjer ikke indgår i rapportfingerprintet. Kør med `test-util`-featuret aktiveret:

```sh
cargo test -p itun_bench --features test-util
```

## Ydeevnevurderingsdetaljer

${ ./bench/detail.md }

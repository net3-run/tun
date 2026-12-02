# itun_bench

Suita e benchmark-it të performancës për trajtimin e paketeve dhe nga fundi te fundi për `itun`.

Mbledh në mënyrë të njëanshme rjedhën, vonesat P50/P99 për njësi, RSS, numërimin e ndryshimeve të kontekstit dhe gishtapagën e përcaktueshme të daljes; funksionon si në pajisje memoriale pa privilegj, ashtu edhe në pajisje TUN reale për krahasim me implementime të tjera.

Kjo është mjet i përdorur brenda hapësirës së punës, i cili nuk publikohet jashtë; pika hyrëse është `examples/bench.rs` dhe dy `[[bench]]` me `harness = false`.

## Vlerësimi i performancës

${ ./bench.md }

## Përdorimi bazë

```sh
# Ekzekuton dy suitat dhe prodhon dalje në JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Mat vetëm trajtimin e paketeve
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Shton një loopback TUN real; kërkon privilegje për të hapur /dev/net/tun, utun ose Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Mund edhe të ekzekutoni direkt një harness të vetëm:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suitat

### Suita e trajtimit të paketeve

Nuk hap asnjë pajisje; mat direkt rrugët e nxehta të `itun_pkt` dhe `itun_mux`.

| Skenë | Përmbajtje | Njësia |
| --- | --- | --- |
| `ipv6_parse` | Analizon kryet fiksë IPv6 dhe filtrojnë sipas adresës së synuar, duke përzierë paketa të adresueshme, të nivelit të rrugës dhe multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Rikalkulon shumat e verifikimit TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Agregimi i marrjes së fraksioneve të të njëjtës rrjedhe në një grup | `batch` |
| `gso_tcp` / `gso_udp` | Fraktimi i dërgimit të një superpakete | `split` |
| `mux_cache_hit` | Ndarja e rrjedhjes pas goditjes së keshit të rrjedhjes | `batch` |
| `mux_lpm_miss` | Pas zbrazjes së keshit, përdor përputhjen me prefiks më të gjatë | `batch` |

### Suita nga fundi te fundi

Skena e paracaktuar `serve_local` ekzekuton një loopback të plotë mbi `MockTunPair`: ana tjetër injekton kërkesën, rrjeta virtuale ndan adresat dhe portet dhe kthen përgjigjen, ana tjetër konsumon përgjigjen. Një udhëtim mbulon marrjen e paketes nga pajisja, filtrimin, ndarjen nga pusa, shpërndarjen e rrjetës dhe dërgimin nga pajisja.

`--real-tun` shton scenën `real_tun` dhe ekzekuton të njëjtin loopback në pajisje reale:

- Linux: dy konfigurime, `itun+vnet_hdr` dhe `itun`.
- macOS: `itun` mbi `utun`.
- Windows: `itun` mbi Wintun.

Kur veçoria `cmp` aktivizohet, scenat reale ekzekutojnë edhe një rresht krahasues `tun-rs`.

### Kritetet e matjes

Çdo skenë fillimisht kalibron një grup punë, në mënyrë që një shembull të afrohet me dritaren e synuar, pastaj mblidhen 31 shembuj.

Të dyja suitat llogarisin sipas byte-eve të ngarkesës që pajisja transporton realisht, prandaj rreshtet në platforma të ndryshme mund të lexohen drejtpërdrejt për krahasim.

Çdo rresht raporton:

- `p50_ns` / `p99_ns`: kohëzgjatja mediane dhe në percentil 99 për njësi punë.
- `mpps` / `throughput_gbps`: të derivuara nga numri i paketeve dhe byte-eve të shembullit median.
- `rss_kib`: memorja rezidente e kulmit të procesit.
- `sys_cnt` / `ctx_sw`: ndryshime të vullnetshme dhe të pavullnetshme të kontekstit; Windows nuk ka numërues përkatës, dy kolonat janë gjithmonë zero.
- `parity`: gishtapaga e përcaktueshme e daljes së kësaj scene.

Gishtapagat e të dyja skenave nga fundi te fundi merren nga byte-et që pajisja kthen realisht, prandaj një paketë e gabuar do të ndryshojë gishtapagën, ndërsa moskthimi i një pakete do ta bëjë rreshtin "të anashkalojë".

Rreshtet që nuk arrijnë numrin e synuar të udhëtimit, ku hapja e pajisjes dështon ose ku ka gabim gjatë matjesit shënohen tërësisht si të anashkaluara dhe nuk marrin pjesë në krahasimin e gishtapagës së raportit.

## Parametrat e komandës

Parametrat e kohës së ekzekutimit gjenden pas `--`:

- Parametrat me vend `pkt`, `tun`, `all`: zgjedh suitën, paracaktuar `all`.
- `--json`: shkruan një raport JSON në dalje standarde, për t'u analizuar nga skriptet e mbledhjes në shumë hosta.
- `--real-tun`: shton skenat me pajisje reale që kërkojnë privilegje.
- `--sec <sekonda>`: dritara e synuar për një shembull, intervali `0.001` deri në `1.0`, paracaktuar `0.05`.
- `--filter <nënvarg>`: ruan vetëm rreshtet që emri i skenës ose emri i implementimit përmban atë nënvarg.
- `--bench`: shenja që Cargo i kalon objektivit `harness = false`, programi e anashkalon.

`--features cmp` është veçori kompilimi i Cargo, jo parametër runtime; ai kompilon implementimin krahasues `tun-rs` në binarin.

Parametrat e panjohur shkrohen në gabim standard dhe pastaj anashkalohen; skriptet mbledhëse mund të shtojnë parametrat e tyre pa ndërprerë një mbledhje të gjatë.

## Raporti JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "Modeli i CPU-së"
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

Fushat numerike tregojnë vetëm vendndodhjen, nuk janë rezultate matjeje.

Përshkrimi i fushave:

- `parity`: përfshin vetëm rreshtet që nuk janë anashkaluar, `scena/implementation:gishtapaga_e_daljes`, të hash-uar pas renditjes, pa lidhje me kohëzgjatjen, prandaj hosta të ndryshëm dhe ndërtime të ndryshme prodhojnë të njëjtën vlerë nëse dalja është identike.
- `meta`: sistemi operativ, arkitektura, parallelizmi i disponueshëm dhe modeli i CPU-së i zbuluar sa më mirë.
- `unit`: numri i ekzekutimeve për njësi kohe, p.sh. një paketë, një grup ose një fraktim.
- `iter`: numri i njësive që përmban një shembull.
- `skip`: jo-bosh tregon që rreshti nuk u mat, fushat numerike të tjera janë zero.

Rreshtet e anashkaluara nuk hyjnë në gishtapagën e raportit: një dëshim i privilegjeve ose pajisje e zënë nuk e bën daljen të pacaktuar; skriptet mbledhëse krahasojnë veçmas cilat skena u anashkalluan dhe pse.

## Mbledhja në shumë hosta

`bench/bench.js`, sipas listës së pritësve në `~/.config/action/bench.js`, kompilon nativisht dhe merr të dhënat për çdo pritar, shqeteson raportet e papërpunuara në `bench/data/<pritës>.json`, pas verifikimit të gishtamajeve (fingerprint) ndërritarë ngrej grafikët, dhe në secilin crate që vlerësohet renderon përmbarimin dhe detajet në `i18n/zh/bench.md` dhe `bench/detail.md`: `itun`, `itun_pkt`, `itun_mux`, `itun_bench`, si dhe rreshtet e kartave realit të rrjetit që korrespondojnë me `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # të gjithë hostat në listë
./itun_bench/bench/bench.js --local         # vetëm ky host
./itun_bench/bench/bench.js --host n1,winyx # hosta të caktuar
./itun_bench/bench/bench.js --real-tun      # shton rreshtet me pajisje reale dhe përdor --features cmp
./itun_bench/bench/bench.js --render        # nuk mblidhet, renderon përsëri nga keshi
./itun_bench/bench/bench.js --offline       # ruaj të lidhjet SVG ekzistuese, nuk ngrihet
./itun_bench/bench/bench.js --timeout 1800  # kufi i kohe për host, paracaktuar 1800 sekonda
```

Mbledhja shkruhet përmes një direktorie komode, prandaj kur një host dështon ose tejetë, ruhet rezultati i fundit i mirë, nuk përzihen skedarët gjysmëshkruar në këtë raund.

- Hostat e dështuar hiqen nga bashkimi i këtij raundi, hostat tjerë vazhdojnë verifikimin dhe ndriçimin; raundi i tërë ndërpritet vetëm kur nuk mbetet asnjë host.
- Krahasohet bashkësia e rreshteve të anashkaluara, gishtapaga e raportit, gishtapagat e rreshteve të përbashkëta të familjes loopback me familjen e pajisjeve reale, si dhe gishtapaga brenda rreshteve të pajisjeve reale.
- `--render --offline` lexon vetëm keshin dhe rigjeneron tabelat dhe grafikët.

## Pajisjet reale dhe krahasimi

Skenat reale kërkojnë privilegje për të hapur `/dev/net/tun` (Linux), `utun` (macOS) ose Wintun (Windows), dhe do të ndryshojnë tabelën e adresave dhe rrugëve të pritësit. Rekomandohet ekzekutimi në një host të dedikuar ose në një hapësirë emri të izoluar.

- Linux zakonisht kërkon `CAP_NET_ADMIN`, macOS kërkon root, Windows kërkon privilegje admini.
- Hostat e pagnjuar shënojnë rreshtet reale si të anashkaluar, në vend se të ndërpjekin tërë raundin e mbledhjes.
- Të dyja anët e Windows e shpjegojnë vetë `wintun.dll`; kur kërkohet një vendndodhje jo-paracaktare, përcakto `ITUN_WINTUN_DLL`, skripti mbledhës ia kalon atë mjedisit të ekzekutimit distancë.

Krahasimi `tun-rs` ekziston vetëm kur veçoria `cmp` është aktive. Përdor të njëjtat adresa IPv6, MTU dhe trafik loopback UDP, kritetet e matjesit janë të njëjta me rreshtet e `itun`, prandaj rreshtet në të njëjtin host mund të lexohen drejtpërdrejt për krahasim.

Përmbledhja e këtij paketi gjejet te «Vlerësimi i performancës» në fillim të dokumentit, ndërsa të gjitha skenat dhe detajet e kartave realit të rrjetit gjejet te «Detajet e vlerësimit të performancës» në fund; kapitlet përkatëse të çdo crate gjenerohen nga e njëjta xhi e të dhënave.

## Testet

Aritmika më e rrezikshme për gabime të heshtura në raportin e mbulohet nga `tests/`: interpolimi P50/P99, konvertimi i shpejtësisë, dhe rreshtet e anashkaluara nuk marrin pjesë në gishtapagën e raportit. Ekzekuto pasi të aktivizohet veçoria `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }

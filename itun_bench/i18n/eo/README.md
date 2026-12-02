# itun_bench

Pakaĵa pritraktado kaj fina-al-fina rendimentometoj por `itun`.

Unue kolekti traflogan kvanton, P50/P99 malrapidecon po unuo, RSS-n, kuntekstŝanĝnumerojn kaj determinisman eligfingroprseon; tio funkcias sur nepriuleca en-mem-ekipaĵo kaj sur vera TUN-ekipaĵo por kompari aliajn realigojn.

Ĉi tiu estas interna ilo de la laborregiono, nepublikigita eksteren; la eniro estas `examples/bench.rs` kaj du `[[bench]]` sekcioj kun `harness = false`.

## Rendimentometoj

${ ./bench.md }

## Baza uzo

```sh
# Ruli ambaŭ suitojn kaj eldoni kiel JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Meti nur pakaĵan pritraktadon
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Aldoni veran TUN-rongĉirkaŭiron; bezonas permeson malfermi /dev/net/tun, utun aŭ Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Oni ankaŭ povas rekte ruli unuon harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suitoj

### Pakaĵa pritraktado-suito

Sen malfermi ekipaĵon, rekte mensus la varmajn vojojn de `itun_pkt` kaj `itun_mux`.

| Scenaro | Enhavo | Unuo |
| --- | --- | --- |
| `ipv6_parse` | Analizu fiks-longajn IPv6-ŝirmilojn kaj filtru laŭ celo-adreso, kun miksaĵo de routindaj, ĉenlokaj kaj grupoelsendaj pakaĵoj | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Rekalkulu TCP/UDP kontrolsumojn | `pkt` |
| `gro_tcp` / `gro_udp` | Riceva agregado de partio da samflusaj segmentoj | `batch` |
| `gso_tcp` / `gso_udp` | Senda segmentado de superpakaĵo | `split` |
| `mux_cache_hit` | Disigado post trafado de la fluskaŝmemoro | `batch` |
| `mux_lpm_miss` | Post purigo de la kaŝmemoro, apliki plejlongan antaŭsufiks-konkordon | `batch` |

### Fina-al-fina suito

La defaŭta scenaro `serve_local` funkcias plenan rongĉirkaŭiron sur `MockTunPair`: la kontraŭa flanko injektas peton, la vorta reto interŝanĝas adresojn kaj poŝtojn antaŭ respondsendo, la kontraŭa flanko konsumas la respondon. Unu rondejo kovras ekipaĵan pakaĵricevon, filtradon, kolektarejon de alopoko, retran disdonadon kaj ekipaĵan sendadon.

`--real-tun` aldonas la scenaron `real_tun`, kiu sur vera ekipaĵo funkcias saman rongĉirkaŭiron:

- Linux: `itun+vnet_hdr` kaj `itun`, du konfiguroj.
- macOS: `itun` sur `utun`.
- Windows: `itun` sur Wintun.

Post aktivigo de la `cmp`-trajto, la vera scenaro ankaŭ funkcias komparan linion de `tun-rs`.

### Mensusaj bazoj

Ĉiu scenaro unue kalibras parton de laborŝarĝo, por ke unu specimeno proksimiĝu al la celo-venestro, poste kolektas 31 specimenojn.

Ambaŭ suitoj statistikas laŭ la reale transportitaj ŝarĝaj bajtoj de la ekipaĵo, do linioj de malsamaj platformoj povas esti rekte kompareblaj.

Ĉiu linio raportas:

- `p50_ns` / `p99_ns`: meza kaj 99-a percentila daŭro po laborunuo.
- `mpps` / `throughput_gbps`: derivitaj el la pakaĵnombro kaj bajtnombro de la meza specimeno.
- `rss_kib`: pinto de daŭra memorkonsumo de la procezo.
- `sys_cnt` / `ctx_sw`: bonvolaj kaj nebomvontaj kuntekstŝanĝoj; Windows ne havas korespondajn nombrojn, do ambaŭ kolumnoj estas konstante nuloj.
- `parity`: determinisma fingroprseo de la scenara eligo.

La fingroprseo de ambaŭ fina-al-fina scenaroj venas el la vere senditaj bajtoj de la ekipaĵo; do malĝusta pakaĵo ŝanĝos la fingroprseon, kaj manko de pakaĵo faros la linion saltita.

Linioj, kiuj ne atingis la celan rondejon, fiaskis malfermi la ekipaĵon, aŭ eraris dum mensuso, estas tute markitaj kiel saltitaj kaj ne partoprenas en la raportfingroa komparo.

## Komandliniaj parametroj

Rulumtempaj parametroj situas post `--`:

- Poziciaj parametroj `pkt`, `tun`, `all`: elekti la suiton, defaŭlte `all`.
- `--json`: eldoni JSON-rapordon al norma eligo, por ke multloĝa kolektanta skripto povu ĝin analizi.
- `--real-tun`: aldoni scenaron pri vera ekipaĵo, kiu bezonas privilegiojn.
- `--sec <sekundoj>`: celo-venestro por unu specimeno, inter `0.001` kaj `1.0`, defaŭlte `0.05`.
- `--filter <subŝnuro>`: konservi nur liniojn, kies scenara aŭ realiga nomo enhavas tiun subŝnuron.
- `--bench`: marko, kiun Cargo transdonas al la `harness = false` celo; la programo ĝin ignoras.

`--features cmp` estas Cargo-kaŝperioda trajto, ne rulumtempa parametro; ĝi tradukas la `tun-rs`-komparan realigon en la binaran dosieron.

Neconataj parametroj estas eldonitaj al norma eraro kaj poste ignorataj; envolva skripto povas aldoni proprajn parametrojn sen haltigo de longa kolektado.

## JSON-raporto

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU-mologo"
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

Numbraj kampoj nur montras pozicion, ne mensusajn rezultojn.

Kampa priskribo:

- `parity`: kovras nur ne-saltitajn liniojn de `scenaro/realigo:eligfingroprseo`, post ordigo ĝasita, ne rilata al daŭro; do malsamaj loĝoj kaj malsamaj tradukoj, kiujn la eligo kongruas, donas saman valoron.
- `meta`: funkciisistemo, arkitekturo, disponebla paraleleco kaj kiel-ebla detektita CPU-mologo.
- `unit`: nombro de ekzekutoj po mezurita unuo, ekz. unu pakaĵo, unu partio aŭ unu segmentado.
- `iter`: nombro da unuoj en specimeno.
- `skip`: ne-vazio indikas ke la linio ne estis mezurita; la ceteraj nombraj kampoj estas nuloj.

Saltitaj linioj ne eniras en la raportfingroprseon: unufoja permesa fiasko aŭ ekipaĵa okupiteco ne egalas ne-certecon de eligo; la kolektanta skripto aparte komparas kiuj scenaroj estis saltitaj kaj pro kio.

## Multloĝa kolektado

`bench/bench.js` laŭ la loĝlisto en `~/.config/action/bench.js` natively tradukas kaj kolektas ĉiun loĝon, verkas la krudajn raportojn en `bench/data/<loĝo>.json`, post verifiko de interloĝaj fingroprseo alŝutas la grafikaĵojn, kaj renderas resumon kaj detalojn en `i18n/zh/bench.md` kaj `bench/detail.md` de ĉiu evalita crate: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` kaj `itun_linux`, `itun_mac`, `itun_win` kiuj respondas al la veraj retkartaj linioj.

```sh
./itun_bench/bench/bench.js                 # ĉiuj loĝoj en la listo
./itun_bench/bench/bench.js --local         # nur la loka maŝino
./itun_bench/bench/bench.js --host n1,winyx # specifitaj loĝoj
./itun_bench/bench/bench.js --real-tun      # aldoni verajn ekipaĵajn liniojn kaj uzi --features cmp
./itun_bench/bench/bench.js --render        # ne kolekti, re-renderi laŭ la kaŝmemoro
./itun_bench/bench/bench.js --offline       # konservi ekzistantajn SVG-ligojn, ne alŝuti
./itun_bench/bench/bench.js --timeout 1800  # unu-loĝa realspina limo, defaŭlte 1800 sekundoj
```

La kolektado skribas tra provizora dosierujo; do ĉe loĝa fiasko aŭ tempoelpaso la antaŭa bona rezulto restas, kaj duon-skribitaj dosieroj ne enmiksiĝas en tiu rondo.

- Fiaskaj loĝoj estas forigitaj el la runda kunfando; la ceteraj daŭre verifikas kaj renderas; nur se neniu loĝo restas, la tuta rondo haltas.
- Kompari la saltitan aro, la raportfingroprseon, la fingroprseo de komuna linio inter la rond-cirkla familio kaj la vera-ekipaĵa familio, kaj la internan fingroprseon de la vera-ekipaĵa linioj.
- `--render --offline` nur legas la kaŝmemoron kaj regenerate la tabelojn kaj grafikaĵojn.

## Veraj ekipaĵoj kaj komparo

Veraj scenaroj bezonas permeson malfermi `/dev/net/tun` (Linux), `utun` (macOS) aŭ Wintun (Windows), kaj ŝanĝos la adresojn kaj ruttablon de la gastiga maŝino. Recomendas ruli en dediĉita loĝo aŭ izola nomspaco.

- Linux kutime bezonas `CAP_NET_ADMIN`, macOS bezonas radikan permeson, Windows bezonas administran permeson.
- Nepermesitaj loĝoj markos la verajn liniojn kiel saltitajn, anstataŭ haltigi la tutan kolektan rondion.
- Sur Windows ambaŭ realigaj flankoj mem analizos `wintun.dll`; se ne-standarta loko bezonas, agordu `ITUN_WINTUN_DLL`; la kolektanta skripto transdonos ĝin al la forvita rulum-ambiento.

La `tun-rs`-komparo ekzistas nur kiam la `cmp`-trajto estas aktivigita. Ĝi uzas samajn IPv6-adresojn, MTU-n kaj UDP-rond-trako; la mensusa bazo kongruas kun la `itun`-linioj, do linioj sur la sama loĝo estas rekte kompareblaj.

La resumo de ĉi tiu suito troviĝas en la antaŭa sekcio «Rendimentometoj»; la detaloj de ĉiuj scenaroj kaj veraj retkartoj troviĝas en la fina sekcio «Rendimentometaj detaloj»; la korespondaj sekcioj de ĉiu crate estas generitaj el la sam-ronda datumaro.

## Testoj

La aritmetiko, kiu plej facile silente eraras en la raporto, estas kovrita de `tests/`: P50/P99 interpola, rapideca konvertado, kaj ke saltitaj linioj ne partoprenas en la raportfingroprseo. Aktivigita la `test-util`-trajto post:

```sh
cargo test -p itun_bench --features test-util
```

## Rendiment

${ ./bench/detail.md }

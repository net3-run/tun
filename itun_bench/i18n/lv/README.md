# itun_bench

`itun` pakas apstrādes un no gala līdz galam veiktspējas etalona kopa.

Vienoti savāc caurplūdi, P50/P99 aizkavi uz vienu vienību, RSS, konteksta pārslēgšanas skaitītājus un determinētu izvades pirkstu — strādā gan neprivileģētās atmiņas ierīcēs, gan reālās TUN ierīcēs, ļaujot salīdzināt ar citām implementācijām.

Šis ir darba telpā izmantots, ārpusē nepublicēts rīks; ieejas punkti ir `examples/bench.rs` un divi `harness = false` `[[bench]]`.

## Veiktspējas novērtēšana

${ ./bench.md }

## Pamata lietošana

```sh
# Palaist abas kopas ar JSON izvadi
cargo run --profile bench --example bench -p itun_bench -- --json all

# Mērīt tikai pakas apstrādi
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Pievienot reālu TUN atpakaļritienu; nepieciešamas tiesības atvērt /dev/net/tun, utun vai Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Var arī tieši palaist vienu harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Kopa

### Pakas apstrādes kopa

Neatverot ierīci, tieši mēra `itun_pkt` un `itun_mux` karos ceļos.

| Scenārijs | Saturs | Vienība |
| --- | --- | --- |
| `ipv6_parse` | Parsēt fiksēta garuma IPv6 galviņu un filtrēt pēc mērķa adrese, ar maršrutējamām, sasaistes lokālām un grupas plūsmas pakām | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Pārrēķināt TCP/UDP pārbaudes summas | `pkt` |
| `gro_tcp` / `gro_udp` | Vienas partijas vienas plūsmas fragmentu saņemšanas agregācija | `batch` |
| `gso_tcp` / `gso_udp` | Viena superpakas sūtīšanas fragmentēšana | `split` |
| `mux_cache_hit` | Virzīšana pēc plūsmas kešatmiņas trāpījuma | `batch` |
| `mux_lpm_miss` | Pēc kešatmiņas iztīrīšanas garākā prefiksa atbilstība | `batch` |

### No gala līdz galam kopa

Noklusētais scenārijs `serve_local` palaiž pilnu atpakaļritienu uz `MockTunPair`: pretendentu ierīce injicē pieprasījumu, virtuālais tīklus apmaina adreses un portus, pēc tam atgriež atbildi, un pretendentu ierīce apstrādā atbildi. Viens iet un atpakaļ segs ierīces pakas saņemšanu, filtrēšanu, krātuves piešķiršanu, tīkla izplatīšanu un ierīces sūtīšanu.

`--real-tun` pievieno scenāriju `real_tun`, kas reālās ierīcēs palaiž to pašu atpakaļritienu:

- Linux: divas konfigurācijas — `itun+vnet_hdr` un `itun`.
- macOS: `itun` uz `utun`.
- Windows: `itun` uz Wintun.

Ieslēdzot `cmp` īpašību, reālie scenāriji palaiž arī `tun-rs` salīdzinājuma rindu.

### Mērījuma metodoloģija

Katrs scenārijs vispirms kalibrē vienas partijas darba apjomu, lai viens paraugs būtu tuvu mērķa lodziņam, tad savāc 31 paraugu.

Abas kopas aprēķina pēc faktiskajiem ierīces pārnestajiem slodzes bajtiem, tāpēc dažādu platformu rindas var tieši salīdzināt.

Katra rinda ziņo:

- `p50_ns` / `p99_ns`: medianā un 99. percentīlā laiks vienai darba vienībai.
- `mpps` / `throughput_gbps`: aprēķināts no medianā parauga pakas skaita un bajtu skaita.
- `rss_kib`: procesa maksimālā rezidētā atmiņa.
- `sys_cnt` / `ctx_sw`: brīvprātīgās un nebrīvprātīgās konteksta pārslēgšanas; Windows nav atbilstošu skaitītāju, abas kolonnas vienmēr ir nulle.
- `parity`: šī scenārija determinēts izvades pirksts.

Abu no gala līdz galam scenāriju pirksti ir ņemti no faktiskajiem ierīces atgrieztajiem bajtiem, tāpēc nepareiza pakas atgriešana maina pirkstu, bet nevienu pakas neatgriešana padara rindu par pārrautu.

Rindas, kur nav sasniegts mērķa iet un atpakaļ skaits, ierīces atvēršana nav izdevusies vai mērījuma laikā ir radusies kļūda, tiek pilnībā atzīmētas kā pārrautas un netiek iekļautas ziņojuma pirkstu salīdzināšanā.

## Komandrindas parametri

Izpildes laika parametri atrodas aiz `--`:

- Pozīcijas parametri `pkt`, `tun`, `all`: izvēlas kopu, noklusēti `all`.
- `--json`: izdrukā JSON ziņojumu uz standarta izvadi, lai daudzu hostu savākšanas skripts to varētu apstrādāt.
- `--real-tun`: pievieno reālās ierīces scenārijus, kuriem nepieciešamas privilēģijas.
- `--sec <sekundes>`: viena parauga mērķa lodziņš, diapazons no `0.001` līdz `1.0`, noklusēti `0.05`.
- `--filter <apakšvirkkotne>`: atstāj tikai rindas, kurās scenārija vai implementācijas nosaukumā ir norādītā apakšvirkkotne.
- `--bench`: Cargo pārsūta `harness = false` mērķa marķieru, programma to ignorē.

`--features cmp` ir Cargo kompilācijas laika īpašība, nevis izpildes laika parametrs; tā iekompilē `tun-rs` salīdzinājuma implementāciju binārajā failā.

Nezināmi parametri tiek izdrukāti uz standarta kļūdas un ignorēti; iesaiņojuma skripts var pievienot savus parametrus, neiztraucot ilgtalka savākšanu.

## JSON ziņojums

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU modelis"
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

Skaitliskie lauki tikai norāda pozīciju, tie nav mērījuma rezultāti.

Lauku apraksts:

- `parity`: aptver tikai nepārrautās rindas `scenārijs/implementācija:izvades pirksts`, kārto un haše, neatkarīgi no laika, tāpēc dažādi hosti un buildi, ja izvade ir vienāda, dod vienādu vērtību.
- `meta`: operētājsistēma, arhitektūra, pieejamā paralēlisma un ar pūlēm noteiktais CPU modelis.
- `unit`: laika vienības izpildes reižu skaits, piemēram, viena paka, viena partija vai viena fragmentēšana.
- `iter`: parauga ietverto vienību skaits.
- `skip`: ja nav tukšs, rinda nav mērīta, pārējie skaitliskie lauki ir nulle.

Pārrautās rindas netiek iekļautas ziņojuma pirkstā: viena tiesību kļūda vai aizņemtā ierīce nozīmē, ka izvade nav nenoteikta; savākšanas skripts atsevišķi salīdzina, kuri scenāriji tika pārrauti un kāpēc.

## Daudzu hostu savākšana

`bench/bench.js` saskaņā ar `~/.config/action/bench.js` saistju sarakstu katru saisti secīgi apstrādā — veic natīvo kompilēšanu un datu vākšanu, raksta sākotnējās atskaites `bench/data/<saiste>.json`, validē pirkstu nospiedumus starp saistēm, pēc tam augšupielādē grafikus un katrā testētajā crate failos `i18n/zh/bench.md` un `bench/detail.md` attēlo kopsavilkumu un detalizāciju: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` un `itun_linux`, `itun_mac`, `itun_win`, kas atbilst reālo tīkla kartiņu rindām.

```sh
./itun_bench/bench/bench.js                 # Visi hosti sarakstā
./itun_bench/bench/bench.js --local         # Tikai lokālais hosts
./itun_bench/bench/bench.js --host n1,winyx # Norādītie hosti
./itun_bench/bench/bench.js --real-tun      # Pievienot reālas ierīces rindas un izmantot --features cmp
./itun_bench/bench/bench.js --render        # Nesavākt, atkārtoti attēlēt no kešatmiņas
./itun_bench/bench/bench.js --offline       # Saglabāt esošās SVG saites, neaugšupielādēt
./itun_bench/bench/bench.js --timeout 1800  # Viena hosta reālā laika limits, noklusēti 1800 sekundes
```

Savākšana raksta caur pagaidu katalogu, tāpēc hosta kļūdas vai laika iziešanas gadījumā tiek saglabāts iepriekšējais labais rezultāts, un puseizrakstīts fails netiek sajaukts ar šo sesiju.

- Neizdevušies hosti tiek izslēgti no šīs sesijas apvienošanas, pārējie hosti turpina validāciju un attēlošanu; tikai ja neviens hosts nav palicis, visa sesija tiek apturēta.
- Salīdzināts pārrauto kopu, ziņojuma pirkstu, kopīgo rindu pirkstu starp atpakaļritiena un reālas ierīces ģimenēm, kā arī reālas ierīces rindu iekšējos pirkstus.
- `--render --offline` tikai lasa kešatmiņu un atkārtoti ģenerē tabulas un grafikus.

## Reālās ierīces un salīdzinājums

Reāliem scenārijiem nepieciešamas tiesības atvērt `/dev/net/tun` (Linux), `utun` (macOS) vai Wintun (Windows), un tie mainīs saimnieka adreses un maršruta tabulu. Ieteicams palaist specializētā hostā vai izolētā nosaukumu telpā.

- Linux parasti nepieciešams `CAP_NET_ADMIN`, macOS nepieciešams root, Windows nepieciešamas administratora tiesības.
- Hostam bez tiesībām reālās rindas tiks atzīmētas kā pārrautas, nevis visa sesija tiks apturēta.
- Windows abās pusēs implementācijas paši parsē `wintun.dll`; ja nepieciešama nedēfāltā vieta, iestatiet `ITUN_WINTUN_DLL`, savākšanas skripts to pārsūtīs tālmēra izpildes videi.

`tun-rs` salīdzinājums eksistē tikai, ja ieslēgta `cmp` īpašība. Tas izmanto tos pašus IPv6 adreses, MTU un UDP atpakaļritiena plūsmu; mērījuma metodoloģija ir tāda pati kā `itun` rindās, tāpēc vienā hostā rindas var tieši salīdzināt.

Šīs pakopas kopsavilkumu skatīt dokumenta sākumā sadaļā «Veiktspējas novērtēšana», visu scenāriju un reālo tīkla kartiņu detalizāciju — dokumenta beigās sadaļā «Veiktspējas novērtēšanas detalizācija»; katra crate atbilstošās nodaļas izveidotas, balstoties uz tā paša cikla datus.

## Testi

Ziņojumā visbiežāk klusām kļūst aritmētika, ko pārklāj `tests/`: P50/P99 interpolācija, ātruma pārrēķini un pārrautu rindu neiekļaušana ziņojuma pirkstā. Palaist, ieslēdzot `test-util` īpašību:

```sh
cargo test -p itun_bench --features test-util
```

## Veiktspējas novērtēšanas detaļas

${ ./bench/detail.md }

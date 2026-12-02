# itun_bench

Komîteya benchmarkê performansa dîmendana pakeyan û dûn-ba-dûn ji bo `itun`.

Berhevkirina yekgirtî ya derbasbûnê, derengiya P50/P99 ji bo her yekîyê, RSS, hejmartina guherînên bingehê û nîşandera diyarker a derxistinê; hem li ser amûra bîrînê ya bê mîrî dixebite, hem jî li ser amûrên TUN ên rastîn digel encamên din tê berhevkirin.

Ev amûrek e ku tenê di nav qereya karê de tê bikaranîn û ji derve nayê belavkirin; derveyî wê `examples/bench.rs` û du `[[bench]]` bi `harness = false` in.

## Pîvandina Performansa

${ ./bench.md }

## Bikaranîna Bingehîn

```sh
# Du sûîtan bimeşîne û wekî JSON derxe
cargo run --profile bench --example bench -p itun_bench -- --json all

# Tenê pîvandina dîmendana pakeyan
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Zêdekirina loopback-a TUN-a rastîn; pêdivî bi destûra vekirina /dev/net/tun, utun an Wintun heye
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Dikare yek harness jî rasterast were meşandin:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Sûît

### Sûîta Dîmendana Pakeyan

Bêyî vekirina amûrê, rasterast rêyên germ ên `itun_pkt` û `itun_mux` tê pîvandin.

| Senaryo | Naver | Yekî |
| --- | --- | --- |
| `ipv6_parse` | Şîrovekirina sereka IPv6 ya dirêjahiya sabîr û pêtandina li gorî naneiya armancê, bi tevliheviya pakêtên rûbarî, xweşî û komî | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Veguherandina checksum-a TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Komkirina wergirtina beşên heman ceriyê | `batch` |
| `gso_tcp` / `gso_udp` | Dabeşkirina nûvekirina super-paketê | `split` |
| `mux_cache_hit` | Veqetandina piştî lêgirtina cache-a ceriyê | `batch` |
| `mux_lpm_miss` | Piştî valakirina cache, pêkanîna lihevhatina prefîksa herî dirêj | `batch` |

### Sûîta Dûn-ba-Dûn

Senaryoya domandî `serve_local` li ser `MockTunPair` loopback-a tevahî dimeşîne: aliyê din daxwazê dixe, tora vîrûel naneiya û portan diguherîne û bersivê vedigire, aliyê din bersivê dixwe. Yek serkevtin pîvîna wergirtina pakeyan ji amûrê, pêtandina, dabeşkirina havzeya, belavkirina torê û nûvekirina amûrê digire.

`--real-tun` senaryoya `real_tun` zêde dike û heman loopback li ser amûrên rastîn dimeşîne:

- Linux: du agahdariyên `itun+vnet_hdr` û `itun`.
- macOS: `itun` li ser `utun`.
- Windows: `itun` li ser Wintun.

Piştî çalakbûna taybetmendiya `cmp`, senaryoyên rastîn heman xetên berhevkirinê yên `tun-rs` jî dimeşînin.

### Rêbaza Pîvandinê

Her senaryo berîdestê komek kar kalîbre dike da ku yek nimûne nêzîkî pencereya armanc bibe, paşê 31 nimûne berhev dike.

Her du sûît li gorî baytên barê ku amûr rastîn wan guhêrine pîvandinê; ji ber vê yekê xetên platformên cuda rasterast dikarin li hev bêne xwendin.

Her xet raporekê nîşan dide:

- `p50_ns` / `p99_ns`: Dema navendî û 99-perçentîlî ji bo her yekî kar.
- `mpps` / `throughput_gbps`: Ji hejmara pakeyan û baytan a nimûneya navendî tê derxistin.
- `rss_kib`: Bîrîna xwedî ya herî bilind a pêvajoyê.
- `sys_cnt` / `ctx_sw`: Guherînên bingehê yên daxwazî û nedaxwazî; Windows hejmartina wekhev nîne, du stûn herdem sifir in.
- `parity`: Nîşandera diyarker a derxistina vê senaryoyê.

Nîşanderên her du senaryoyên dûn-ba-dûn ji baytan têne girtin ku amûr rastîn wan vedigire; ji ber vê yekê vegerandina pakêtê şaş nîşandera diguherîne, nebûna vegerandinê jî xeta wê dike naxwe.

Xetên ku destûra armanc nagihîjin, vekirina amûrê ser neketibe an di pîvandinê de xeletî çêbibe, wekî "naxwe" tên nîşandan û di berhevkirina nîşandera rapora de nayên hesibandin.

## Parametroyên Rêza Dîrokê

Parametroyên dema karkirinê piştî `--` ne:

- Parametroyên cih `pkt`, `tun`, `all`: Hilbijartina sûîtê, bi default `all`.
- `--json`: Raporekî JSON li derxistina standarta derdixe, ji bo şîroveyî skripta berhevkirina pir-lîsteyî.
- `--real-tun`: Senaryoyên amûrên rastîn ên pêdivî bi mîrî zêde dike.
- `--sec <çirsek>`: Pencereya armanc ji bo yek nimûneyê, navbera `0.001` heta `1.0`, bi default `0.05`.
- `--filter <jê-bêje>`: Tenê xetên ku navê senaryo an navê encamê wê jê-bêjeyê dihewînin têne parastin.
- `--bench`: Nîşana ku Cargo ji ber bijartina `harness = false` dide, bername wê derbas dike.

`--features cmp` taybetmendiya dema kuncandinê ya Cargo ye, ne parametreya dema karkirinê; ew encama berhevkirina `tun-rs` dike dabeşî binaryê.

Parametroyên nenas li derxistina std-stdê tên nivîsandin û paşê tên derbas kirin; skriptên derve dikarin parametroyên xwe zêde bikin bêyî ku berhevkirina dirêj raweste.

## Rapora JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "Modela CPU"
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

Qadên hejmarî tenê cih nîşan didin, ne encamên pîvandinê.

Ravekirina qadan:

- `parity`: Tenê `senaryo/encam: nîşandera derxistinê` ji bo xetên ku naxwe nayên girtin; piştî rêzkirinê hash tê girtin, bi dema derengî re têkildar nîne; ji ber vê yekê lîsteyên cuda, kuncandinên cuda, heke derxistin wekhev be, heman nirxê didin.
- `meta`: Sîstema operasyonê, mimarî, astê paralellî ya gihîştbar û modela CPU ya bi hewlê tê dîtin.
- `unit`: Hejmara caran ku yek yekî demê tê kirin, mînak yek paket, yek kom an yek beşkirin.
- `iter`: Hejmara yekîyan di yek nimûneyê de.
- `skip`: Heke ne valî be, wateya xeta wê tune ye; qadên din ên hejmarî sifir in.

Xetên naxwe di nîşandera rapora de nabe: yek car kêmasiya destûrê an meşûrîtî amûrê wekî nêzê di ne diyarkeriya derxistinê de nîne; skripta berhevkirinê tenê berhevkirina ka kîjan senaryo naxwe û sedemê wê.

## Berhevkirina Pir-Lîsteyî

`bench/bench.js` li gorî lîsteya xizînan a `~/.config/action/bench.js` her xizînekê bi awayekî xerûjî kompile dike û daneyan kom dike, rapora orîjînal dinivîse li `bench/data/<xizîn>.json`, piştî kontrolkirina nîşandana di nav xizînan de grafîkan dikişîne, û xulasî û detayên li `i18n/zh/bench.md` û `bench/detail.md` ya her crate-a hatî nirxandin diyar dike: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` û rêzikên karta torê ya rastîn ên `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # Hemû lîsteyên di lîsteyê de
./itun_bench/bench/bench.js --local         # Tenê ev lîste
./itun_bench/bench/bench.js --host n1,winyx # Lîsteyên diyarkirî
./itun_bench/bench/bench.js --real-tun      # Xetên amûrên rastîn zêde dike û --features cmp bikar tîne
./itun_bench/bench/bench.js --render        # Berhevkirin nake, bi cache vegerîne
./itun_bench/bench/bench.js --offline       # Girêdanên SVG yên heyî dipareze, hîna nake
./itun_bench/bench/bench.js --timeout 1800  # Sînorê dema derbasî ji bo yek lîsteyê, bi default 1800 çirsek
```

Berhevkirin bi rêya pêlîta demkî tê nivîsandin; ji ber vê yekê heke lîste ser nekeve an dem derbas be, encamên herî nû yên baş tên parastin, nebe ku pelên nîv-nivîsî di vê carê de bimeşe.

- Lîsteyên ser neketî ji veqetandina vê carê tên derxistin, lîsteyên din kontrolkirin û çêkirinê didome; tenê heke yek lîste jî neyê, hemû car raweste.
- Berhevkirina komên naxwe, nîşandera rapora, nîşanderên xetên hevpar di navbera malbatên loopback û amûrên rastîn de, û nîşanderên navxweyî yên xetên amûrên rastîn.
- `--render --offline` tenê ji cache de xwendin û tabloyê û grafîkan ji nû ve çêdike.

## Amûrên Rastîn û Berhevkirin

Senaryoyên rastîn pêdivî bi destûra vekirina `/dev/net/tun` (Linux), `utun` (macOS) an Wintun (Windows) heye û tabloyên naneiya û rêyên lîsteya derveyî diguherîne. Pêşniyar dike ku li lîsteya pirr an navbera veqetandî were meşandin.

- Linux bi gelemperî `CAP_NET_ADMIN` dixwaze, macOS root dixwaze, Windows destûra admin dixwaze.
- Lîsteyên bê destûrê xetên rastîn wekî "naxwe" nîşan didin, ne ku berhevkirina hemû car raweste.
- Her du encamên li ser Windows `wintun.dll` bi xwe dişîrovin; heke cihê ne-domandî pêwîst be, `ITUN_WINTUN_DLL` tê danîn, skripta berhevkirinê wê derbasî hawîrdora karkirina dûr dike.

Berhevkirina `tun-rs` tenê dema taybetmendiya `cmp` çalak be heye. Ew naneiya heman IPv6, MTU û rêvîna loopback-a UDP bikar tîne, rêbaza pîvandinê wekî xetên `itun` e; ji ber vê yekê xetên li ser heman lîsteyê dikarin rasterast li hev bêne xwendin.

Xulasîya giştî ya vê kitiyê li «Nirxandina Performansê» ya destpêka nivîsê ye; hemû senaryo û detayên karta torê ya rastîn li «Nirxandina Performansê ya Detayî» ya dawî ne; beşên têkdar ên her crate jî ji heman daxuya daneyan ve çêdibin.

## Test

Hîsêbên ku di rapora de herî hêsan bêdeng xelet dibin bi `tests/` tên girtin: interpolasyona P50/P99, veguherandina lezê, û xetên naxwe di nîşandera rapora de nayên hesibandin. Piştî çalakbûna taybetmendiya `test-util` tê meşandin:

```sh
cargo test -p itun_bench --features test-util
```

## Detayên Pîvandina Performansa

${ ./bench/detail.md }

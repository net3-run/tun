# itun_bench

Seata deuchainn coileanaidh rianachd pàigean `itun` agus bho cheann gu ceann.

Cruinneachadh aon-ghnè de thrath, dàimh gach aonaid P50/P99, RSS, àireamhaichean sionnachadh co-theacs is brath-chlàr toraidh deimhnich; ruith air innealan cuimhne gun ùghdarrachd, agus dùmhair ris na gnìomhaireachdan eile air innealan TUN fìor.

Is e inneal a tha seo airson cleachdadh anns an sgìr-obrach, nach eil air fhoillseachadh taobh a-muigh; is e `examples/bench.rs` an bheileag, le dà `[[bench]]` le `harness = false`.

## Deuchainn Coileanaidh

${ ./bench.md }

## Cleachdadh Bunaiteach

```sh
# Ruith na dà sheata le toradh JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Deuchainn rianachd pàigean a-mhàin
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Cur ris cearcall TUN fìor; feumail cead airson /dev/net/tun, utun no Wintun a fhosgladh
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Faodaidh aon harness a ruith gu dìreach cuideachd:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Seata

### Seata Rianachd Pàigean

Gun inneal a fhosgladh, thomhas slighe theata `itun_pkt` is `itun_mux` gu dìreach.

| Suidheachadh | Datt | Aonad |
| --- | --- | --- |
| `ipv6_parse` | Parsaich ceann IPv6 fad chunbhalach agus sgrìobh a rèir seòladh-ama, le measgachadh pàigean ro-lùbhte, slabhraidh-innse is grùpa-ghiùlain | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Ath-sgrìobh seòl-choimeas TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Cruinneachadh fhaigh aon bhata de roinnean an aon shrutha | `batch` |
| `gso_tcp` / `gso_udp` | Roinneadh sèinda aon phàig super | `split` |
| `mux_cache_hit` | Roinn an dèidh buaidh air càch-laid | `batch` |
| `mux_lpm_miss` | Cothromachadh roimh-ghnìomh as fhada às dèidh an càch a fhalamhachadh | `batch` |

### Seata Bho Cheann gu Ceann

Is e `serve_local` an suidheachadh àbhaisteach, a ruith cearcall-tille làn air `MockTunPair`: thèid iarrtasan a chur a-steach air an taobh eile, nì an lìonra virtual eadar-mhalairt seòladh is port an toiseach, agus thèid tilleadh; nì an taobh eile cleachdadh air an fhreagairt. Aon ruathar a chòmhas inneal-pàig fhaigh, sgrìobhadh, pùl-sgar, lìonra-siubhail is inneal-siubhail.

Bidh `--real-tun` a' cur ris an t-suidheachadh `real_tun`, a ruith an aon chearcall air inneal fìor:

- Linux: dà cho-ghnàthaiche, `itun+vnet_hdr` is `itun`.
- macOS: `itun` air `utun`.
- Windows: `itun` air Wintun.

Às dèidh an fheart `cmp` a chum, ruithidh an suidheachadh fìor loidhne coimeas `tun-rs` cuideachd.

### Tomhas

Airson gach suidheachadh, thèid aon bhat-obrach a chur ri chèile an toiseach gus aon shamall a chur faisg air an uinneag targaid, an uair sin cruinneachadh 31 samall.

Bidh an dà sheata a' cunntadh a rèir bhaitean-tùs a chaidh a ghiùlan leis an inneal, mar sin faodar loidhnichean air foirm-eile a leugh gu dìreach.

Riportair gach loidhne:

- `p50_ns` / `p99_ns`: ùine chuibheasach is ceann-ear 99 gach aonad-obrach.
- `mpps` / `throughput_gbps`: stèidhichte air àireamh pàigean is bhaitean den shamall chuibheasach.
- `rss_kib`: ìre as àirde chuibheas-cuimhne a' phròiseis.
- `sys_cnt` / `ctx_sw`: sionnachadh co-theacs an-cuid is neo-an-cuid; chan eil cunntadh co-fhreagarrach aig Windows, mar sin bidh an dà phlùch an-còrr niallas.
- `parity`: brath-chlàr deimhneach toraidh an t-suidheachaidh seo.

Tha brath-chlàran an dà sheata bho cheann gu ceann air an gabhail bho bhaitean a dh'fhalbh dha-rìribh leis an inneal, mar sin bidh pàig ceàrr a' cur air ais ag atharrachadh a' bhrath-chlàir, agus chan eil pàig a tilleadh a' dèanamh an loidhne leum.

Thèid gach loidhne far nach eil an àireamh-rèidh air an uiread ruathar, far a theip air an inneal a fhosgladh, no far a bheil mearachd san tomhas, a chomharrachadh gu lèir mar leum, agus chan eil iad ann a dh'àireamh airson coimeas brath-chlàr an aithris.

## Paramadairean Ìne-làraidh

Tha paramadairean-runn suidhichte às deidh `--`:

- Paramadairean-suidhe `pkt`, `tun`, `all`: tagh seata; is e `all` an àbhaisteach.
- `--json`: clòr aithris JSON air an toradh stannardach, airson a bhith air a pharsach le sgriobt cruinnidh ioma-eòine.
- `--real-tun`: cur ris suidheachaidhean inneal-fìor a tha a' feum ùghdarrachd.
- `--sec <diogan>`: uinneag targaid aon shamall, raon `0.001` gu `1.0`, àbhaisteach `0.05`.
- `--filter <fo-shreath>`: an loidhnichean aig a bheil an fo-shreath sa ainm-suidhe no sa ainm-gnìomhaireachd.
- `--bench`: comharra a bheir Cargo gu targaid `harness = false`, a dhì-chuimhnich a' phrògram.

Is e feart ùine-ghrùdaig Cargo a th' ann an `--features cmp`, chan e paramadair-runn; bheir e an gnìomhaireachd coimeas `tun-rs` a-steach don dà-dhà.

Thèid paramadairean do-ait a chlòr air an mhearachd stannardach agus an uair sin a dhì-chuimhneachadh, gus am faod sgriobt-cuairteachadh paramadairean aca fhèin a chur ris gun stad air cruinneachadh fada.

## Aithris JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "modh CPU"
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

Tha raointean àireamhaichte a' sealltainn suidhe a-mhàin, chan e toraidhean tomhais.

Mìneachadh raointean:

- `parity`: a' còmhdach `suidheachadh/gnìomhaireachd:bhrath-chlàr-toraidh` airson loidhnichean nach deach leum a-mhàin, a chur air òrdugh an uair sin hash, gun bheachd air ùine; mar sin bidh aon luach aig gach eòine is togalaichean eile aon uair 's gu bheil an toradh co-ionann.
- `meta`: siostam-obrachaidh, cruth, comas parallelach is modh CPU air a lorg air an dàn.
- `unit`: àireamh de thursan a chaidh a dhealbhadh aig aon aonad-tìme, mar aon phàig, aon bhat no aon roinn.
- `iter`: àireamh aonadan ann an aon samall.
- `skip`: ma tha e neo-fhalamh, chan eil an loidhne air a thomhas, agus tha na raointean àireamhaichte eile niallas.

Chan eil loidhnichean leum ann am brath-chlàr an aithris: teip cead aon uair no inneal buailteach chan eil e co-ionann ri toradh do-shinn; nì an sgriobt cruinnidh coimeas fa leth dè na suidheachaidhean a chaidh leum agus carson.

## Cruinneachadh Ioma-Eòine

`bench/bench.js` a' cruthachadh gu nativy is a' cruinneachadh air gach òstach bhon liosta òstachdair aig `~/.config/action/bench.js`; a' sgrìobhadh nan taicsearan tùsail gu `bench/data/<òstach>.json`; a' dearbhadh a' chlùis-mhùgainn eadar-òstachdair mus seòla na seòladairean; agus a' dèanamh seallaidh chùil-seallaidh is mion-fhiosrachaidh ann an `i18n/zh/bench.md` is `bench/detail.md` airson gach crate a thathar a' tomhas: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` is cuideachd `itun_linux`, `itun_mac`, `itun_win` (co-fhreagair ri sreathan eadar-aghaidh lìonaidh fhìor).

```sh
./itun_bench/bench/bench.js                 # gach eòine anns an liosta
./itun_bench/bench/bench.js --local         # an eòine seo a-mhàin
./itun_bench/bench/bench.js --host n1,winyx # eòinean sònraichte
./itun_bench/bench/bench.js --real-tun      # loidhnichean inneal-fìor a chur ris, le --features cmp
./itun_bench/bench/bench.js --render        # gun chruinneachadh, render-a-rithist a rèir càch
./itun_bench/bench/bench.js --offline       # ceanglaichean SVG a chum, gun togail
./itun_bench/bench/bench.js --timeout 1800  # cearcall uaireadar balla aon eòine, àbhaisteach 1800 diog
```

Tha an cruinneachadh a' sgrìobhadh tro dhreòchail, mar sin nuair a theip air eòine no cunnrt, cumar an toradh math mu dheireadh, agus cha mhìirhear faclan leth-sgrìobhte a-steach don chuibhle seo.

- Thèid eòinean a theip a thoirt air falbh bhon mheasgachadh cuirte seo, agus leanas eòinean eile le dearbhadh is render; chan eil an cuibhle gu lèir a' stad ach a-mhàin ma tha aon eòine air fhàgail.
- Coimeas seata leum, brath-chlàr an aithris, brath-chlàran loidhnichean co-roinnte eadar teaghlach cearcall is teaghlach inneal-fìor, agus brath-chlàran taobh a-staigh loidhnichean inneal-fìor.
- Bidh `--render --offline` a' leugh a-mhàin an càch agus a' gine a-rithist clàran is grafagan.

## Innealan Fìor is Coimeas

Feumaidh suidheachaidhean fìor cead air `/dev/net/tun` (Linux), `utun` (macOS) no Wintun (Windows) a fhosgladh, agus atharraichidh iad seòladairean is taoblaidean-lùbhte an t-seid. Molaidh innealan sònraichte no àite-ainm air a dhìon.

- Mar as trice feumaidh Linux `CAP_NET_ADMIN`, feumaidh macOS root, is feumaidh Windows cead an rianachdair.
- Bidh eòinean gun chead a' comharrachadh loidhnichean fìor mar leum, chan ann a' stad a' chuibhle cruinnidh gu lèir.
- Air gach taobh air Windows, nì na gnìomhaireachdan parsach `wintun.dll` aca fhèin; nuair a dh'fheumas tu suidhe neo-àbhaisteach, suidhich `ITUN_WINTUN_DLL`, agus bheir an sgriobt cruinnidh seachad e don àrainneachd-runn fada.

Chan eil coimeas `tun-rs` ann ach nuair a tha an feart `cmp` air a chum. Bidh e a' cleachdadh an aon seòlaidhean IPv6, MTU is sruth cearcall UDP, agus tha an tomhas co-ionann ri loidhnichean `itun`, mar sin faodar loidhnichean air an aon eòine a leugh gu dìreach.

Tha cuairt-sealladh air an t-seata seo ann an «Tomhas Cothromachd» aig toiseach na dàta; faodar gach seusan is mion-fhiosrachadh air eadar-aghaidh lìonaidh fhìor a lorg ann an «Mion-fhiosrachadh Tomhas Cothromachd» aig deireadh na dàta; chaidh gach earrann co-fhreagair airson gach crate a ghinteadh leis an aon chuairt dhàta.

## Deuchainn

Tha `tests/` a' còmhdach an àireamhachd as fhasa a dhuiligeadh gu sàmhach anns an aithris: eadar-mhìneachadh P50/P99, atharrachadh ìre, agus nach eil loidhnichean leum ann am brath-chlàr an aithris. A-rithist às dèidh an fheart `test-util` a chum:

```sh
cargo test -p itun_bench --features test-util
```

## Mion-fhiosrachadh Deuchainn Coileanaidh

${ ./bench/detail.md }

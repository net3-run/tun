# itun_bench

Suíte phacéadaíochta agus clabhras feidhmíochta ó phointe go pointe do `itun`.

Bailíonn sé tréimhse, moill P50/P99 in aghaidh an aonaid, RSS, comhairimí atsocruithe comhthéacs, agus dhuillimh aschair dhéanta go hanfhoirmeach; is féidir é a rith ar innill iolraíochta gan bhunphráibhsiú agus ar inneall TUN fíor chomparáid a dhéanamh le hinnealtóga eile.

Is uirlis inmheánach an oibreáin í, nach gcaithtear amach; is iad `examples/bench.rs` agus dhá `[[bench]]` ina bhfuil `harness = false` na cúlraí.

## Clabhras Feidhmíochta

${ ./bench.md }

## Úsáid Bhunúis

```sh
# Rith an dá shuíte agus aschur mar JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Tástáil ar phacéadaíocht amháin
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Cuir an gciorcal TUN fíor leis; teastaíonn cinní chun /dev/net/tun, utun nó Wintun a oscailt
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Is féidir aon chiníon a rith go díreach:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suíte

### Suíte Phacéadaíochta

Ní oscailtear aon inneall; tomhaistear na bealaí te in `itun_pkt` agus `itun_mux` go díreach.

| Cás | Ábhar | Aonad |
| --- | --- | --- |
| `ipv6_parse` | Parsáil ceann IPv6 fhiteannaigh agus scagadh de réir seideal, pacéistí riadaithe, inláisteachta agus grúpa-phacéistí measctha | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Athscríobh suimí bailíochta TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Comhcheangal glacadh roinníní ar an gcadhalchaint chéanna | `batch` |
| `gso_tcp` / `gso_udp` | Roinniú seoladha páicéid shupair | `split` |
| `mux_cache_hit` | Dáileach idir shruthanna tar éh caitcinn chosaíneachta na srutha | `batch` |
| `mux_lpm_miss` | Maithiú réimse is faide tar éh caitcinn a ghlanadh | `batch` |

### Suíte ó Phointe go Pointe

Ríomhtar an gciorcal slán sa chás réamhshocraithe `serve_local` ar `MockTunPair`: cuireann an peir iarratas isteach, athraíonn an t-éadán virtualiseáil seiceáil agus portanna agus seolann ar ais, agus teagmhaíonn an peir an freagra. Cuireann an gcúil chomh iomlán faoi ghlacadh pacáiste ag an inneall, scagadh, deighliú an phuile, dáileach éadánach, agus seoladh ag an inneall.

Cuirtear an gcás `real_tun` leis ag `--real-tun`, a ríomhann an gciorcal céanna ar inneall fíor:

- Linux: dhá shocrú, `itun+vnet_hdr` agus `itun`.
- macOS: `itun` ar `utun`.
- Windows: `itun` ar Wintun.

Nuair a bhíonn an ghné `cmp` cinnithe, ríomhtar líne an `tun-rs` mar iompar i ngnáth chásanna fíor freisin.

### Bealach Tomhaiste

Calabhráiltear comhéifeacht oibre ar shon gach cás ar dtúis, ionas go mbeadh sampla amháin gar don urlár sprioc, agus ansin bailítear 31 sampla.

Dáileachtair an dá shuíte de réir na mbeart laide a iompraíonn an t-inneall i ndáirí, mar sin is féidir línte ar phlátaí éagsúla a chur i gcomparáid go díreach.

Tugann gach líne:

- `p50_ns` / `p99_ns`: Am meánach agus am 99 péicintíreach in aghaidh an aonaid oibre.
- `mpps` / `throughput_gbps`: Ábhair ón líon pacáistí agus beart sa sampla meánach.
- `rss_kib`: Cuimhne tuirbhin ísean an choinníoll.
- `sys_cnt` / `ctx_sw`: Athsocruithe comhthéacs do-volontair agus neamh-dho-volontair; níl comhairimí comhoiriúnaithe ag Windows, agus is nialas buan na beirta cholúin.
- `parity`: Dhuillinn dhéanta aschair an cháis.

Tá dhuillinneacha an dá chás ó phointe go pointe tarraingt ó na beart a seolann an t-inneall i ndáirí; mar sin, mura seoltar pacáiste ceart, athróidh an duillinn, agus mura seoltar aon phacáiste, déanfar an líne sin a shalannú.

Líní a sháraíonn spriocchúil chomh iomlán, a bhfaillíonn chun an t-inneall a oscailt, nó a gceann a fhaillíonn sa tomhaiste, léirítear iomlán mar shalannaithe agus ní chuirtear iad san iomaireacht dhuillinneach an tugais.

## Paraiméid Chinnlíne

Tá paraiméid rith amach i ndiaidh `--`:

- Paraiméid suímh `pkt`, `tun`, `all`: roghnaigh suíte, bunoscion `all`.
- `--json`: Prionnaigh a thugáil JSON ar aschur caighdeánach, chun scripte bailithe iolraíochta a pharsáil.
- `--real-tun`: Cuirtear cásanna fíor-inneall a theastaíonn cinní leo leis.
- `--sec <soicind>`: Urlár sprioc an tsampla aonair, raon `0.001` go `1.0`, bunoscion `0.05`.
- `--filter <fo-éid>`: Coinnigh línte a bhfuil an fo-éid sa ainm cás nó san ainm innealtóige iontu.
- `--bench`: Comhar a sholáthraíonn Cargo do sprioc `harness = false`, déanann an clár dearmad.

`--features cmp` is gné compaeailte Cargó í, ní paraiméad rith; cuireann sí `tun-rs` mar innealtóig iompair isteach san uillinn.

Priontaítear paraiméid anaithnid go h-earráid chaighdeánach agus déanann dearmad orthu; is féidir le scripte aicse a pharaiméad féin a chur leis gan an baile a dhéanamh ar bhailiú fada.

## Tugáil JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "Cineál CPU"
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

Léiríonn na réimsí uimhríocha suíomh amháin, ní torthaí tomhaiste.

Míniú réimsí:

- `parity`: Cuimsíonn sé línte `cás/innealtóig:duillinn aschair` nach salannú iad amháin, ordaithe agus hasaithe, gan b'ábhair le hatháir an t-am; mar sin, mura n-athraíonn an t-aschur, faighfear an luach céanna ar iolraí éagsúla agus ar thógáil éagsúla.
- `meta`: Córas oibriúcháin, cumraíocht, céim comhpharálachta agus cineál CPU a dhéantar iarracht a aithint.
- `unit`: Líon gníomhú laistigh d'aonad ama, mar shampla pacáiste amháin, baist amháin nó roinniú amháin.
- `iter`: Líon aonad in sampla amháin.
- `skip`: Má tá sé neamh-fholamh, léiríonn sé nach tomhástar an líne, agus is nialas iad na réimsí uimhríocha eile.

Ní thagann línte salannaithe isteach san iomaireacht dhuillinneach an tugais: ní chomhionann faillí cinní nó gealltú inneall gan ábhair an t-aschur, déanann an scripte bailithe comparáid ar leith ar na cásanna a salannaítear agus ar a gcúis.

## Bailiú Iolraíochta

Déanann `bench/bench.js` compordú úinéireachta agus glacadh sonraí ar gach foins amháin de réir liosta na bhfoinse ó `~/.config/action/bench.js`, scríobhann sé na tuairgeoí amh isteach i `bench/data/<foins>.json`, díreann sé an tsubair idir-foinse agus uasluchtaíonn sé na cartain, agus seinneann sé an t-achomhair agus na sonraí i `i18n/zh/bench.md` agus `bench/detail.md` gach aon crate a thomhaistear: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` agus na haontanna a fhreagraíonn do línte na gcaird líonra fíora: `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # gach hósteal san aicsí
./itun_bench/bench/bench.js --local         # an t-áit seo amháin
./itun_bench/bench/bench.js --host n1,winyx # na hósteal sáraithe
./itun_bench/bench/bench.js --real-tun      # Cuirtear línte inneall fíor leis, agus --features cmp á úsáid
./itun_bench/bench/bench.js --render        # Gan bailiú, éiríú arís ó gheadaist
./itun_bench/bench/bench.js --offline       # Coinnigh naisc SVG atá ann cheana, gan uaslódáil
./itun_bench/bench/bench.js --timeout 1800  # Teorainn uaireadóir aon hósteal, bunoscion 1800 soicind
```

Déantar an baile trí chomhpháirt ghéaraithe, mar sin coinnítear torthaí maith an uile den amú nuair a sháraíonn nó a fhágtar an t-íocaíocht, gan faidhne leath-scriota a chur sa scraith seo.

- Scaoileann iolraí faillithe as an gcomhcheangal seo, leanann iolraí eile le bailliú agus éiríú; ní sháraítear an scraith iomlán ach amháin nuair nach bhfuil ceann ar bith fágtha.
- Déanann sé comparáid ar shraith salannaithe, duillinneach tugais, duillinneach línte a roinnear idir teaghlach ciorcail agus teaghlach inneall fíor, agus duillinneach laistigh de línte inneall fíor.
- Ní léann `--render --offline` ach an gheadaist chun táblaí agus graf a athghiniúint.

## Inneall Fíor agus Iompar

Teastaíonn cinní chun `/dev/net/tun` (Linux), `utun` (macOS) nó Wintun (Windows) a oscailt do chásanna fíor, agus déanann siad athrú ar theiblí aindíochta agus ríth an hósteil. Moltair iad a rith ar hósteal sainphurta nó in spás ainmna aontaithe.

- Teastaíonn `CAP_NET_ADMIN` de ghnáth ar Linux, buanmhulláin ar macOS, agus cinní bainistíora ar Windows.
- Léiríonn iolraí gan chead na línte fíor mar shalannaithe, in ionad an bhailiú iomlán a chur in áirit.
- Parsáilann an dá innealtóig ar Windows `wintun.dll` ar leith; nuair a theastaíonn suíomh eile seachas an bunoscion, socraigh `ITUN_WINTUN_DLL`, tabharfaidh an scripte bailithe é chuig an timpeallacht rith ciúin.

Níl an iompar `tun-rs` ann ach nuair a bhíonn an ghné `cmp` cinnithe. Úsáideann sé na seiceálacha IPv6, MTU agus sruth ciorcail UDP céanna, agus tá bealach an tomhaiste comhionann le línte `itun`, mar sin is féidir línte ar an hósteal céanna a chur i gcomparáid go díreach.

Tá achoimre ar an tsuite seo le fáil i gceannteagaird "Tomhas Feidhmíochta" ag tús an doicimh; faighfear na cásanna uile agus sonraí na gcaird líonra fíora i gceannteagaird "Sonraí Tomhais Feidhmíochta" ag deireadh an doicimh; gineadh na gaortha oiriúnacha do gach crate ón gclár sonraí céanna.

## Tástáil

Cuimsíonn `tests/` na ríomhais is láimhe le gann-earráid sa tugaí: iontráil P50/P99, tiontú ráta, agus línte salannaithe a ní chuireann san iomaireacht dhuillinneach. Cuirtear ar aghaidh nuair a bhíonn an ghné `test-util` cinnithe:

```sh
cargo test -p itun_bench --features test-util
```

## Mionsonraí Clabhrais Feidhmíochta

${ ./bench/detail.md }

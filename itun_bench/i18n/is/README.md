# itun_bench

Pökkunarhagnun- og enda-til-enda þægindasafn fyrir `itun`.

Safnar sameiginlega flæðihraða, P50/P99 seinkun á einingu, RSS, samhengisskiptingatal og ákveðnum úttakafingrum, virkar bæði án sérstakra réttinda á minnisgerð og getur borist við aðrar útfærslur á raunverulegri TUN-gerð.

Verkfæri sem notað er inni í vinnusvæðinu og ekki gefið út fyrir almenning; inngangspunktur er `examples/bench.rs` og tveir `[[bench]]` með `harness = false`。

## Þægindarætur

${ ./bench.md }

## Grundvallanotkun

```sh
# Keyra bæði söfnin og skila sem JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Mæla aðeins pökkunarhagnun
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Bæta við raunverulegu TUN-slík; krefst réttinda til að opna /dev/net/tun, utun eða Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Hægt er líka að keyra einn harness beint:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Safn

### Pökkunarhagnunarsafn

Opnar enga gerð, mælir beint heita leiðina í `itun_pkt` og `itun_mux`.

| Scenarió | Efni | Eining |
| --- | --- | --- |
| `ipv6_parse` | Skýra fastlengdar IPv6-höfuð og síga eftir markslóð, blanda af gangværum, tengjalokáls- og hópsendingarpökkum | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Endurræfa TCP/UDP skilmunartölu | `pkt` |
| `gro_tcp` / `gro_udp` | Inntökusamhjöfð á lota af sömu straumdeilingum | `batch` |
| `gso_tcp` / `gso_udp` | Sendingardeiling eitt stórpökk | `split` |
| `mux_cache_hit` | Straumskiptan eftir gaskunartraff | `batch` |
| `mux_lpm_miss` | Hreinsa gaskuna og ganga í lengsta fyrirspilssamsvörun | `batch` |

### Enda-til-enda safn

Sjálfgefið scenarió `serve_local` keyrir fullt slík á `MockTunPair`: andstæðli skautar beiðnir, gagnsvæðið skiptir slóðum og gáttum og sendir til baka, andstæðli notar svarið. Eitt farþekur fengur gerðarinntöku, sípun, safnskipan, gagnsvæðismun og gerðarsendingu.

`--real-tun` bæta við scenariói `real_tun`, keyrir sama slík á raunverulegri gerð:

- Linux: tveir stillingar, `itun+vnet_hdr` og `itun`.
- macOS: `itun` á `utun`。
- Windows: `itun` á Wintun。

Eftir að `cmp` eiginleiki er virkaður, keyra raunscenaríót líka `tun-rs` samanburðarlínu.

### Mælingarmálafar

Hvert scenarió þyrri fyrst lotu af vinnu svo eitt sýni nái markmiðsvindunum, og safnar síðan 31 sýnum.

Báð söfnin talin eftir raunverulegum burðarþungi gerðarinnar, svo línur frá mismunandi stökum séu beint samanburðarhæfar.

Hver lína skila:

- `p50_ns` / `p99_ns`: mið- og 99 tíundatals seinkun á einingarvinnu.
- `mpps` / `throughput_gbps`: leið af pökkunum og bytunum í miðsýninu.
- `rss_kib`: hámarkshaldandi minnisnýting ferlisins.
- `sys_cnt` / `ctx_sw`: frjáls og ófrjáls samhengisskiptan; Windows hefur ekki viðeigandi tal, báðir dálkar alltaf núll.
- `parity`: ákveðinn úttakafingur fyrir scenarió.

Fingur báðra enda-til-enda scenaríóa eru teknir úr bytunum sem gerðin raunverulega sendir til baka, svo rangpökk breyti fingrinu og skortpökk geri linuna yfir skipa.

Línur sem ná ekki markmiðsfjöldafarþekur, gerðin opnast ekki eða mælingin villist, merkt heil sem yfir skipa og tekjast ekki með í fingursamanburð.

## Línuritstafirmerki

Keyrslutímaparametrar eru fyrir aftan `--`:

- Staðsetningsarg `pkt`, `tun`, `all`: velja safn, sjálfgefið `all`.
- `--json`: prenta JSON skila á staðlaðri útleiðslu, fyrir margstaða safnskript.
- `--real-tun`: bæta við raungerðarscenaríótum sem krefjast sérstakra réttinda.
- `--sec <sekúndur>`: markmiðsvindun fyrir eitt sýni, bil `0.001` til `1.0`, sjálfgefið `0.05`.
- `--filter <hlutstafir>`: halda aðeins línur sem innihalda undirstafirna í scenarió- eða útfærsluorði.
- `--bench`: merki sem Cargo sendir til `harness = false` markmiða, forritið hunsað.

`--features cmp` er Cargo umfestistíma eiginleiki, ekki keyrslutíma parametrur; hann tekur `tun-rs` samanburðarútfærslu inn í tvínernið.

Óþekktir parametrar prentaðir á staðlaða villu og hunsaðir, safnskript getur bætt við eigin parametra án þess að stöðva langt safn.

## JSON skila

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU gerð"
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

Tölufelð eru aðeins staðsetningar, ekki mælingar.

Feldskýringar:

- `parity`: þekur aðeins `scenarió/útfærsla:úttakafingur` á óyfirskipuðum línum, röðað og hasuð, óháð seinkun, svo mismunandi stöðvar og umfestitímar fá sama gildi ef úttakið er það sama.
- `meta`: stikaframiðbúnaður, bygging, viðeigandi samsíða viðvirkun og aðgilds CPU gerð.
- `unit`: fjöldi keyra á tímaeiningu, t.d. eitt pökk, lota eða deiling.
- `iter`: fjöldi eininga í eitt sýni.
- `skip`: ef ekki auð, línan var ekki mæld, aðrar tölur núll.

Yfirskipaðar línur fara ekki í skilafingur: ein sérstök réttinda villa eða gerð í notkun þýðir ekki óvissu úttaki, safnskript ber saman sem scenaríót voru yfirskipuð og af hverju.

## Margstaðasafn

`bench/bench.js` skráir um `~/.config/action/bench.js` staðalista og safnar línulega á hverju, skrifar hrá skila í `bench/data/<staða>.json`, skilað yfir-staða fingri og hleður upp töflum og ritlar yfirlits- og smáatriðainnslóð í `i18n/zh/bench.md` og `bench/detail.md` fyrir hverja mældu crate: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` og raunnetlínur `itun_linux`, `itun_mac`, `itun_win`。

```sh
./itun_bench/bench/bench.js                 # Allir stöðvar á lista
./itun_bench/bench/bench.js --local         # Aðeins þessi staða
./itun_bench/bench/bench.js --host n1,winyx # Tiltekiðir stöðvar
./itun_bench/bench/bench.js --real-tun      # Bæta raungerðarlínur og nota --features cmp
./itun_bench/bench/bench.js --render        # Ekki safna, endurrætta úr gögn
./itun_bench/bench/bench.js --offline       # Halda eldri SVG tengilum, ekki hlaða
./itun_bench/bench/bench.js --timeout 1800  # Veggjartími hámark per staða, sjálfgefið 1800 sek.
```

Safn fer í gegnum tímabils eyrað, svo ef stað villist eða tímarúmin rennur út heldur síðasta góða niðurstöðunni, ekki hálfskrifað skrá í þetta safn.

- Villandi stöðvar tekjarnir úr þessari sameiningu, aðrir stöðvar framhaldið af stað að skila og rita; aðeins ef enginn staða er eftir stöðvað safnið.
- Samanburður yfirskipaðra safna, skilafingri, enda-til-enda ætt og raungerðarætt samlinna fingri, og fingri innan raungerðarlinna.
- `--render --offline` les aðeins gögn og endurgeldur töflur og ritl.

## Raungerðir og samanburður

Raunscenaríót krefjast réttinda til að opna `/dev/net/tun` (Linux), `utun` (macOS) eða Wintun (Windows), og breyta slóðum og leiðatöflum verðmáls. Mælt er með að keyra á sérstökum stöðum eða einangruðum navnsvæðum.

- Linux krefst yfirleitt `CAP_NET_ADMIN`, macOS krefst root, Windows krefst stjórnandaréttinda.
- Óheimila stöðvar merki raunlinur sem yfir skipa, ekki stöðva heila safnið.
- Windows útfærslur báðar skilja sjálfar `wintun.dll`; ef ekki sjálfgefin staðsetning, stilla `ITUN_WINTUN_DLL`, safnskript sendir það í fjar keyrsluumhverfi.

`tun-rs` samanburður er aðeins til þegar `cmp` eiginleiki er virkaður. Það notar sömu IPv6 slóðir, MTU og UDP slíkþungi, mælir með sömu málafar og `itun` línur, svo línur á sama stöðvar séu beint samanburðarhæfar.

Yfirlit yfir safnið sjá „Þægindarætur" yfir brjóð, allir scenaríót og raungerðar smáatriði sjá „Þægindarætur smáatriði" neðst; samsvörunir hverrar crate er sameiginlegt safnið.

## Prófun

Reikni sem auðveldast villist á haggreiði í skilum er þakið af `tests/`: P50/P99 innmörkun, hraðaskipting og yfirskipaðar línur fara ekki í skilafingur. Keyra með `test-util` eiginleika:

```sh
cargo test -p itun_bench --features test-util
```

## Þægindarætur smáatriði

${ ./bench/detail.md }

# itun_bench

Set cymhariaeth perfformiad trin paciau a phen i ben ar gyfer `itun`.

Casglu trwydded, oedi P50/P99 fesun uned, RSS, cyfrif trosglwyddiadau cyd-destun a hogyn allbwydd bennedig yn gyson; gellir gweithredu ar ddyfais mewnoll heb bwerau ac ar ddyfais TUN wirioneddol i gymharu â gweithgareddau eraill.

Doffer am ddefnydd mewn ardal gwaith, heb ei gyhoeddi'n gyhoeddus; yna yw'r pwyntiau myned: `examples/bench.rs` a dau `[[bench]]` â `harness = false`.

## Cymhariaeth Perfformiad

${ ./bench.md }

## Defnydd Sylfaenol

```sh
# Gweithredu dau set ac allboda fel JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Mesur trin paciau yn unig
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Ychwanegu cylchdro TUN wirioneddol; rhaid agor /dev/net/tun, utun neu Wintun (pwerau angenrheidiol)
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Gellir gweithredu un harness unigol hefyd:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Setiau

### Set Trin Paciau

Dim agor dyfais; mesur llwybr poeth `itun_pkt` a `itun_mux` yn uniongyrchol.

| Senario | Cynnwys | Uned |
| --- | --- | --- |
| `ipv6_parse` | Dehongli pen IPv6 sefydlog a hidlo yn ôl cyfeiriad targed, cyfuno paciau rheoliadwy, lleol ar gylchffordd a grwpig | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Ail-ysgrifennu gwirio sum TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Crynodeb derbyn set o ganiat â llif cyson | `batch` |
| `gso_tcp` / `gso_udp` | Rhannu dangos superphac | `split` |
| `mux_cache_hit` | Rhannu arni gwrthdaro â choflen | `batch` |
| `mux_lpm_miss` | Gweddill coflen, dilyn paru rhagell hiraf | `batch` |

### Set Pen i Ben

Yn ddiofyn, mae'r senario `serve_local` yn gweithredu cylchdro cyfan ar `MockTunPair`: mae'r pen gwrthwyneb yn llwytho cais, mae'r rhwyd gartref yn newid cyfeiriadau a phortiau cyn anfon yn ôl, a mae'r pen gwrthwyneb yn defnyddio'r ateb. Mae un taith yn cwmpasu derbyn paciau ar y dyfais, hidlo, ychwanegiad pool, dosbarthu rhwyd a dangos ar y dyfais.

Mae `--real-tun` yn ychwanegu'r senario `real_tun`, yn gweithredu'r cylchdro un yn yr un fath ar ddyfais wirioneddol:

- Linux: dau ffurfweddu, `itun+vnet_hdr` a `itun`.
- macOS: `itun` ar `utun`.
- Windows: `itun` ar Wintun.

Ar ôl gweithredu'r nodwedd `cmp`, bydd y senarioau gwirioneddol hefyd yn gweithredu llinell gyfeirio `tun-rs`.

### Mesur a Chyfrif

Mae pob senario'n calibradu set o waith yn gyntaf i wneud sampl unigol yn agos at y ffenestr targed, yna casglu 31 sampl.

Mae'r ddwy set yn cyfrif ar yterau llwyth a glirir yn wirioneddol gan y dyfais, felly gellir darllen llinellau platfformiau gwahanol yn uniongyrchol.

Mae pob llinell yn adrodd:

- `p50_ns` / `p99_ns`: amser canolig a 99fed cantfed fesun uned o waith.
- `mpps` / `throughput_gbps`: a ddirnodir o nifer y paciau a nifer y yterau sampl canolig.
- `rss_kib`: arswf mewnoll barthus broses.
- `sys_cnt` / `ctx_sw`: trosglwyddiadau cyd-destun gwirfoddolaidd ac anwirfoddolaidd; nid yw gan Windows gyfrifau cyfatebol, mae'r ddwy golofn bob amser yn sero.
- `parity`: hogyn bennedig allbwydd y senario.

Mae hogyn y ddwy senario pen i ben yn dod o yterau a anfonir yn wirioneddol gan y dyfais, felly gall pac wedi'i anfon yn anghywir newid y hogyn, a phac ddim ei anfon yn gwneud y llinell yn caewyd.

Mae llinellau heb gyrraedd y nifer targed o dai, agor dyfais wedi methu, neu gwall mesur yn cael eu nodi fel caewyd ar gyfan, ac nid ydynt yn cyfrannu at gyfrif hogyn yr adroddiad.

## Paramedrau Llinell Amarch

Mae paramedrau gweithredu wedi'u lleoli ar ôl `--`:

- Paramedrau safle `pkt`, `tun`, `all`: dewis set, diofyn `all`.
- `--json`: argraffu adroddiad JSON ar allbwydd safonol, ar gyfer scriptiau casglu aml-gweinydd.
- `--real-tun`: ychwanegu senarioau dyfais wirioneddol sy'n angf pwerau.
- `--sec <eiliadau>`: ffenestr targed sampl unigol, ystod `0.001` i `1.0`, diofyn `0.05`.
- `--filter <danlinell>`: dim ond llinellau sy'n cynnwys y danlinell yn enw'r senario neu'r gweithgaredd.
- `--bench`: marc a roddir gan Cargo at ddargedau `harness = false`, yn cael ei chadw gan y rhaglen.

Mae `--features cmp` yn nodwedd cyfansoddiad Cargo, nid paramedr gweithredu; mae'n cyfansoddi gweithgaredd cyfeirio `tun-rs` i'r binell.

Paramedrau anhysbys yn cael eu hysbysu ar wall safonol a thadl, gall scriptiau paratoi atodi eu paramedrau eu hunain heb orfod casgliad hir.

## Adroddiad JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "Model CPU"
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

Mae meysydau rhifol yn dangos lleoliad yn unig, nid canlyniadau mesur.

Esboniad meysydau:

- `parity`: yn gorchuddi `senario/gweithgaredd:hogyn_allbwydd` llinellau heb eu caewyd yn unig, wedi'i drefn a'i hegosio, heb gysylltiad ag oedi, felly bydd gwerth cyson ar gweinyddion gwahanol, adeiladau gwahanol os yw allbwydd yn gyson.
- `meta`: gweithredyn, cyfansoddiad, cyfathgrafiad gwrthgallu a nifer CPU wedi'i ganfod yn well na dim.
- `unit`: nifer gweithrediadau fesun uned amser, er enghraifft un pac, un set neu un rhaniad.
- `iter`: nifer y unedau mewn sampl unigol.
- `skip`: os nad yw'n wag, mae'r llinell wedi'i caewyd, meysydau rhifol eraill yn sero.

Nid yw llinellau caewyd yn mynd i mewn i hogyn yr adroddiad: fethiant pwerau neu dyfais bwrdd nid yw yn golygu allbwydd anghyson, mae script casglu'n cymharu llinellau caewyd a'r rhesymau yn annibynnol.

## Casglu Aml-Gweinydd

Mae `bench/bench.js` yn cyfansoddi'n bennod ar bob gweinydd yn y rhestr gweinyddion `~/.config/action/bench.js` a chasglu, yn ysgrifennu adroddiadau crai i `bench/data/<gweinydd>.json`, yn dilysu hogyn trawsgweinydd ac yn uwchlwytho siartiau, ac yn darlunio crynodeb a manylion mewn `i18n/zh/bench.md` a `bench/detail.md` ar gyfer pob crate a gyfrannir: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` a llinellau gweithreiddio gwirioneddol yn cyfateb i `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # pob gweinydd yn y rhestr
./itun_bench/bench/bench.js --local         # y gweinydd presennol yn unig
./itun_bench/bench/bench.js --host n1,winyx # gweinyddion penodol
./itun_bench/bench/bench.js --real-tun      # ychwanegu llinellau dyfais wirioneddol, ac defnyddio --features cmp
./itun_bench/bench/bench.js --render        # dim casglu, ail-ddarlunio o'r coflen
./itun_bench/bench/bench.js --offline       # cadw cysylltiadau SVG presennol, dim uwchlwytho
./itun_bench/bench/bench.js --timeout 1800  # terfyn amser wal fesun gweinydd, diofyn 1800 eiliad
```

Mae casglu'n ysgrifennu drwy gartref paratoi, felly mae canlyniad da diwethaf yn cael ei chadw pan fo gweinydd yn methu neu'n goruchwytho, nid yw ffeil hanner-ysgrifennedig yn cael ei chymysgu yn y gylch presennol.

- Mae gweinyddion wedi methu yn cael eu cadel o gyfuniad y gylch presennol, mae gweinyddion eraill yn paratoi gwastraffu a darlunio; dim ond pan nad oes un gweinydd yn atael mae'r gylch gyfan yn cael ei stopio.
- Cymhariaeth setiau caewyd, hogyn adroddiad, llinellau a rhannir gan deuluo cylchdro a theuluo gweithreiddio gwirioneddol, a hogyn mewnol llinellau gweithreiddio gwirioneddol.
- Mae `--render --offline` yn darllen coflen yn unig i ail-greu taflenni a siartiau.

## Gweithreiddio Gwirioneddol a Chyfeiriad

Mae senarioau gwirioneddol yn angf pwerau i agor `/dev/net/tun` (Linux), `utun` (macOS) neu Wintun (Windows), ac yn newid cyfeiriadau a thafael llwybr y gwestiwn. Mae'n argymell eu gweithredu ar gweinydd penodol neu mewn cyd-destun enwir wedi'i wahanu.

- Mae Linux yn fel arang yn angf `CAP_NET_ADMIN`, mae macOS yn angf root, mae Windows yn angf pwerau gweinyddwr.
- Mae gweinyddion heb awdurdod yn nodi llinellau gwirioneddol fel caewyd, yn hytrach na stopio'r gylch casglu cyfan.
- Mae ddwy ochr ar Windows yn dehongli `wintun.dll` eu hunain; pan fo angen lleoliad nad yw'n ddiofyn, gosod `ITUN_WINTUN_DLL`, bydd y script casglu yn ei roi i'r amgylchedd gweithredu pell.

Mae cyfeiriad `tun-rs` ond yn bodoli pan fo'r nodwedd `cmp` wedi'i gweithredu. Mae'n defnyddio cyfeiriad IPv6, MTU a llif cylchdro UDP yr un fath, mae'r cyfrif mesur yn gyson â llinellau `itun`, felly gellir darllen llinellau ar y gweinydd un yn uniongyrchol.

Gweld crynodeb y set hon dan "Cymhariaeth Perfformiad" ar frig y ddogfen, gweld pob senario a manylion gweithreiddio gwirioneddol dan "Manylion Cymhariaeth Perfformiad" ar ddiwedd y ddogfen; mae adran gymharol pob crate wedi'i chreu gan y data gylch un.

## Profi

Mae cyfrifwriaeth a all methu'n hysbys ymhlith yr adroddiad yn cael ei gorchuddio gan `tests/`: rhyngoleoli P50/P99, cymhwyso cyfradd, a llinellau caewyd nid ydynt yn cyfrannu at hogyn yr adroddiad. Ar ôl gweithredu'r nodwedd `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Manylion Cymhariaeth Perfformiad

${ ./bench/detail.md }

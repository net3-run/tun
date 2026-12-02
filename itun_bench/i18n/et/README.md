# itun_bench

`itun` pakkide töötlemise ja lõpus-lõpuni jõudlusaluse komplekt.

Ühtselt kogutakse läbipääsu, igaühiku P50/P99 latentsust, RSS-i, kontekstivahetuste arvu ja deterministlikku väljundi sõrmejälge; toimib nii eripõhimeta mäluseademetega kui ka tegelike TUN seadmetega, et võrrelda teisi implementatsioone.

See on tööruumi sees kasutatav, väljapoole mitte avaldamine tööriist; sissekanal on `examples/bench.rs` ja kaks `harness = false` `[[bench]]` blokki.

## Jõudluse hindamine

${ ./bench.md }

## Põhiline kasutamine

```sh
# Käivita mõlemad komplekid ja kuvada JSON-i
cargo run --profile bench --example bench -p itun_bench -- --json all

# Testi ainult pakkide töötlemist
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Lisa tegeliku TUN loopback; vajalik /dev/net/tun, utun või Wintun avamine
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Saab käivitada ka üksikut harnessi otse:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Komplektid

### Pakkide töötlemise komplekt

Seadet avamata mõõtab otse `itun_pkt` ja `itun_mux` kuumpõhjapisi.

| Stsenaarium | Sisult | Ühik |
| --- | --- | --- |
| `ipv6_parse` | Kõiki pikkusega IPv6 peade parsimine ja siht-aadressi järgi filtreerimine, segades rutiinitava, lingi- ja lauvastepakke | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP kontrollsumma ümberarvutamine | `pkt` |
| `gro_tcp` / `gro_udp` | Sama voo segmentide partiise vastuvõtu agregatsioon | `batch` |
| `gso_tcp` / `gso_udp` | Superpaki saatmissegmentatsioon | `split` |
| `mux_cache_hit` | Voo puhveri käsituse järgne suunamine | `batch` |
| `mux_lpm_miss` | Puhvera tühjendamisel pikima eesliikme kokkupuude | `batch` |

### Lõpus-lõpuni komplekt

Vaikimisi stsenaarium `serve_local` käivitab `MockTunPair`-il täieliku loopbacki: vastaspool sisestab päringu, virtuaalne võrgu vahetab aadressid ja portid ning saadab tagasi, vastaspool tarbib vastust. Üks ringkäik hõlmab seadme pakkide vastuvõttu, filtreerimist, puu jaotamist, võrgu edastamist ja seadme saatmist.

`--real-tun` lisab stsenaariumi `real_tun`, mis käivitab sama loopbacki tegelikel seadmetel:

- Linux: `itun+vnet_hdr` ja `itun` kaks konfiguratsiooni.
- macOS: `utun`-il asuv `itun`.
- Windows: Wintuni põhine `itun`.

`cmp` omaduse aktiveerimisel käivitavad tegeliked stsenaariumid ka `tun-rs` võrdlusrivi.

### Mõõtmise põhimõte

Igas stsenaariumis kalibreeritakse eelnevalt töökoormuse partii, nii et üks proov oleks ligilähedane sihtaknale, seejärel kogutakse 31 proovi.

Mõlemad komplektid arvestavad seadme tegelikult liigutatud koormuse btaise, seetõttu saab erinevate platvormide ridu otse võrrelda.

Iga rivi aruanne:

- `p50_ns` / `p99_ns`: igaühiku keskmise ja 99. protsentiili kuluv aeg.
- `mpps` / `throughput_gbps`: juhitud keskmise proovi pakke- ja baidimahust.
- `rss_kib`: protsessi tippresidentne mälu.
- `sys_cnt` / `ctx_sw`: vabatahtlikud ja vabatahtlikust erinevad kontekstivahetused; Windowsil puudub vastav arvestus, mõlemad veerud on null.
- `parity`: selle stsenaariumi väljundi deterministlik sõrmejälg.

Mõlema lõpus-lõpuni stsenaariumi sõrmejälg tuleneb seadme tegelikult tagasisaatud btaist, seetõttu muudab vale paki tagasi saatmine sõrmejälge ja paki puudumine muudab rivi unardamatuks.

Sihtsihtude arvust alla jäävad, seadme avamise vead või mõõtmisvead märgitakse terve riva unardamatuks; need ei osale aruande sõrmejälgede võrdluses.

## Käsurea parameetrid

Ajajooksu parameetrid asuvad `--` järel:

- Positsioonilised parameetrid `pkt`, `tun`, `all`: komplekti valik, vaikimisi `all`.
- `--json`: trükitab standardväljundisse JSON aruande mitmele hostile kogumise skripti parseerimiseks.
- `--real-tun`: lisab privileege vajavaid tegelike seadmete stsenaariume.
- `--sec <sekund>`: ühe proovi sihtaken, vahemik `0.001` kuni `1.0`, vaikimisi `0.05`.
- `--filter <alamsõne>`: hoiab alles ainult rivi, mille stsenaariumi või implementatsiooni nimetus sisaldab seda alamsõna.
- `--bench`: Cargo edastatav märk `harness = false` sihtidele, programm ignoreerib.

`--features cmp` on Cargo koodi kirjutamise perioodi omadus, mitte ajajooksu parameeter; see seab `tun-rs` võrdlusimplementatsiooni binärifaili.

Tundmatud parameetrid kuvatakse standardveale ja ignoreeritakse; mähk skripti saab lisada oma parameetreid, ilma et pikka kogumist katkestataks.

## JSON aruanne

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU mudel"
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

Väärtusväljad näitavad ainult asukohta, mitte mõõdetud tulemusi.

Väljade selgitus:

- `parity`: katleb ainult unardamata rivi `stsenaarium/implementatsioon: väljundi sõrmejälg`, järjestatult jaanditud, ei sõltu ajast, seetõttu erinevad hostid ja buildid annavad sama väärtuse, kui väljundid on identsed.
- `meta`: operativsüsteem, arhitektuur, saadav paraleelsus ja parima jõu järgi tuvastatud CPU mudel.
- `unit`: ühe mõõdetud ühiku täidetud kordade arv, näiteks üks pakk, üks partii või üks segmentatsioon.
- `iter`: ühe proovi sisaldatud ühikute arv.
- `skip`: tühjast erinev väärtus näitab, et rivi ei mõõdetud; ülejäänud väärtusväljad on null.

Unardatud rivi ei sisallu aruande sõrmejälge: üksikuks lubade viga või seadme hõivatud olek ei tähenda väljundi mittemääratust, kogumisskript võrdleb eraldi, millised stsenaariumid jäeti vahele ja miks.

## Mitme hosti kogumine

`bench/bench.js` järgib `~/.config/action/bench.js` hostide nimekirja, viib iga hosti natiivsel kompilatsioonil läbi ja kogub andmeid, kirjutab tooraruande faili `bench/data/<host>.json`, kontrollib risthostide sõrmejälgi ja laadib üles graafikud ning renderdib iga testitava kordi (crate) failides `i18n/zh/bench.md` ja `bench/detail.md` ülevaate ja üksikasjad: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` ning reaalse võrgukaardi ridadele vastavad `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # Kogu nimekirjas olevad hostid
./itun_bench/bench/bench.js --local         # Ainult kohalik
./itun_bench/bench/bench.js --host n1,winyx # Määratud hostid
./itun_bench/bench/bench.js --real-tun      # Lisa tegelike seadmete rivi ja kasuta --features cmp
./itun_bench/bench/bench.js --render        # Ei kogu, uuesti renderda cache järgi
./itun_bench/bench/bench.js --offline       # Hoia olemasolevad SVG lingid, ära üles laadita
./itun_bench/bench/bench.js --timeout 1800  # Ühe hosti seinakella ülemmäär, vaikimisi 1800 sekundit
```

Kogumine kirjutatakse läbi vahepaigu, seetõttu hosti ebaõnnestumisel või aja lõppemisel hoitakse eelmine hea tulemus; poolikud failid ei segata käesolevasse ringi.

- Ebaõnnestunud hostid eemaldatakse käesolevast ühendusest, ülejäänud hostid jätkavad valideerimist ja renderdamist; kogu ring katkestatakse ainult siis, kui ühtegi hosti ei jää.
- Võrdlused: unardamata hulk, aruande sõrmejälg, loopback perekonna ja tegelike seadmete perekonna jagatud rivi sõrmejäljed, ning tegelike seadmete rivi sisemine sõrmejälg.
- `--render --offline` loeb ainult cache ja genereerib uuesti tabelid ja diagrammid.

## Tegelikud seadmed ja võrdlus

Tegeliked stsenaariumid vajavad luba avada `/dev/net/tun` (Linux), `utun` (macOS) või Wintun (Windows) ning muudavad peremehe aadressi ja reastamistaulu. Soovitatav on käivitada pühendatud hostil või isoleeritud nimitseruumis.

- Linux vajab tavaliselt `CAP_NET_ADMIN`, macOS vajab rooti, Windows vajab administraatori luba.
- Lubadeta host märgib tegeliku rivi unardamatuks, mitte katkestab kogu kogumisringi.
- Mõlemad Windowsi poolt implementatsioonid parsivad `wintun.dll` ise; mittepõhikoha korral seadistage `ITUN_WINTUN_DLL`, kogumisskript edastab selle kaugkäitussüsteemile.

`tun-rs` võrdlus ekisteeri ainult siis, kui `cmp` omadus on aktiveeritud. See kasutab sama IPv6 aadressi, MTU ja UDP loopback-liiklust; mõõtmise põhimõte on `itun` rivi omaga sama, seetõttu saab sama hosti ridu otse võrrelda.

Selle paketi ülevaade leiate dokumendi alguses osast «Jõudlustestimine» ning kõik stsenaariumid ja reaalse võrgukaardi üksikasjad dokumendi lõpus osast «Jõudlustestimise üksikasjad»; iga kordi (crate) vastavad jaotised genereeritakse sama andmekorra andmetest.

## Testid

Aruanne kõige haavamum väärtusteta vea aritmeetika katleb `tests/`: P50/P99 interpoleerimine, kiiruse teisendus ning unardatud rivi mittesisallumine aruande sõrmejälge. Käivitage `test-util` omaduse aktiveerimisega:

```sh
cargo test -p itun_bench --features test-util
```

## Jõudluse hindamise üksikasjad

${ ./bench/detail.md }

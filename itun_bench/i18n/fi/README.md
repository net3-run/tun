# itun_bench

`itun`:n paketinkäsittelyn ja päästä päähän -suorituskyvyn referenssijärjestelmä.

Kerää yhtenäisesti läpäisytehon, yksikkökohtaisen P50/P99-viiveen, RSS-arvon, kontekstinvaihtojen määrän ja deterministisen tuloksen sormenjäljen. Toimii sekä etuoikeuttomilla muistilaitteilla että todellisilla TUN-laitteilla, joiden avulla voidaan verrata muihin toteutuksiin.

Tämä on työalueen sisäinen työkalu, jota ei julkaista ulospäin. Sisäänpääsy on kohdassa `examples/bench.rs` sekä kahdessa `[[bench]]`-merkinnässä, joissa `harness = false`.

## Suorituskyvyn referenssijärjestelmä

${ ./bench.md }

## Peruskäyttö

```sh
# Suorita molemmat sarjat ja tulosta JSON-muodossa
cargo run --profile bench --example bench -p itun_bench -- --json all

# Testaa vain paketinkäsittelyä
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Lisää todellinen TUN-loopback; vaatii oikeudet avata /dev/net/tun, utun tai Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Yksittäisen harnessin voi ajaa myös suoraan:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Sarjat

### Paketinkäsittelyn sarja

Laitetta ei avata; mitataan `itun_pkt`:n ja `itun_mux`:n kuumat polut suoraan.

| Skenaario | Sisältö | Yksikkö |
| --- | --- | --- |
| `ipv6_parse` | Javan pituisen IPv6-otsikon tulkinta ja suodatus määrätun osoitteen perusteella, sekoituksessa reitittävää, linkkilokaalia ja multicast-pakettia | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP-tarkistussumman uudelleenlaskenta | `pkt` |
| `gro_tcp` / `gro_udp` | Saman virran segmenttien vastaanottoaggregointi erässä | `batch` |
| `gso_tcp` / `gso_udp` | Yhden superpaketin lähettösegmentointi | `split` |
| `mux_cache_hit` | Virrankkeen osuman jälkeinen ohjaus | `batch` |
| `mux_lpm_miss` | Cache tyhjennetty, ohjaus tapahtuu pitkimmän etuliitteen osuman kautta | `batch` |

### Päästä päähän -sarja

Oletusskenaario `serve_local` suorittaa täyden loopbackin `MockTunPair`-parilla: vastinpuoli syöttää pyynnön, virtuaaliverkko vaihtaa osoitteet ja portit ja palautuu, vastinpuoli käsittää vastauksen. Yksi siirto-peili kattaa laitteen vastaanoton, suodatuksen, pooliallokoinnin, verkon ohjauksen ja laitteen lähetyksen.

`--real-tun` lisää skenaarion `real_tun`, joka suorittaa saman loopbackin todellisilla laitteilla:

- Linux: kaksi konfiguraatiota, `itun+vnet_hdr` ja `itun`.
- macOS: `itun` `utun`:lla.
- Windows: `itun` Wintunissa.

Kun `cmp`-ominaisuus on käytössä, todelliset skenaariot ajavat myös `tun-rs`-vertailurivin.

### Mittausmetodologia

Jokainen skenaario kalibroi ensin työkuormaerän siten, että yksi näyte osuu kohdakuvaan, ja kerää sitten 31 näytettä.

Molemmat sarjat lasketaan laitteiden todellisesti siirtämien kuormatyytyjen mukaan, joten eri alustojen rivejä voidaan luettavaa suoraan vastakkain.

Jokainen rivi raportoi:

- `p50_ns` / `p99_ns`: mediaani ja 99. percentiili työyksiköksi.
- `mpps` / `throughput_gbps`: johdettu medianaanäyteen paketin ja tytin määrästä.
- `rss_kib`: prosessin huippu-residenttimuisti.
- `sys_cnt` / `ctx_sw`: vapaaehtoiset ja ei-vapaaehtoiset kontekstinvaihdot; Windowsissa vastaavia laskimia ei ole, molemmat sarakkeet ovat aina nolla.
- `parity`: skenaarion tuloksen deterministinen sormenjälki.

Molempien päästä päähän -skenaarioiden sormenjäljet perustuvat laitteiden todellisesti palauttimiin tytyhin; siksi väärä vastaus muuttaa sormenjälkeä ja puuttuva vastaus ohittaa rivin.

Rivit, joissa ei saavuteta kohdamaa siirto-peilimäärää, joiden laitteen avaus epäonnistuu tai joissa mittauksessa syntyy virhe, merkitään kokonaan ohitetuiksi eivätkä ne osallistu raportin sormenjälkien vertailuun.

## Komentorivivalinnat

Ajonaikaiset valinnat sijaitsevat `--`-merkin jälkeen:

- Asiasanat `pkt`, `tun`, `all`: valitaan sarja, oletus `all`.
- `--json`: tulostaa JSON-raportin vakiotulostukseen, jotta usean isäntäkoneen keräysskripti voi sen lukea.
- `--real-tun`: lisää oikeudet vaativat todellisen laitteen skenaariot.
- `--sec <sekunti>`: yksittäisen näytteen kohdakuva, välillä `0.001`–`1.0`, oletus `0.05`.
- `--filter <alikirjain>`: säilytetään vain rivit, joiden skenaariotai toteutusnimi sisältää annetun alikokoomman.
- `--bench`: Cargo:llä siirretty merkki `harness = false`-tavoitteille; ohjelma ohittaa sen.

`--features cmp` on Cargo:n käännösajan ominaisuus, ei ajonaika-valinta; se kääntää `tun-rs`:n vertailutoteutuksen binääriin.

Tuntemattomat valinnat tulostetaan vakiovirheeseen ja ohitetaan sen jälkeen; kääreskriptit voivat lisätä omia valintojaan keskeyttämättä pitkiä keräyksiä.

## JSON-raportti

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU-malli"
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

Numeeriset kentät ovat vain paikkamerkkejä, ei mittauslöytyjä.

Kenttien selitykset:

- `parity`: kattaa vain ohittamattomien riviin `skenaario/toteutus: tuloksen sormenjälki`, järjestettynä ja hašattuna; ei liity kestoaikoihin, joten eri isäntäkoneet ja rakentelöt tuottavat saman arvon, kun tulokset vastaavat toisiaan.
- `meta`: käyttöjärjestelmä, arkkitehtuuri, käytettävissä oleva parallelism ja parhaan tietämyksen mukaan havaittu CPU-malli.
- `unit`: aikayksikön suoritusmäärä, esim. yksi paketti, yksi erä tai yksi segmentointi.
- `iter`: näytteen sisältämien yksikköjen määrä.
- `skip`: jos arvo ei ole tyhjä, riviä ei ole mitattu; kaikki muut numeeriset kentät ovat nolla.

Ohitetut rivit eivät sisälly raportin sormenjälkeen: yksi oikeutusvirhe tai kiireinen laite ei merkitse epävarmaa tulosta; keräysskripti vertaa erikseen, mitkä skenaariot ohitettiin ja miksi.

## Usean isäntäkoneen keräys

`bench/bench.js` suorittaa natiivikompilaation ja tiedonkeruun emäntäkonokohtaisesti `~/.config/action/bench.js`:n emäntäkoneiden luettelon mukaisesti, kirjoittaa alkuperäiset raportit polkuun `bench/data/<emäntä>.json`, vahvistaa emäntäkonojen väliset sormenjäljet ja siirtää kaavioita, sekä renderöi yhteenvedon ja tarkemmat tiedot kunkin testatun craten `i18n/zh/bench.md`- ja `bench/detail.md`-tiedostoihin: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` sekä fyysisten verkkokorttien riveille vastaavat `itun_linux`, `itun_mac` ja `itun_win`.

```sh
./itun_bench/bench/bench.js                 # luettelon kaikki isäntäkoneet
./itun_bench/bench/bench.js --local         # vain paikallinen kone
./itun_bench/bench/bench.js --host n1,winyx # määrätty isäntäkone
./itun_bench/bench/bench.js --real-tun      # lisää todellisen laitteen rivit ja käyttää --features cmp
./itun_bench/bench/bench.js --render        # ei kerää, renderöi uudelleen välimuistista
./itun_bench/bench/bench.js --offline       # säilyttää olemassa olevat SVG-linkit, ei lataa
./itun_bench/bench/bench.js --timeout 1800  # yhden isäntäkoneen seinäkkoraja, oletus 1800 s
```

Keräys kirjoitetaan väliaikaiskansion kautta, joten isäntäkoneen virheessä tai aikakatkauksessa säilyy edellisen kierroksen onnistunut tulos eikä keskeneräinen tiedosto sekaannu nykykierrokseen.

- Epäonnistuneet isäntäkoneet poistetaan nykyisen kierroksen yhdistelmästä; jäljellä olevat koneet jatkavat validointia ja renderointia; koko kierros keskeytetään vasta, kun yhtäkään koneelta ei ole tulosta.
- Vertaa ohituksien joukkoa, raportin sormenjälkiä, loopback-perheen ja todellisen laitteen perheen yhteisten riviin sormenjälkiä sekä todellisen laitteen riviin sisäisiä sormenjälkiä.
- `--render --offline` lukee vain välimuistista ja luo taulukot ja kaaviot uudelleen.

## Todelliset laitteet ja vertailu

Todelliset skenaariot vaativat oikeudet avata `/dev/net/tun` (Linux), `utun` (macOS) tai Wintun (Windows), ja ne muuttavat isäntäkoneen osoitteen ja reititystaulun. Suositellaan suorittamista omistetuilla isäntäkoneilla tai eristetyssä nimetilaan.

- Linux vaatii yleensä `CAP_NET_ADMIN`:in, macOS vaatii root-oikeudet ja Windowsin ylläpitäjän oikeudet.
- Oikeudetottomat isäntäkoneet merkitsevät todelliset rivit ohitetuiksi sen sijaan, että koko keräyskierros keskeytetään.
- Windowsin molemmat toteutukset ratkaisevat `wintun.dll`:n itsenäisesti; jos oletustietoa ei käytetä, aseta `ITUN_WINTUN_DLL`-muuttuja, ja keräysskripti siirrettää sen etätoimintaympäristön.

`tun-rs`-vertailu on olemassa vain, kun `cmp`-ominaisuus on käytössä. Se käyttää samoja IPv6-osoitteita, MTU:ta ja UDP-loopback-liikennettä; mittausmetodologia vastaa `itun`-rivien menetelmää, joten saman isäntäkoneen rivejä voidaan luettavaa suoraan vastakkain.

Tämän testisarjan yhteenveto on dokumentin alussa osiossa "Suorituskykytestaus", ja kaikki skenaariot sekä fyysisten verkkokorttien tiedot dokumentin lopussa osiossa "Suorituskykytestaus – tiedot". Kunkin craten vastaavat luvut generoidaan samasta mittaustuloksesta.

## Testit

Raporttiin helposti hiljaa liittyvät laskutoimet kattaa `tests/`-kansio: P50/P99-interpolointi, nopeusmuunnokset ja ohitetut rivit eivät osallistu raportin sormenjälkeen. Suorita `test-util`-ominaisuus käytössä:

```sh
cargo test -p itun_bench --features test-util
```

## Suorituskyvyn referenssijärjestelmän yksityiskohdat

${ ./bench/detail.md }

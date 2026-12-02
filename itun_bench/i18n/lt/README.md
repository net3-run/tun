# itun_bench

`itun` paketų apdorojimo ir galūnės–galūnės našumo etalonų rinkinys.

Nuosekliai renka pralaidumą, P50/P99 vėlavimą vienam vienetui, RSS, konteksto perjungimų skaičių ir deterministinį išeigos pirštaspasą; veikia tiek be privilegijų atminties įrenginyje, tiek realiame TUN įrenginyje palyginant su kitomis įgyvendinimo versijomis。

Tai darbo erdvės vidinis įrankis, nepublikuojamas išorėje; įėjimo taškai – `examples/bench.rs` ir du `[[bench]]` su `harness = false`.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinis naudojimas

```sh
# Paleisti abu rinkinius ir išeigti JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Tik paketų apdorojimas
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Pridėti realų TUN žiedinį kanalą; reikia /dev/net/tun, utun ar Wintun atidarymo leidimo
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Taip pat galima tiesiogiai paleisti atskirą harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Rinkiniai

### Paketų apdorojimo rinkinys

Neatidarę įrenginio, tiesiogiai matuojami `itun_pkt` ir `itun_mux` karštieji keliai.

| Scenarijus | Turinys | Vienetas |
| --- | --- | --- |
| `ipv6_parse` | Fiksuoto ilgio IPv6 antraščių skaitymas ir filtravimas pagal paskirties adresą, maišant maršrutuojamus, tiekimo vietos ir daugiabučio kanalo paketus | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP kontrolinių summų perrašymas | `pkt` |
| `gro_tcp` / `gro_udp` | tos pačios srauto grupės segmentų priėmimo agregavimas | `batch` |
| `gso_tcp` / `gso_udp` | vieno superpaketo siuntimo segmentavimas | `split` |
| `mux_cache_hit` | srauto talinė atmintis atlikus srauto išdalykimą | `batch` |
| `mux_lpm_miss` | išvalius talpinę, atliekamas ilgiausio priekio atitikimas | `batch` |

### Galūnės–galūnės rinkinys

Numedžiuotasis scenarijus `serve_local` `MockTunPair` vydo pilną žiedinį kanalą: priešingos pusės galas įterpia užklausą, virtualus tinklas sukeičia adresus ir portas, tada grąžina atsakymą, priešingos pusės galas jį suvartoja. Viena ten ir atgal operacija apima įrenginio paketų gavimą, filtravimą, base rezervavimą, tinklo distribuciją ir įrenginio siuntimą.

`--real-tun` prideda scenarijų `real_tun`, realiame įrenginyje vykdomą tą patį žiedinį kanalą:

- Linux: dvi konfigūracijos – `itun+vnet_hdr` ir `itun`.
- macOS: `itun` ant `utun`.
- Windows: `itun` ant Wintun.

Įgalinus `cmp` savybę, realiam scenarijui taip pat pridedama `tun-rs` palyginamoji eilutė.

### Matavimo metodika

Kiekvienas scenarijus pirmiausia sukalibruoja darbo krūvio partiją, kad viena imtis artėtų prie tikslinio laiko langaus, o paskui surenka 31 imtį.

Abu rinkiniai skaičiuoja pagal įrenginio iš tikrųjų perkeliamus apkrovos baitus, todėl skirtingų platformų eilutės tiesiogiai palyginamos.

Kiekviena eilutė ataskaituoja:

- `p50_ns` / `p99_ns`: vieno darbo vieneto vidurkis ir 99-asis procentilis.
- `mpps` / `throughput_gbps`: išvedami iš vidurkinės imties paketo ir baitų skaičių.
- `rss_kib`: proceso pikinė rezidentinė atmintis.
- `sys_cnt` / `ctx_sw`: savanoriški ir nesavanoriški konteksto perjungimai; Windows atitinkamų skaičiuoklių neturi, abu stulpčiai – nuolat nuliai.
- `parity`: to scenarijaus išeigos deterministinis pirštaspasas.

Abiejų galūnės–galūnės scenarijų pirštaspasai imami iš įrenginio iš tikrųjų grąžintų baitų, todėl neteisingas atsakymas pakeis pirštaspasą, o neatšantas eilutę pažymės praleista.

Eilutės, nepasiekusios tikslinio ten ir atgal skaičiaus, suklaidusios įrenginio atidaryti arba turėjusios matavimo klaidą, visai pažymimos praleistos ir nedalyvauja ataskaitos pirštaspasų palyginime.

## Komandinės eilutės argumentai

Vykdymo metu argumentai stovi po `--`:

- Poziciniai argumentai `pkt`, `tun`, `all`: rinkinio pasirinkimas, numedžiuotasis – `all`.
- `--json`: standartinėje išeigoje atspausdinama JSON ataskaita, kurią skaidro daugialaipsnis surinkimo skriptas.
- `--real-tun`: prideda realaus įrenginio scenarijų, reikalaujantį privilegijų.
- `--sec <sek>`: vienos imties tikslinis laiko langas, intervalo `0.001`–`1.0`, numedžiuotasis – `0.05`.
- `--filter <poilapis>`: paliekamos tik eilutės, kurių scenarijaus ar įgyvendinimo pavadinime yra tas poilapis.
- `--bench`: žymuo, kurį Cargo perduoda `harness = false` tikslui; programa jį ignoruoja.

`--features cmp` yra Cargo kompiliavimo laikotarpiu savybė, o ne vykdymo metu argumentas; ji į binarinį failą įtraukia `tun-rs` palyginamą įgyvendinimą.

Nežinomi argumentai išspausdinami į standartinę klaidų srautą ir ignoruojami, todėl apvalkalo skriptas gali pridėti savo argumentus nepražudžydamas ilgo surinkimo.

## JSON ataskaita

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

Skaitmeniniai laukai tik parodo vietą, jie nėra matavimo rezultatai.

Laukų paaiškinimai:

- `parity`: apima tik nepraleistų eilučių `scenarijus/įgyvendinimas:išeigos pirštaspasą`, surūšiuoja ir hashuoja; nuo laiko nepriklauso, todėl skirtingi serveriai ar surinkimai su tuo pačiu išeigos rezultatu gauna tą pačią reikšmę。
- `meta`: operacinė sistema, architektūra, galimas lygiagretumas ir geriausiai aptiktas CPU modelis.
- `unit`: atlikamų operacijų skaičius viename laiko vienete, pvz., vienas paketas, viena partija ar vienas segmentas.
- `iter`: vienoje imtyje esamų vienetai skaičius.
- `skip`: ne tuščias reikšmė reiškia, kad eilutė nematuota, kiti skaitmeniniai laukai – nuliai.

Praleistos eilutės neįtraukiamos į ataskaitos pirštaspasą: vienkartinė leidimo klaida ar užimtas įrenginys nereiškia neišvengiama išeiga; surinkimo skriptas atskirai lygina, kurie scenarijai praleisti ir kodėl.

## Daugialaipsnis surinkimas

`bench/bench.js` pagal `~/.config/action/bench.js` serverių sąrašą nuosekliai kiekvienam atlieka natyvų kompiliavimą ir surinkimą, žalias ataskaitas rašo į `bench/data/<serveris>.json`, patikrina tarpserverius pirštaspasius, įkelia diagramas ir kiekviename testuojamame crate'o `i18n/zh/bench.md` bei `bench/detail.md` atvaizduoja santrauką ir detales: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` bei realiems tinklo adapterių eilutėms atitinkantys `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # visi sąraše esantys serveriai
./itun_bench/bench/bench.js --local         # tik ši mašina
./itun_bench/bench/bench.js --host n1,winyx # nurodyti serveriai
./itun_bench/bench/bench.js --real-tun      # prideda realių įrenginių eilutes ir naudoja --features cmp
./itun_bench/bench/bench.js --render        # nesurinkia, iš naujo atvaizduoja pagal talpinę
./itun_bench/bench/bench.js --offline       # išsaugo esamus SVG nuorodas, neįkelia
./itun_bench/bench/bench.js --timeout 1800  # vieno serverio realaus laiko viršutinė riba, numedžiuota – 1800 s
```

Surinkimas rašomas per laikinąją katalogą, todėl serverio klaidos ar viršyto laiko atveju išsaugomas paskutinis sėkmingas rezultatas, pusiau užrašyti failai nešvarina dabartinio rato.

- Klaidingi serveriai iš dabartinio rato sujungimo pašalinami, likusieji tęsia validavimą ir atvaizdavimą; ratas visai nutraukiamas tik kai nelieka nė vieno serverio.
- Lyginamos praleistų scenarijų aibės, ataskaitos pirštaspasai, žiedinio kanalo ir realių įrenginių grupių bendrų eilučių pirštaspasai bei realių įrenginių eilučių vidiniai pirštaspasai.
- `--render --offline` tik skaito talpinę ir iš naujo generuoja lenteles bei diagramas.

## Realūs įrenginiai ir palyginimas

Realiems scenarijams reikia `/dev/net/tun` (Linux), `utun` (macOS) ar Wintun (Windows) atidarymo leidimo ir jie keičia šeimininko adresų ir maršrutų lenteles. Rekomenduojama vykdyti skirtame serveryje arba izoliuotame vardyne.

- Linux paprastai reikia `CAP_NET_ADMIN`, macOS – root, Windows – administratoriaus teisių.
- Neautorizuoti serveriai realias eilutes pažymi praleistos, o ne nutraukia visą surinkimo ratą.
- Abi Windows pusės įgyvendinimai patys parsako `wintun.dll`; jei reikalinga ne standartinė vieta, nustatykite `ITUN_WINTUN_DLL`, surinkimo skriptas jį perduos nuotiniam vykdymo aplinkai.

`tun-rs` palyginimas egzistuoja tik įgalinus `cmp` savybę. Jis naudoja tuos pačius IPv6 adresus, MTU ir UDP žiedinio kanalo srautus, matavimo metodika sutampa su `itun` eilutėmis, todėl tame pačiame serveryje eilutės tiesiogiai palyginamos.

Šio rinkinio santrauka – dokumento pradžioje skyriuje „Našumo vertinimas", visų scenarijų ir realių tinklo adapterių detalės – pabaigoje skyriuje „Našumo vertinimo detalės"; kiekvieno crate'o atitinkami skyriai generuojami iš to patieto rato duomenų.

## Testai

Ataskaitoje lengviausiai tyliai pasiduodantys skaičiavimai uždenami `tests/`: P50/P99 interpoliacija, spartos konversija ir praleistų eilučių neįtraukimas į ataskaitos pirštaspasą. Įgalinus `test-util` savybę paleisti:

```sh
cargo test -p itun_bench --features test-util
```

## Našumo vertinimo detalės

${ ./bench/detail.md }

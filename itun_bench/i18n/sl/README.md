# itun_bench

`itun` paketna obdelava in zmogostno referenčno ogrodje od konca do konca.

Združeno zbiranje pretoka, P50/P99 zakasnitve na enoto, RSS, števila sprememb konteksta in determinističnih odtisov izhodov – deluje na napravah brez povišenih dovoljenj v spominu ter omogoča primerjavo z drugimi implementacijami na resničnih TUN napravah.

To je orodje za uporabo znotraj delovnega prostora, ki se ne objavlja; vstopna točka sta `examples/bench.rs` in dva `[[bench]]` z `harness = false`.

## Zmogostno testiranje

${ ./bench.md }

## Osnovna uporaba

```sh
# Zaženi obe nalogi in izpiši v JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Samo testiranje paketne obdelave
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Dodaj resnično TUN zanko; zahteva dovoljenje za odprtje /dev/net/tun, utun ali Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Mogoče je tudi neposredno zažeti posamezen harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Naloge

### Naloga paketne obdelave

Ne odpira naprav, neposredno meri vroče poti `itun_pkt` in `itun_mux`.

| Scenarij | Vsebina | Enota |
| --- | --- | --- |
| `ipv6_parse` | Razčlenjevanje IPv6 glavic fiksne dolžine in filtriranje po ciljnem naslovu; mešanica usmerljivih, posvetno-lokalnih in razširjenih paketov | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Pisanje kontrolnih vsot TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Prejemanje in združevanje segmentov iste struje naenkrat | `batch` |
| `gso_tcp` / `gso_udp` | Segmentiranje superpaketa za pošiljanje | `split` |
| `mux_cache_hit` | Usmerjanje ob zadetku v predpomnilniku struje | `batch` |
| `mux_lpm_miss` | Usmerjanje po najdaljšem prefixu po izpraznitvi predpomnilnika | `batch` |

### Naloga od konca do konca

Privzeti scenarij `serve_local` na `MockTunPair` izvede polno zanko: oddaljena stran vstavi zahtevo, virtualno omrežje zamenja naslova in vrsta ter vrne odgovor, oddaljena stran ga porabi. En krog obsega prejemanje s naprave, filtriranje, dodelitev iz razporeja, omrežno razdeljevanje in pošiljanje z naprave.

`--real-tun` doda scenarij `real_tun`, ki na resničnih napravah izvede enako zanko:

- Linux: konfiguraciji `itun+vnet_hdr` in `itun`.
- macOS: `itun` na `utun`.
- Windows: `itun` na Wintun.

Po vklopu značke `cmp` resnični scenariji izvedejo tudi primerjalno vrstico `tun-rs`.

### Metrika merjenja

Vsak scenarij najprej kalibrira prigrizek dela, da vzorec približno ustreza ciljnemu oknu, nato zbere 31 vzorcev.

Obi nalogi statistično obravnavata dejanske byte naložbe, ki jih naprava prenaša, zato so vrstice na različnih platformah neposredno primerljive.

Vsaka vrstica poroča:

- `p50_ns` / `p99_ns`: medianska in 99. percentska časovna vrednost na enoto dela.
- `mpps` / `throughput_gbps`: izpeljano iz števila paketov in byte v medianskem vzorcu.
- `rss_kib`: vršnično rezidentno pomnilnik procesa.
- `sys_cnt` / `ctx_sw`: prostovoljne in neprostovoljne spremembe konteksta; na Windows ni ustrezeših števcev, obe stolpca sta vedno nič.
- `parity`: deterministični odtis izhoda za ta scenarij.

Odtisa obeh nalog od konca do konca sta izpeljana iz byte, ki jih naprava dejansko vrne; napačno vrnjen paket spremeni odtis, nevrnite pa vrstico označi kot izpuščeno.

Vrstice, ki niso dosegle ciljnega števila krogov, so imele napako pri odpiranju naprave ali napako med merjenjem, so celotno označene kot izpuščene in niso vključene v primerjavo odtisa poročila.

## Parametri ukazne vrstice

Zajemni parametri se nahajajo za `--`:

- Položajni parametri `pkt`, `tun`, `all`: izbor naloge, privzeto `all`.
- `--json`: na standardni izpis izpiše JSON poročilo za razčlenjevanje s kolekcijskimi skriptami na več gostiteljih.
- `--real-tun`: doda resnično-napravske scenarije, ki zahtevajo povišana dovoljenja.
- `--sec <sekunde>`: ciljno okno za posamezen vzorec, območje `0.001` do `1.0`, privzeto `0.05`.
- `--filter <podniz>`: obdrži samo vrstice, kjer ime scenarija ali imena implementacije vsebuje ta podniz.
- `--bench`: oznaka, ki jo Cargo preda ciljem `harness = false`, program jo prenese.

`--features cmp` je Cargo-jeva značka ob prevajanju, ne zajemni parameter; v binarno datoteko vključi primerjalno implementacijo `tun-rs`.

Neznani parametri se izpišejo na standardni izhod napak in so preneseni; ovojni skripti lahko dodajo svoje parametre, ne da bi prekinili dolgotrajno zbiranje.

## JSON poročilo

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "tip CPU"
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

Številska polja samo kažejo postavitev, niso merjeni rezultati.

Opis polj:

- `parity`: zajema samo vrstice `scenarij/implementacija:odtis izhoda`, ki niso izpuščene; po razvrstitvi se zhashira, ni odvisno od trajanja, zato različni gostitelji in različni zgradbi, ki imajo enake izhode, dobijo enako vrednost.
- `meta`: operacijski sistem, arhitektura, na voljo razparaljenje in po najboljših močeh zaznana vrsta CPU.
- `unit`: število izvedb na eno časovno enoto, npr. en paket, en prigrizek ali eno segmentiranje.
- `iter`: število enot v posameznem vzorcu.
- `skip`: neprazna vrednost pomeni, da vrstica ni bila izmerjena, ostala številna polja so nič.

Izpuščene vrstice niso del odtisa poročila: enkratna napaka z dovoljenji ali zasedena naprava ne pomenita nedeterminističnega izhoda; kolecijski skript ločeno primerja, kateri scenariji so bili izpuščeni in zakaj.

## Zbiranje na več gostiteljih

`bench/bench.js` po seznamu gostiteljev v `~/.config/action/bench.js` na vsakem lokalno prevede in zbere podatke; surova poročila zapiše v `bench/data/<gostitelj>.json`, preveri medgostiteljske odtise, naloži grafikone ter v vsakem ocenjevanem crate izriše povzetek in podrobnosti v `i18n/zh/bench.md` in `bench/detail.md`: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` ter `itun_linux`, `itun_mac`, `itun_win` za resnično mrežno vrstico.

```sh
./itun_bench/bench/bench.js                 # vsi gostitelji s seznama
./itun_bench/bench/bench.js --local         # samo lokalno
./itun_bench/bench/bench.js --host n1,winyx # določen gostitelj
./itun_bench/bench/bench.js --real-tun      # doda resnično-napravske vrstice in uporabi --features cmp
./itun_bench/bench/bench.js --render        # brez zbiranja, ponovni izris iz predpomnilnika
./itun_bench/bench/bench.js --offline       # ohrani obstoječe SVG povezave, ne naloži
./itun_bench/bench/bench.js --timeout 1800  # stenski čas na gostitelja, privzeto 1800 s
```

Zbiranje poteka prek začasne mape, zato pri neuspehu ali čakanju gostitelja ohranimo zadnji uspešen rezultat, polovica zapisanih datotek pa se v tekoči krog ne meša.

- Neuspešni gostitelji so izločeni iz združitve te krog; ostali gostitelji nadaljujejo s preverjanjem in izrisom – celoten krog se prekliše šele, če ni niti enega.
- Primerjamo množice izpuščenih, odtis poročila, odtise skupnih vrstil med zanko in resnično-napravsko skupino ter notranje odtise resnično-napravskih vrstic.
- `--render --offline` samo prebere predpomnilnik in ponovno ustvari tabele in grafikone.

## Resnične naprave in primerjava

Resnični scenariji zahtevajo dovoljenje za odprtje `/dev/net/tun` (Linux), `utun` (macOS) ali Wintun (Windows) in spreminjajo naslove ter tabele usmerjanja gostitelja. Priporočljivo jih je izvajati na posvetnem gostitelju ali v izoliranem imenskem prostoru.

- Linux običajno zahteva `CAP_NET_ADMIN`, macOS root, Windows upraviteljska dovoljenja.
- Neovlaščeni gostitelji resnično-napravske vrstice označijo kot izpuščene, namesto da bi prekinili celotno krog zbiranja.
- Obe implementaciji na Windows se sama razrešita `wintun.dll`; če je potrebna nestandardna lokacija, nastavite `ITUN_WINTUN_DLL`, kolecijski skript jo prenese v oddaljeno okolje.

Primerjava `tun-rs` obstaja samo z vklopljeno značko `cmp`. Uporablja enake IPv6 naslove, MTU in UDP zanko; metrika merjenja je skladna z vrsticami `itun`, zato so vrstice na istem gostitelju neposredno primerljive.

Povzetek tega ogrodja je v poglavju »Zmogostno testiranje« na začetku, vsi scenariji in podrobnosti resničnih mrežnih naprav so v poglavju »Zmogostno testiranje – podrobnosti« na koncu; ustrezna poglavja v posameznih crate so ustvarjena iz podatkov te krog.

## Testi

Aritmetika, ki v poročilu najlažje tiho zgreši, jo pokrivajo `tests/`: interpolacija P50/P99, pretvorba hitrosti in dejstvo, da izpuščene vrstice niso vključene v odtis poročila. Po vklopu značke `test-util` zaženite:

```sh
cargo test -p itun_bench --features test-util
```

## Zmogostno testiranje – podrobnosti

${ ./bench/detail.md }

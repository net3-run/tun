# itun_bench

Balíková spracovateľská a end-to-end súprava výkonnostných benchmarkov pre `itun`.

Jednotne zhromažďuje prechodnú kapacitu, P50/P99 oneskorenie na jednotku, RSS, počet prepnutí kontextu a deterministický výstupný odtlačok; beží na neprivilegovanom pamäťovom zariadení aj na skutočnom TUN zariadení, kde sa porovná s inými implementáciami.

Interný nástroj v pracovnej oblasti, nepublikuje sa vonku; vstupný bod sú `examples/bench.rs` a dva `[[bench]]` s `harness = false`.

## Výkonnostné benchmarkovanie

${ ./bench.md }

## Základné použitie

```sh
# Spustiť obe sady s výstupom v JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Testovať iba balíkovú správu
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Pridať skutočný TUN loopback; vyžaduje práva na otvorenie /dev/net/tun, utun alebo Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Je možné spustiť aj jednotlivý harness priamo:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Sady

### Sada balíkovej správy

Bez otvorenia zariadenia, priame meranie horúcich ciest `itun_pkt` a `itun_mux`.

| Scénar | Obsah | Jednotka |
| --- | --- | --- |
| `ipv6_parse` | Analýza IPv6 hlavičky s pevnou dĺžkou a filtrácia podľa cieľovej adresy, zmes smerovateľných, linkových a multicast paketov | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Prepísanie kontrolných súčtov TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Prijímací agregát šikov rovnakej streamy v dávke | `batch` |
| `gso_tcp` / `gso_udp` | Odosielanie šikov superpaketu | `split` |
| `mux_cache_hit` | Smerovanie po zasažení streamového cache | `batch` |
| `mux_lpm_miss` | Najdlhší preponový zápis po vyčistení cache | `batch` |

### End-to-end sada

Východiskový scenár `serve_local` spúšťa kompletný loopback na `MockTunPair`: vzdialený koniec injikuje požiadavku, virtuálna sieť vymení adresy a porty a odpoveď sa vráti, vzdialený koniec ju spotrebuje. Jedna cesta pokrýva prijímanie balíkov zariadením, filtrovanie, alokáciu z poolu, sieťové smerovanie a odosielanie zariadením.

`--real-tun` pridá scenár `real_tun`, ktorý spustí rovnaký loopback na skutočnom zariadení:

- Linux: konfigurácie `itun+vnet_hdr` aj `itun`.
- macOS: `itun` na `utun`.
- Windows: `itun` na Wintun.

Po zapnutí vlastnosti `cmp` sa v skutočných scenároch spustí aj porovnávacia riadka `tun-rs`.

### Meracie zásady

Každý scenár najprv kalibruje dávku práce tak, aby jedna vzorka sa priblížila cieľovému oknu, potom sa zhromaždí 31 vzoriek.

Obe sady počítajú podľa skutočne prenesených bajtov zariadenia, takže riadky na rôznych platformách sa dajú čítať vedľa seba.

Každý riadok hlási:

- `p50_ns` / `p99_ns`: medián a 99. percentil doby na jednotku práce.
- `mpps` / `throughput_gbps`: odvodené z počtu balíkov a bajtov mediánovej vzorky.
- `rss_kib`: vrcholová trvalá pamäť procesu.
- `sys_cnt` / `ctx_sw`: dobrovoľné a nedobrovoľné prepnutia kontextu; Windows nemá zodpovedajúce počty, stĺpce sú vždy nula.
- `parity`: deterministický odtlačok výstupu daného scenára.

Odtlačky oboch end-to-end scenárov sa berú zo skutočne vrátených bajtov zariadenia, takže nesprávne vrátený balík odtlačok zmení, nevrátený balík riadok premení na skip.

Riadky s nedosiahnutým cieľovým počtom ciest, zlyhaným otvorením zariadenia alebo chybou pri meraní sa celé označia ako skip a nezúčastňujú sa porovnávania odtlačkov výkazu.

## Parametre príkazového riadka

Včasové parametre sa nachádzajú za `--`:

- Pozícičné parametre `pkt`, `tun`, `all`: výber sady, východiskovo `all`.
- `--json`: vypíše JSON výkaz na štandardný výstup pre zhromažďovací skript na viacerých hostoch.
- `--real-tun`: pridá skutočné zariadenie vyžadujúce privilégie.
- `--sec <s>`: cieľové okno pre jednu vzorku, rozsah `0.001` až `1.0`, východiskovo `0.05`.
- `--filter <reťazec>`: ponechá iba riadky, ktorých názov scenára alebo implementácie obsahuje daný reťazec.
- `--bench`: značka, ktorú Cargo prenáša cieľom s `harness = false`, program ju ignoruje.

`--features cmp` je kompileačná vlastnosť Cargo, nie včasový parameter; zapracuje porovnávacej implementácie `tun-rs` do binárky.

Neznáme parametre sa vypíšu na štandardný výstup chýb a ignorujú sa, obalovacie skripty môžu pridať vlastné parametre bez prerušenia dlhého zhromažďovania.

## JSON výkaz

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "model CPU"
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

Číslové polia len ukazujejú polohu, nie sú výsledky meraní.

Popis polí:

- `parity`: zahŕňa len `scénar/impl:odtlačok_výstupu` neskaknutých riadkov, po zoradení sa hashuje, nezávisí od doby, takže na rôznych hostoch a buildoch za rovnakého výstupu vyjde rovnaká hodnota.
- `meta`: operačný systém, architektúra, dostupná paralelizmus a nájdený model CPU.
- `unit`: počet vykonaní na jednu časovú jednotku, napr. jeden balík, dávka alebo šikovanie.
- `iter`: počet jednotiek v jednej vzorke.
- `skip`: nenulová hodnota znamená, že riadok sa nemeral, ostatné číslové polia sú nula.

Skakané riadky nevchádzajú do odtlačku výkazu: jediné zlyhanie privilégie alebo zaneprázdnené zariadenie nevyznamena neistý výstup, zhromaždovací skript porovnáva samostatne, ktoré scenáre sa skokli a prečo.

## Zhromažďovanie na viacerých hostoch

`bench/bench.js` podľa zoznamu hostí v `~/.config/action/bench.js` postupne na každom hostovi lokálne kompiluje a zbiera dáta, zapíše hrubé správy do `bench/data/<host>.json`, po overení medzihosťových otlačkov nahraje grafy a v kažkom testovanom crate vygeneruje prehľad aj detaily do `i18n/zh/bench.md` a `bench/detail.md`: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` a `itun_linux`, `itun_mac`, `itun_win` zodpovedajúce riadku s reálnym sieťovým adaptérom.

```sh
./itun_bench/bench/bench.js                 # všetky hosty zo zoznamu
./itun_bench/bench/bench.js --local         # len tento host
./itun_bench/bench/bench.js --host n1,winyx # konkrétni hostia
./itun_bench/bench/bench.js --real-tun      # pridá riadky skutočných zariadení s --features cmp
./itun_bench/bench/bench.js --render        # bez zhromažďovania, opätovné vykreslenie z cache
./itun_bench/bench/bench.js --offline       # ponechá existujúce SVG odkazy, nič nenašle
./itun_bench/bench/bench.js --timeout 1800  # stena-hodinový limit na hosta, východiskovo 1800 s
```

Zhromažďovanie zapisuje cez dočasný adresár, takže pri zlyhaní hosta alebo timeute sa zachová posledný dobrý výsledok a polovične zapísaný súbor sa nezmieša do tohto kola.

- Zlyhaný host sa z tohto kola vylúči, ostatní hostia pokračujú v overovaní a vykreslení; celé kolo sa preruší len ak nezostane ani jeden.
- Porovnanie množiny skakov, odtlačku výkazu, odtlačkov zdieľaných riadkov loopback rodiny a rodiny skutočných zariadení, ako aj vnútorných odtlačkov riadkov skutočných zariadení.
- `--render --offline` len prečíta cache a opätovne vygeneruje tabuľky a grafy.

## Skutočné zariadenia a porovnanie

Skutočné scenáre vyžadujú práva na otvorenie `/dev/net/tun` (Linux), `utun` (macOS) alebo Wintun (Windows) a menia adresy a routovaciu tabuľku hostiteľa. Odporúča sa spúšťať na vydedikovanom hosti alebo v izolovanom namespace.

- Linux zvyčajne vyžaduje `CAP_NET_ADMIN`, macOS root, Windows oprávnenia administrátora.
- Neoprávnený host označí skutočné riadky ako skip namiesto prerušenia celého kola.
- Obe implementácie na Windows si samostatne vyhodnotia `wintun.dll`; pri neštandardnej ceste nastavte `ITUN_WINTUN_DLL`, zhromaždovací skript ju prenesie do vzdialeného výkonnostného prostredia.

Porovnanie `tun-rs` existuje len pri zapnutej vlastnosti `cmp`. Používa rovnaké IPv6 adresy, MTU a UDP loopback premennosť, meracie zásady zodpovedajú riadkom `itun`, takže riadky na rovnakom hostovi sa dajú čítať vedľa seba.

Prehľad tejto sady pozrite v sekcii „Výkonnostné testy" na začiatku dokumentu; detaily všetkých scénarií aj reálnych sieťových adaptérov v sekcii „Výkonnostné testy – detail" na konci. Príslušné sekcie jednotlivých crate boli vygenerované z rovnakého kola údajov.

## Testovanie

Najzraniteľnejšia aritmetika vo výkaze, ktorá môže ticho zlyhať, pokrýva `tests/`: interpolácia P50/P99, prevod rýchlosti, a že skakané riadky sa nezapočítavajú do odtlačku výkazu. Spustenie po zapnutí vlastnosti `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Detaily výkonnostného benchmarkovania

${ ./bench/detail.md }

# itun_bench

Az `itun` csomagfeldolgozási és végponttol végpontig teljesítménybenchmark-csomaga.

Egységesen gyűjti az átviteli sávszélességet, munkaegyszenk P50/P99 késleltetést, RSS-t, kontextusváltások számát és a determinisztikus kimeneti ujjnyomot; mind privilegegiüm nélküli memórialapú eszközön, mind valódi TUN-eszközön futtatható, más implementációkkal való összehasonlításhoz is.

Ez egy a munkatérben használt, nem publikált eszköz; belépési pontjai az `examples/bench.rs` és két `harness = false` `[[bench]]`.

## Teljesítménybenchmark

${ ./bench.md }

## Alapvető használat

```sh
# Mindkét szuite futtatása JSON kimenettel
cargo run --profile bench --example bench -p itun_bench -- --json all

# Csak csomagfeldolgozási mérés
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Valódi TUN-visszacsatolás hozzáadása; a /dev/net/tun, utun vagy Wintun megnyitásához jogosultság szükséges
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Egyedül is futtatható egy harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Szuitek

### Csomagfeldolgozási szuite

Nem nyit eszközöt; közvetlenül méri az `itun_pkt` és az `itun_mux` forró útjait.

| Széna | Tartalom | Egység |
| --- | --- | --- |
| `ipv6_parse` | Fixhosszúságú IPv6 fejléc dekódolása és célcím szerinti szűrés, útvonalazható, link-helyi és multicast csomagok keverve | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP ellenőrzőösszeg újrasámítása | `pkt` |
| `gro_tcp` / `gro_udp` | Ugyanaz folyamáram szegmenseinek egy batch-es fogadási aggregációja | `batch` |
| `gso_tcp` / `gso_udp` | Egy szuper-csomag küldési szegmentálása | `split` |
| `mux_cache_hit` | Folyam-cache találat utáni útválasztás | `batch` |
| `mux_lpm_miss` | Cache-ürítés utáni leghosszabb prefix-illesztés | `batch` |

### Végponttol végpontig szuite

Az alapértelmezett `serve_local` szcéna a(z) `MockTunPair`-on futtat teljes visszacsatolást: a társ végpont kérést injektál, a virtuális hálózat csere a címet és a portot, majd visszaküldi; a társ végpont feldolgozza a választ. Egyetlen oda-vissza ciklus lefedi az eszköz csomagfogadását, szűrését, pool-allokációját, hálózati elosztását és az eszköz küldését.

A(z) `--real-tun` a(z) `real_tun` szénát adja, amely ugyanazt a visszacsatolást futtatja valódi eszközön:

- Linux: `itun+vnet_hdr` és `itun` konfiguráció.
- macOS: `itun` a(z) `utun`-on.
- Windows: `itun` a Wintun-on.

Ha a(z) `cmp` feature be van kapcsolva, a valódi szénák egy `tun-rs` összehasonlítási sort is futtatnak.

### Mérési módszertan

Minden szénánál először egy munkaterhet kalibrál, hogy egy minta közelítsen a célablakhoz, majd 31 mintát gyűjt.

Mindkét szuite az eszköz által ténylegesen átvitt terhelés byte-ban számit, így a különböző platformok sorai közvetlenül összehasonlíthatók.

Minden sor jelentése:

- `p50_ns` / `p99_ns`: munkaegység mediana és 99. percentiles ideje.
- `mpps` / `throughput_gbps`: a media minta csomag- és byte-száma alapján levezetve.
- `rss_kib`: a folyamat csúcs-resedens memória.
- `sys_cnt` / `ctx_sw`: önkéntes és nem önkéntes kontextusváltások; Windows alatt nincs megfelelő számláló, mindkét oszlop állandóan nulla.
- `parity`: a széna kimenetének determinisztikus ujjnyoma.

Mindkét végponttol végpontig széna ujjnyomát az eszköz által ténylegesen visszaküldött byte-ok adják, ezért helytelen csomag visszaküldése megváltoztatja az ujjnyomot, a csomag elmaradása pedig kihagyottává teszi a sort.

Ha nem éri el a cél oda-vissza ciklusszámot, az eszköznyitás meghiavazik, vagy hiba lép fel a mérés alatt, a teljes sort kihagyottként jelöli és nem vesz részt a jelentés ujjnyom-összehasonlításában.

## Parancssori argumentumok

A futási idejű argumentumok a(z) `--` után következnek:

- Pozicionális argumentumok `pkt`, `tun`, `all`: szuite-választás, alapértelmezett `all`.
- `--json`: JSON jelentést nyomtat a standard kimenetre, több hostos gyűjtő script értelmezéséhez.
- `--real-tun`: Jogosultságot igénylő valódi eszköszéná hozzáadása.
- `--sec <másodperc>`: Egy minta célablak, határ `0.001` és `1.0` között, alapértelmezett `0.05`.
- `--filter <részlet>`: Csak azokat a sorokat tartja, amelyek szén- vagy implementáció-neve tartalmazza a részletet.
- `--bench`: A(z) Cargo által `harness = false` célba adott jelző, a program figyelmen kívül hagyja.

A(z) `--features cmp` egy Cargo fordítási idejű feature, nem futási idejű argumentum; a(z) `tun-rs` összehasonlító implementációt a binárisba fordítja.

Ismeretlen argumentumokat a standard hibára ír és figyelmen kívül hagy; a wrapper script saját argumentumokat adhat hozzá, anélkül hogy a hosszú gyűjtést megszakítaná.

## JSON jelentés

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU modell"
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

A számszerű mezők csak helyet foglalnak, nem mérési eredményt tartalmaznak.

Mezők leírása:

- `parity`: Kizárólag a nem kihagyott sorok `széna/implementáció:kimenet ujjnyom` értékeit fedi le, rendezve és hash-elve; az időzámbavéstól független, így különböző hostokon, különböző build-eknél azonos kimenet esetén azonos értéket ad.
- `meta`: Operációs rendszer, architektúra, elérhető parallelitás és a CPU modell best-effort felismerése.
- `unit`: Egy mérési egységben végrehajtott művelet száma, például egy csomag, egy batch vagy egy szegmentálás.
- `iter`: Egy minta által tartalmazott egységek száma.
- `skip`: Ha nem üres, a sor nem mért, a többi számszerű mező nulla.

Kihagyott sorok nem lépnek be a jelentés ujjnyomába: egy jogosultsági hiba vagy foglalt eszköz nem jelent determinisztikus kimenetet, a gyűjtő script külön összehasonlítja, mely szénák lettek kihagyva és miért.

## Több hostos gyűjtés

A `bench/bench.js` a `~/.config/action/bench.js` hostlistája alapján gépenként natív fordítást és mérést végez, a nyers jelentéseket a `bench/data/<host>.json` fájlba írja, a hostok közötti ujjlenyomat-ellenőrzést követően feltölti a diagramokat, és minden mért crate `i18n/zh/bench.md` és `bench/detail.md` fájljában megjeleníti az összefoglalót és a részleteket: `itun`, `itun_pkt`, `itun_mux`, `itun_bench`, valamint a valódi hálózati kártyák soraihoz tartozó `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # listán minden host
./itun_bench/bench/bench.js --local         # csak a helyi gép
./itun_bench/bench/bench.js --host n1,winyx # megadott host
./itun_bench/bench/bench.js --real-tun      # valódi eszkösort hozzáad, és a --features cmp-t használja
./itun_bench/bench/bench.js --render        # nem gyűjt, cache-ből újrarendert
./itun_bench/bench/bench.js --offline       # meglévő SVG linket megőrzi, nem tölt fel
./itun_bench/bench/bench.js --timeout 1800  # hostonkénti falóóra limit, alapértelmezett 1800 másodperc
```

A gyűjtés egy átmeneti könyvtáron keresztül ír, így host hiba vagy timeout esetén az előző jó eredményt megőrzi, nem keveri a fél-írt fájlt az aktuális körbe.

- A hibás hostot a körbeli összevonásból kizárja, a többi host folytatja az ellenőrzést és a render-t; csak ha egyetlen host sem marad, megszakad a teljes kör.
- Összehasonlítja a kihagyott halmazt, a jelentés ujjnyomát, a loopback-család és a valódi eszköz-család közös sorainak ujjnyomát, valamint a valódi eszközsorok belső ujjnyomát.
- A(z) `--render --offline` csak cache-ből olvass és újrakészít táblázatokat és grafikont.

## Valódi eszközök és összehasonlítás

A valódi szénák a(z) `/dev/net/tun` (Linux), a(z) `utun` (macOS) vagy a Wintun (Windows) megnyitásához szükséges jogosultságot igénylik, és módosítják a host címeit és útválasztói tábláját. Személyes hoston vagy elszigetelt namespace-ben futatni javasolt.

- Linuxon általában `CAP_NET_ADMIN` kell, macOS-on root, Windowson adminisztrátori jogosultság.
- Jogosulatlan host a valódi sorokat kihagyottként jelöli, nem megszakítja a teljes gyűjtést.
- Windows mindkét oldali implementációja magából oldja fel a(z) `wintun.dll`-t; nem alapértelmezett hely szükségesnél a(z) `ITUN_WINTUN_DLL` beállítandó, a gyűjtő script továbbítja a távoli futási környezetbe.

A(z) `tun-rs` összehasonlítás csak a(z) `cmp` feature engedélyezése esetén létezik. Ugyanazt az IPv6 címet, MTU-t és UDP loopback forgalmat használja, a mérési módszertana az `itun` sorokkal azonos, így ugyanazon hoston a sorok közvetlenül összehasonlíthatók.

A szuit összefoglaló áttekintése a szöveg elején, a „Teljesítménymérés" fejezetben található, az összes forgatókönyv és a valódi hálózati kártyák részletes adatai pedig a szöveg végén, a „Teljesítménymérés – részletek" fejezetben olvashatók; az egyes crate-k megfelelő fejezeteit ugyanazon mérési adatkörből generálják.

## Tesztek

A jelentésben leginkább csendben hibázó aritmetikát a(z) `tests/` lefedi: P50/P99 interpoláció, sebességátváltás, valamint a kihagyott sorok kizárása a jelentés ujjnyomából. A(z) `test-util` feature engedélyezése után futtass:

```sh
cargo test -p itun_bench --features test-util
```

## Teljesítménybenchmark részletek

${ ./bench/detail.md }

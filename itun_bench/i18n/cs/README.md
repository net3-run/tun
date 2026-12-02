# itun_bench

Sada pro benchmarkování zpracování paketů a end-to-end výkonu pro `itun`.

Jednotně sbírá proput, P50/P99 latenci na jednotku, RSS, počítadla přepnutí kontextu a deterministické výstupní otisky; funguje na neprivilegovaných paměťových zařízeních i na skutečných TUN zařízeních pro srovnání s jinými implementacemi.

Vnitroprostorový nástroj, který se nepublikuje externě; vstupy jsou `examples/bench.rs` a dvě `[[bench]]` s `harness = false`.

## Benchmark výkonu

${ ./bench.md }

## Základní použití

```sh
# Spustit obě suity s výstupem v JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Testovat pouze zpracování paketů
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Přidat skutečný TUN loopback; vyžaduje oprávnění k otevření /dev/net/tun, utun nebo Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Lze také přímo spustit jednotlivý harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Sady

### Sada pro zpracování paketů

Neotevírá žádné zařízení, měří přímo horké cesty `itun_pkt` a `itun_mux`.

| Scénář | Popis | Jednotka |
| --- | --- | --- |
| `ipv6_parse` | Analýza IPv6 hlaviček o fixní délce a filtrování podle cílové adresy; smíšené routovatelné, link-local a multicast pakety | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Přepočet kontrolních součtů TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Přijímací agregace dávky segmentů ze stejného toku | `batch` |
| `gso_tcp` / `gso_udp` | Segmentace přenosu superpaketu | `split` |
| `mux_cache_hit` | Demultiplexing po trefě v cache toků | `batch` |
| `mux_lpm_miss` | Nejdélší předponový matching po vyčištění cache | `batch` |

### End-to-end sada

Výchozí scénář `serve_local` spustí kompletní loopback na `MockTunPair`: protější strana vstřikne požadavek, virtuální síť vymění adresy a porty a odešle zpět, protější strana odpověď spotřebuje. Jeden round trip pokryje příjem paketu na zařízení, filtrování, alokaci z poolu, síťovou distribuci a odeslání ze zařízení.

`--real-tun` přidá scénář `real_tun`, který spustí stejný loopback na skutečném zařízení:

- Linux: dvě konfigurace – `itun+vnet_hdr` a `itun`.
- macOS: `itun` na `utun`.
- Windows: `itun` na Wintun.

Po zapnutí feature `cmp` spustí skutečné scénáře i srovnávací řádek `tun-rs`.

### Metoda měření

Každý scénář nejdřív zkalibruje dávku práce tak, aby jeden vzorek byl blízko cílového okna, poté sbere 31 vzorků.

Obě suity statisticky pracují s reálnými byty zatížení přepravenými zařízením, proto se řádky na různých platformách dají číst vedle sebe.

Každý řádek reportuje:

- `p50_ns` / `p99_ns`: medián a 99. percentil doby na jednotku práce.
- `mpps` / `throughput_gbps`: odvozeno z počtu paketů a bytů mediánního vzorku.
- `rss_kib`: špičková rezidentní paměť procesu.
- `sys_cnt` / `ctx_sw`: dobrovolná a nedobrovolná přepnutí kontextu; Windows nemá odpovídající počítadla, obě sloupce jsou vždy nula.
- `parity`: deterministický otisk výstupu tohoto scénáře.

Otisky obou end-to-end scénářů se berou z bytů, která zařízení skutečně vrátila; chybný návrat změní otisk, nenávrat způsobí, že se řádek označí jako přeskočený.

Řádky, které nedosáhnou cílového počtu round tripů, selžou při otevírání zařízení nebo vyjdou v měření na chybu, se označí jako celkově přeskočené a nepodílejí se na srovnání otisků v reportu.

## Argumenty příkazového řádku

Běžné argumenty se nacházejí za `--`:

- Položné argumenty `pkt`, `tun`, `all`: výběr sady, výchozí `all`.
- `--json`: vypiše JSON report do stdout pro zpracování sběrovým skriptem na více hostitelích.
- `--real-tun`: přidá scénáře se skutečnými zařízeními vyžadující zvýšená oprávnění.
- `--sec <sek>`: cílové okno na jeden vzorek, rozsah `0.001` až `1.0`, výchozí `0.05`.
- `--filter <podřet>`: ponechá pouze řádky, jejichž název scénáře nebo implementace obsahuje daný podřetězec.
- `--bench`: značka, kterou Cargo předává cílům s `harness = false`; program ji ignoruje.

`--features cmp` je komilační feature v Cargo, nikoli běžný argument; zapíše srovnávací implementaci `tun-rs` do binárky.

Neznámé argumenty se vypíší do stderr a pak se ignorují; obalovací skripty mohou připojit vlastní argumenty, aniž by přerušily dlouhý sběr.

## JSON report

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "typ CPU"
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

Číselná pole ukazují pouze pozici, nejsou to skutečné měřené hodnoty.

Popis polí:

- `parity`: pokrývá pouze `scénář/implementace:otisk výstupu` nepřeskočených řádků; po seřazení se hashuje, nezávisí na čase, takže různé hostitele nebo buildy za stejných výstupů dávají stejnou hodnotu.
- `meta`: operační systém, architektura, dostupný stupeň paralelismu a zjištěný typ CPU (best-effort).
- `unit`: počet provedení na časovanou jednotku, např. jeden paket, dávka nebo segmentace.
- `iter`: počet jednotek v jednom vzorku.
- `skip`: nenulová hodnota znamená, že řádek nebyl změřen; ostatní číselná pole jsou nula.

Přeskočené řádky se nepočítají do otisku reportu: selhání oprávnění nebo zabrané zařízení neznamená neurčitý výstup; sběrový skript odděleně porovnává, které scénáře byly přeskočeny a proč.

## Sběr na více hostitelích

`bench/bench.js` podle seznamu hostů v `~/.config/action/bench.js` na každém hosti zvlášť provede nativní kompilaci a sběr, hrubé zprávy zapíše do `bench/data/<host>.json`, po ověření mezihostových otisků nahraje grafy a do souborů `i18n/zh/bench.md` a `bench/detail.md` každého testovaného crateu vykreslí přehled i detaily: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` a pro řádky skutečné síťové karty `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # všechen hostitelé ve výčtu
./itun_bench/bench/bench.js --local         # pouze lokálně
./itun_bench/bench/bench.js --host n1,winyx # zadaní hostitelé
./itun_bench/bench/bench.js --real-tun      # přidat řádky se skutečnými zařízeními a použít --features cmp
./itun_bench/bench/bench.js --render        # bez sběru, překreslit z cache
./itun_bench/bench/bench.js --offline       # ponechat existující SVG odkazy, nenahrávat
./itun_bench/bench/bench.js --timeout 1800  # stěná limit na hostitele, výchozí 1800 s
```

Sběr zapisuje přes staginovací adresář, takže při selhání nebo vypršení času hostitele se zachová poslední dobrý výsledek a polozačatý soubor se nedostane do tohoto kola.

- Selhalí hostitelé se z tohoto kola odeberou; zbývající hostitelé pokračují v ověření a vykreslení; celé kolo se přeruší až tehdy, když nezbude žádný hostitel.
- Porovnat množinu přeskočených položek, otisky reportu, otisky společných řádků mezi loopback rodinou a rodinou skutečných zařízení a vnitřní otisky řádků se skutečnými zařízeními.
- `--render --offline` pouze načte cache a znovu vygeneruje tabulky a grafy.

## Skutečná zařízení a srovnání

Skutečné scénáře vyžadují oprávnění k otevření `/dev/net/tun` (Linux), `utun` (macOS) nebo Wintun (Windows) a změní tabulky adres a routování hostitele. Doporučuje se spouštět na dedikovaném hostiteli nebo v izolovaném namespace.

- Linux obvykle vyžaduje `CAP_NET_ADMIN`, macOS root, Windows oprávnění správce.
- Neopravnení hostitelé označí řádky se skutečnými zařízeními jako přeskočené, místo aby přerušili celé kolo sběru.
- Obě Windows implementace si samy najdou `wintun.dll`; při nutnosti použít jinou umisťovací cestu nastavte `ITUN_WINTUN_DLL`, sběrový skript ho předá do vzdáleného běhového prostředí.

Srovnání `tun-rs` existuje pouze při zapnutí feature `cmp`. Používá stejnou IPv6 adresu, MTU a UDP loopback provoz; metoda měření odpovídá řádkům `itun`, takže řádky na stejném hostiteli lze číst vedle sebe.

Přehled této sady viz úvodní oddíl „Výkonnostní benchmarky", všechny scénáře i detaily skutečné síťové karty viz závěrečný oddíl „Výkonnostní benchmarky – detaily"; odpovídající oddíly jednotlivých crateů jsou generovány ze stejného kola dat.

## Testování

Aritmetika, která je v reportu nejpřísněji náchylná k tichým chybám, pokrývají `tests/`: interpolace P50/P99, přepočítání rychlosti a to, že přeskočené řádky se nepodílejí na otisku reportu. Spustit po zapnutí feature `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Detaily benchmarku

${ ./bench/detail.md }

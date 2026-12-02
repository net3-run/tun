# itun_bench

`itun` pakethanterings- och end-to-end-prestandareferenskit.

Enhetlig insamling av genomsätt, P50/P99-fördröjning per enhet, RSS, kontextväxlingsantal och deterministiskt utgångsfingeravtryck. Kan köra på en privilegielos minnesenhet samt jämföras mot andra implementationer på en riktig TUN-enhet.

Ett internt verktyg, enbart används i arbetsmässan och publiceras ej. Inngångar: `examples/bench.rs` samt två `[[bench]]`-poster med `harness = false`.

## Prestandaevaluering

${ ./bench.md }

## Grundläggande användning

```sh
# Kör båda kits och skriv ut i JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Mät endast pakethantering
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Lägg till riktig TUN-loopback; kräver åtkomst till /dev/net/tun, utun eller Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Det går också att köra en enskild harness direkt:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Kit

### Pakethanteringskit

Öppnar ingen enhet; mäter direkt de varma sökvägarna i `itun_pkt` och `itun_mux`.

| Scenario | Innehåll | Enhet |
| --- | --- | --- |
| `ipv6_parse` | Parserar fastlängds IPv6-huvuden och filtrerar efter destinationsadress; blandar routeda, länktlokala och multicast-paket | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Omberäknar TCP/UDP-summeringskontroller | `pkt` |
| `gro_tcp` / `gro_udp` | Mottagningsaggregation (GRO) av en part med segment från samma ström | `batch` |
| `gso_tcp` / `gso_udp` | Sändningssegmentering (GSO) av ett superpaket | `split` |
| `mux_cache_hit` | Trafikstyrning vid träff i strömcachen | `batch` |
| `mux_lpm_miss` | Längsta prefixmatch efter att cachen rensats | `batch` |

### End-to-end-kit

Det förvalda scenariot `serve_local` kör en fullständig loopback på `MockTunPair`: den ena sidan injicerar en begäran, det virtuella nätverket byter adresser och portar innan det skickar tillbaka, och den andra sidan konsumerar svaret. En enda rundresa omfattar mottagning, filtrering, pooltilldelning, nätverksdistribuerande och sändning på enheten.

`--real-tun` lägger till scenariot `real_tun` och kör samma loopback på en riktig enhet:

- Linux: två konfigurationer, `itun+vnet_hdr` och `itun`.
- macOS: `itun` på `utun`.
- Windows: `itun` på Wintun.

När egenskapen `cmp` är aktiverad körs även en `tun-rs`-referensrad i de riktiga scenarierna.

### Mätmetodik

Varje scenario kalibrerar först en part arbete så att ett stickprov närmar sig målperioden, därefter samlas 31 stickprov in.

Båda kits redovisas baserat på det faktiska antalet lastbyte som enheten transporterar, vilket gör att rader från olika plattformar kan läsas direkt mot varandra.

Varje rad rapporterar:

- `p50_ns` / `p99_ns`: median- och 99:e percentil-tid per arbetsenhet.
- `mpps` / `throughput_gbps`: härledda ur antalet paket och byte i det medianmässiga stickprovet.
- `rss_kib`: processens högst registrerade residenta minne.
- `sys_cnt` / `ctx_sw`: frivilliga och ofrivilliga kontextväxlingar; Windows har inga motsvarande räknare, båda kolumnerna är alltid noll.
- `parity`: det deterministiska fingeravtrycket för scenariots utgång.

Fingeravtrycken för de två end-to-end-scenarierna hämtas från de byte som enheten faktiskt skickat tillbaka. Ett felaktigt svarpaket ändrar fingeravtrycket, medan ett helt avsaknat svar gör att raden markeras som hopplagt.

Rader som inte når målet för antal rundresor, där enheten misslyckas att öppnas, eller där ett fel uppstår under mätningen markeras som helt hopplagda och deltar inte i jämförelsen av rapportfingeravtryck.

## Kommandoradsargument

Körstidsargument placeras efter `--`:

- Positionella argument `pkt`, `tun`, `all`: väljer kit, standard är `all`.
- `--json`: skriver ut en JSON-rapport till standardut, avsedd för flervärdsskript att parsas.
- `--real-tun`: lägger till riktiga enhetsscenarion som kräver privilegier.
- `--sec <sekunder>`: målperiod per stickprov, intervall `0.001` till `1.0`, standard `0.05`.
- `--filter <delsträng>`: behåller endast rader där scenariots eller implementationens namn innehåller delsträngen.
- `--bench`: en flagga som Cargo skickar till mål med `harness = false`, programmet ignorerar den.

`--features cmp` är en kompilegenskap i Cargo, inte ett körstidsargument; den kompilerar in `tun-rs`-referensimplementationen i binären.

Okända argument skrivs till standardfel och ignoreras, så att omslutande skript kan lägga till egna argument utan att avbryta långvariga insamlingar.

## JSON-rapport

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU-modell"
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

De numeriska fälten är enbart positionsmarkeringar, inte mätresultat.

Fältbeskrivning:

- `parity`: täcker endast de ej hopplagda radernas `scenario/implementation:utgångsfingeravtryck`, sorterat och hashat. Oberoende av tidsåtgång, så olika värdar och byggen med identisk utgång ger samma värde.
- `meta`: operativsystem, arkitektur, tillgänglig parallellism och CPU-modell (bästa ansträngningen).
- `unit`: antal exekveringar per tidsenhet, t.ex. ett paket, en part eller en segmentering.
- `iter`: antal enheter per stickprov.
- `skip`: om icke tomt, indikerar att raden inte mätts; övriga numeriska fält är noll.

Hopplagda rader ingår inte i rapportfingeravtrycket: ett enskilt privilegiefel eller en upptagen enhet innebär inte att utgången är osäker. Insamlingsskriptet jämför separat vilka scenarion som hopplagts och varför.

## Flervärdsinsamling

`bench/bench.js` genomför nativ kompilerings- och insamlingskörning värd för värd enligt värdlistan i `~/.config/action/bench.js`, skriver de råa rapporterna till `bench/data/<värd>.json`, verifierar fingeravtryck mellan värder innan diagram laddas upp, samt renderar sammanfattning och detaljer i respektive utvärderad crates `i18n/zh/bench.md` och `bench/detail.md`: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` samt `itun_linux`, `itun_mac`, `itun_win` som motsvarar de fysiska nätverkskortsraderna.

```sh
./itun_bench/bench/bench.js                 # alla värdar i listan
./itun_bench/bench/bench.js --local         # endast lokal värd
./itun_bench/bench/bench.js --host n1,winyx # angivna värdar
./itun_bench/bench/bench.js --real-tun      # lägger till riktiga enhetsrader och använder --features cmp
./itun_bench/bench/bench.js --render        # ingen insamling, återrenderar från cachén
./itun_bench/bench/bench.js --offline       # bevarar befintliga SVG-länkar, laddar inte upp
./itun_bench/bench/bench.js --timeout 1800  # max verklig tid per värd, standard 1800 s
```

Insamlingen skriver via en mellanstörningsmapp, så vid värdfel eller tidsöverskridning bevaras föregångens resultat och halvskrivna filer blandas inte in i omgången.

- Felaktiga värdar utesluts från omgångens sammanslagning; övriga värdar fortsätter med verifiering och rendering. Endast om ingen värd kvarstår avbryts omgången helt.
- Jämför hopplagda uppsättningar, rapportfingeravtryck, fingeravtryck för delade rader mellan loopback- och riktiga enhetsfamiljer, samt interna fingeravtryck i riktiga enhetsrader.
- `--render --offline` läser enbart cachén och återskapar tabeller och diagram.

## Riktiga enheter och referens

De riktiga scenarierna kräver åtkomst till `/dev/net/tun` (Linux), `utun` (macOS) eller Wintun (Windows) och ändrar värddatorns adresser och routingsbord. Köra i en dedikerad värd eller isolerat namnrum rekommenderas.

- Linux kräver vanligtvis `CAP_NET_ADMIN`, macOS root, Windows administratörsrättigheter.
- Obehörigvärdar markerar riktiga rader som hopplagda i stället för att avbryta hela omgången.
- Båda implementationerna på Windows laddar upp `wintun.dll` själva; vid icke-standardiserad sökväg ställs in `ITUN_WINTUN_DLL`, och insamlingsskriptet skickar vidare till den distrunna körningsmiljön.

`tun-rs`-referensen finns endast när egenskapen `cmp` är aktiverad. Den använder samma IPv6-adresser, MTU och UDP-loopbacktrafik; mätmetodiken är identisk med `itun`-raderna, så rader på samma värd kan läsas direkt mot varandra.

Översikt över denna testsvit finns i avsnittet »Prestandatester« i dokumentets början, samtliga scenarier och detaljer för fysiska nätverkskort återfinns i »Prestandatester – detaljer« i slutet; respektive crates motsvarande avsnitt genereras ur samma datarunda.

## Test

De beräkningsmoment i rapporten som tystast kan ge fel täcks av `tests/`: P50/P99-interpolation, hastighetsomräkning samt att hopplagda rader inte ingår i rapportfingeravtrycket. Kör efter att ha aktiverat egenskapen `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Prestandaevaluering – detalj

${ ./bench/detail.md }

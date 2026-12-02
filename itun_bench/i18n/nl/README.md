# itun_bench

Benchmarksuite voor pakketverwerking en end-to-endprestaties van `itun`.

Verzamelt op uniforme wijze doorvoer, P50/P99-latentie per eenheid, RSS, aantallen contextwisselingen en deterministische uitvoervingerafdrukken. De suite kan zowel zonder privileges op een in-memoryapparaat draaien als andere implementaties vergelijken op een echt TUN-apparaat.

Dit is een hulpprogramma voor gebruik binnen de workspace en wordt niet extern gepubliceerd. De ingangen zijn `examples/bench.rs` en twee `[[bench]]`-vermeldingen met `harness = false`.

## Prestatie-evaluatie

${ ./bench.md }

## Basisgebruik

```sh
# Voer beide suites uit en geef de uitvoer als JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Test alleen pakketverwerking
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Voeg een echte TUN-loopback toe; hiervoor zijn rechten nodig om /dev/net/tun, utun of Wintun te openen
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Een afzonderlijke harness kan ook rechtstreeks worden uitgevoerd:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suites

### Pakketverwerkingssuite

Meet de hot paths van `itun_pkt` en `itun_mux` rechtstreeks, zonder een apparaat te openen.

| Scenario | Inhoud | Eenheid |
| --- | --- | --- |
| `ipv6_parse` | Parsen van een IPv6-header met vaste lengte en filteren op bestemmingsadres, met een combinatie van routeerbare, link-local- en multicastpakketten | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP-checksums herschrijven | `pkt` |
| `gro_tcp` / `gro_udp` | Aggregatie bij ontvangst van een batch segmenten uit dezelfde flow | `batch` |
| `gso_tcp` / `gso_udp` | Segmentatie bij verzending van één superpakket | `split` |
| `mux_cache_hit` | Demultiplexing na een treffer in de flowcache | `batch` |
| `mux_lpm_miss` | Longest-prefixmatching nadat de cache is geleegd | `batch` |

### End-to-endsuite

Het standaardscenario `serve_local` voert een volledige loopback uit op `MockTunPair`: de peer injecteert een verzoek, het virtuele netwerk verwisselt adressen en poorten en stuurt het terug, waarna de peer het antwoord verwerkt. Eén roundtrip omvat pakketontvangst door het apparaat, filtering, pooltoewijzing, netwerk-dispatch en verzending door het apparaat.

`--real-tun` voegt het scenario `real_tun` toe, dat dezelfde loopback op een echt apparaat uitvoert:

- Linux: twee configuraties, `itun+vnet_hdr` en `itun`.
- macOS: `itun` op `utun`.
- Windows: `itun` op Wintun.

Wanneer de `cmp`-feature is ingeschakeld, wordt in het echte scenario ook een vergelijkingsregel voor `tun-rs` uitgevoerd.

### Meetmethodiek

Voor elk scenario wordt eerst de hoeveelheid werk per batch gekalibreerd zodat één sample dicht bij het doelvenster ligt, waarna 31 samples worden verzameld.

Beide suites rekenen op basis van de payloadbytes die het apparaat daadwerkelijk verplaatst, zodat regels van verschillende platforms rechtstreeks met elkaar vergeleken kunnen worden.

Elke regel rapporteert:

- `p50_ns` / `p99_ns`: de mediaan en het 99e percentiel van de tijd per werkeenheid.
- `mpps` / `throughput_gbps`: afgeleid van het aantal pakketten en bytes in de mediaanmeting.
- `rss_kib`: piek van het residente geheugen van het proces.
- `sys_cnt` / `ctx_sw`: vrijwillige en onvrijwillige contextwisselingen; Windows kent geen overeenkomstige tellers, dus beide kolommen zijn daar altijd nul.
- `parity`: deterministische vingerafdruk van de uitvoer van dat scenario.

De vingerafdrukken van beide end-to-endscenario's worden afgeleid van de bytes die het apparaat daadwerkelijk terugstuurt. Een verkeerd teruggestuurd pakket verandert daarom de vingerafdruk; als er geen pakket wordt teruggestuurd, wordt de regel overgeslagen.

Regels waarin het doelaantal roundtrips niet wordt gehaald, het apparaat niet kan worden geopend of tijdens de meting een fout optreedt, worden in hun geheel als overgeslagen gemarkeerd en tellen niet mee voor de vergelijking van rapportvingerafdrukken.

## Opdrachtregelargumenten

Runtime-argumenten staan na `--`:

- De positionele argumenten `pkt`, `tun`, `all`: selecteren een suite; de standaardwaarde is `all`.
- `--json`: schrijft een JSON-rapport naar standaarduitvoer voor verwerking door scripts die gegevens van meerdere hosts verzamelen.
- `--real-tun`: voegt scenario's op echte apparaten toe waarvoor privileges vereist zijn.
- `--sec <seconden>`: doelvenster voor één sample, van `0.001` tot `1.0`, standaard `0.05`.
- `--filter <deeltekenreeks>`: behoudt alleen regels waarvan de scenario- of implementatienaam deze deeltekenreeks bevat.
- `--bench`: vlag die Cargo doorgeeft aan targets met `harness = false`; het programma negeert deze.

`--features cmp` is een Cargo-feature voor de compilatie, geen runtime-argument; hiermee wordt de referentie-implementatie `tun-rs` in het binaire bestand opgenomen.

Onbekende argumenten worden naar standaardfoutuitvoer geschreven en vervolgens genegeerd, zodat wrapperscripts hun eigen argumenten kunnen toevoegen zonder een langdurige verzamelrun af te breken.

## JSON-rapport

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU-model"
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

De numerieke velden dienen alleen om de plaats aan te geven en zijn geen meetresultaten.

Veldbeschrijvingen:

- `parity`: bevat alleen `scenario/implementatie:uitvoervingerafdruk` van niet-overgeslagen regels; deze worden na sortering gehasht. Omdat de tijdsduur geen rol speelt, leveren verschillende hosts en builds dezelfde waarde op zolang hun uitvoer overeenkomt.
- `meta`: besturingssysteem, architectuur, beschikbare parallelliteit en het zo goed mogelijk gedetecteerde CPU-model.
- `unit`: de werklast per getimede eenheid, bijvoorbeeld één pakket, één batch of één segmentering.
- `iter`: aantal eenheden in één sample.
- `skip`: als dit veld niet leeg is, is de regel niet gemeten en zijn alle overige numerieke velden nul.

Overgeslagen regels worden niet in de rapportvingerafdruk opgenomen: een fout door ontbrekende rechten of een bezet apparaat betekent niet dat de uitvoer niet-deterministisch is. Het verzamelscript vergelijkt afzonderlijk welke scenario's zijn overgeslagen en waarom.

## Verzamelen op meerdere hosts

Op basis van de hostlijst in `~/.config/action/bench.js` compileert `bench/bench.js` native en verzamelt het gegevens voor elke host, schrijft het de ruwe rapporten naar `bench/data/<host>.json`, controleert het de vingerafdrukken tussen hosts, uploadt het de grafieken en rendert het een overzicht en details in `i18n/zh/bench.md` en `bench/detail.md` van elke geëvalueerde crate: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` en de overeenkomstige `itun_linux`, `itun_mac`, `itun_win` voor regels met echte netwerkkaarten.

```sh
./itun_bench/bench/bench.js                 # alle hosts in de lijst
./itun_bench/bench/bench.js --local         # alleen de lokale host
./itun_bench/bench/bench.js --host n1,winyx # opgegeven hosts
./itun_bench/bench/bench.js --real-tun      # regels voor echte apparaten toevoegen en --features cmp gebruiken
./itun_bench/bench/bench.js --render        # niet verzamelen, opnieuw renderen op basis van de cache
./itun_bench/bench/bench.js --offline       # bestaande SVG-koppelingen behouden, niet uploaden
./itun_bench/bench/bench.js --timeout 1800  # maximale werkelijke looptijd per host, standaard 1800 seconden
```

De verzameling schrijft via een stagingdirectory, zodat bij een mislukte host of time-out de laatste goede resultaten behouden blijven en er geen gedeeltelijk geschreven bestanden in deze ronde terechtkomen.

- Mislukte hosts worden uit de samenvoeging van deze ronde verwijderd; de overige hosts gaan door met valideren en renderen. De hele ronde wordt alleen afgebroken als er geen enkele host meer over is.
- De vergelijking omvat de sets overgeslagen regels, de rapportvingerafdrukken, de vingerafdrukken van regels die door de loopback- en echte-apparaatfamilies worden gedeeld, en de vingerafdrukken binnen de regels voor echte apparaten.
- `--render --offline` leest alleen de cache om tabellen en grafieken opnieuw te genereren.

## Echte apparaten en vergelijking

Voor de echte scenario's zijn rechten nodig om `/dev/net/tun` (Linux), `utun` (macOS) of Wintun (Windows) te openen. Bovendien worden de adressen en routetabellen van de host gewijzigd. Voer de tests bij voorkeur uit op een speciaal ingerichte host of in een geïsoleerde namespace.

- Op Linux is doorgaans `CAP_NET_ADMIN` vereist, op macOS root en op Windows beheerdersrechten.
- Op hosts zonder de vereiste rechten worden de regels voor echte apparaten als overgeslagen gemarkeerd in plaats van de hele verzamelronde af te breken.
- Beide implementaties onder Windows zoeken `wintun.dll` zelf op; stel `ITUN_WINTUN_DLL` in als een niet-standaardlocatie nodig is. Het verzamelscript geeft deze variabele door aan de omgeving voor uitvoering op afstand.

De `tun-rs`-vergelijking is alleen beschikbaar wanneer de `cmp`-feature is ingeschakeld. Deze gebruikt dezelfde IPv6-adressen, MTU en hetzelfde UDP-loopbackverkeer en hanteert dezelfde meetmethodiek als de `itun`-regels, zodat regels op dezelfde host rechtstreeks vergelijkbaar zijn.

Het overzicht van deze suite staat in ‘Prestatie-evaluatie’ aan het begin van het document; alle scenario's en details over echte netwerkkaarten staan in ‘Details van de prestatie-evaluatie’ aan het einde. De overeenkomstige secties van elke crate worden uit dezelfde gegevensronde gegenereerd.

## Tests

De berekeningen in het rapport waarbij onopgemerkte fouten het meest waarschijnlijk zijn, worden afgedekt door `tests/`: P50/P99-interpolatie, omrekening van snelheden en het buiten de rapportvingerafdruk houden van overgeslagen regels. Schakel de `test-util`-feature in en voer uit:

```sh
cargo test -p itun_bench --features test-util
```

## Details van de prestatie-evaluatie

${ ./bench/detail.md }

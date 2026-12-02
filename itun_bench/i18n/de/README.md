# itun_bench

Das Paketverarbeitungs- und End-to-End-Benchmark-Suite für `itun`.

Erfasst einheitlich Durchsatz, P50/P99-Latenz pro Einheit, RSS, Kontextschaltungszahlen und deterministische Ausgabe-Fingerabdrücke; läuft sowohl auf unprivilegierten Speichereinrichtungen als auch auf echten TUN-Geräten, um andere Implementierungen zu vergleichen.

Dies ist ein internes Werkzeug der Arbeitsumgebung, das nicht extern veröffentlicht wird. Die Einträge sind `examples/bench.rs` und zwei `[[bench]]`-Böcke mit `harness = false`.

## Leistungsbewertung

${ ./bench.md }

## Grundlegende Verwendung

```sh
# Beide Suiten ausführen und als JSON ausgeben
cargo run --profile bench --example bench -p itun_bench -- --json all

# Nur Paketverarbeitung testen
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Echten TUN-Loopback hinzufügen; erfordert Berechtigungen zum Öffnen von /dev/net/tun, utun oder Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Ein einzelner Harness kann auch direkt ausgeführt werden:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suite

### Paketverarbeitungssuite

Öffnet kein Gerät und misst direkt die Hot-Pfade von `itun_pkt` und `itun_mux`.

| Szenario | Inhalt | Einheit |
| --- | --- | --- |
| `ipv6_parse` | Parst fixlanger IPv6-Kopf und filtert nach Zieladresse, mit einer Mischung aus routbaren, linklokalen und Multicast-Paketen | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Schreibe TCP/UDP-Prüfsummen um | `pkt` |
| `gro_tcp` / `gro_udp` | Empfangsaggregation eines Batches von Segmenten desselben Flusses | `batch` |
| `gso_tcp` / `gso_udp` | Sendesegmentierung eines Jumbo-Pakets | `split` |
| `mux_cache_hit` | Verleitung nach Treffer im Fluss-Cache | `batch` |
| `mux_lpm_miss` | Längster-Präfix-Abgleich nach Leeren des Caches | `batch` |

### End-to-End-Suite

Das Standard-Szenario `serve_local` führt einen kompletten Loopback auf `MockTunPair` aus: Die Gegenstelle injiziert eine Anfrage, das virtuelle Netzwerk tauscht Adressen und Ports und sendet die Antwort zurück, die Gegenstelle konsumiert die Antwort. Ein Round-Trip umfasst Geräteempfang, Filterung, Poolzuweisung, Netzverteilung und Gerätesendung.

`--real-tun` fügt das Szenario `real_tun` hinzu und führt denselben Loopback auf einem echten Gerät aus:

- Linux: Zwei Konfigurationen: `itun+vnet_hdr` und `itun`.
- macOS: `itun` auf `utun`.
- Windows: `itun` auf Wintun.

Wenn das `cmp`-Feature aktiviert ist, führen die echten Szenarien zusätzlich `tun-rs`-Referenzzeilen aus.

### Messaufbereitung

Jedes Szenario kalibriert zunächst einen Arbeitsblock so, dass eine Stichprobe nahe am Zielzeitfenster liegt, und erfasst dann 31 Stichproben.

Beide Suiten werden nach den tatsächlich vom Gerät transportierten Lastbytes erfasst, sodass Zeilen verschiedener Plattformen direkt ablesbar sind.

Jede Zeile berichtet:

- `p50_ns` / `p99_ns`: Median- und 99-Prozentile-Verzögerung pro Arbeitseinheit.
- `mpps` / `throughput_gbps`: Aus der Paket- und Byteanzahl der Median-Stichprobe abgeleitet.
- `rss_kib`: Spitzen-Resident Memory des Prozesses.
- `sys_cnt` / `ctx_sw`: Freiwillige und unfreiwillige Kontextschaltungen; Windows hat keine entsprechenden Zähler, beide Spalten sind stets null.
- `parity`: Deterministischer Fingerabdruck der Ausgabe dieses Szenarios.

Die Fingerabdrücke beider End-to-End-Szenarien werden aus den tatsächlich vom Gerät zurückgesandten Bytes abgeleitet; eine fehlerhafte Antwort verändert den Fingerabdruck, eine fehlende Antwort führt zu einem Überspringen der Zeile.

Zeilen, bei denen die Zielanzahl an Round-Trips nicht erreicht wurde, das Gerät nicht geöffnet werden konnte oder ein Messfehler auftrat, werden zeilenweise als übersprungen markiert und an der Fingerabdruckabgleichung der Berichterstattung nicht beteiligt.

## Kommandozeilenparameter

Laufzeitparameter folgen auf `--`:

- Positionale Parameter `pkt`, `tun`, `all`: Suite auswählen, Standard ist `all`.
- `--json`: Gibt einen JSON-Bericht auf die Standardausgabe aus, der von Multi-Host-Erfassungsskripten ausgewertet wird.
- `--real-tun`: Fügt echte Geräteszenarien hinzu, die Root-Rechte erfordern.
- `--sec <Sekunden>`: Zielzeitfenster für eine einzelne Stichprobe, Bereich `0.001` bis `1.0`, Standard `0.05`.
- `--filter <Teilkette>`: Behält nur Zeilen bei, deren Szenarien- oder Implementierungsnamen die Teilkette enthalten.
- `--bench`: Von Cargo an `harness = false`-Ziele übergebener Marker, wird vom Programm ignoriert.

`--features cmp` ist ein Cargo-Kompilierzeit-Feature, kein Laufzeitparameter; es kompiliert die `tun-rs`-Referenzimplementierung in die Binary.

Unbekannte Parameter werden auf die Standardfehlerausgabe ausgegeben und dann ignoriert; Wrapper-Skripte können eigene Parameter anhängen, ohne lange Erfassungen abzubrechen.

## JSON-Bericht

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU-Modell"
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

Die numerischen Felder dienen nur als Platzhalter und sind keine Messergebnisse.

Feldbeschreibung:

- `parity`: Erfasst nur die `Szenario/Implementierung:Ausgabefingerabdruck`-Paare nicht übersprungener Zeilen, nach Sortierung gehasht, unabhängig von der Dauer; somit liefern verschiedene Hosts und Builds bei identischer Ausgabe denselben Wert.
- `meta`: Betriebssystem, Architektur, verfügbare Parallelität und best-effort ermitteltes CPU-Modell.
- `unit`: Anzahl der Ausführungen pro Messungseinheit, z. B. ein Paket, ein Batch oder eine Segmentierung.
- `iter`: Anzahl der Einheiten in einer Stichprobe.
- `skip`: Nicht leer bedeutet, dass die Zeile nicht gemessen wurde; die übrigen numerischen Felder sind null.

Übersprungene Zeilen fließen nicht in den Berichtsfingerabdruck ein: Ein Berechtigungsfehler oder ein beschäftigtes Gerät bedeutet nicht, dass die Ausgabe unsicher ist; Erfassungsskripte vergleichen separat, welche Szenarien übersprungen wurden und warum.

## Mehr-Host-Erfassung

`bench/bench.js` kompiliert und erfasst die Messdaten gemäß der Host-Liste in `~/.config/action/bench.js` auf jedem Host nativ, schreibt die Rohberichte in `bench/data/<Host>.json`, lädt nach der Prüfung der hostübergreifenden Fingerabdrücke die Diagramme hoch und rendert die Übersicht und die Details in `i18n/zh/bench.md` sowie `bench/detail.md` jedes ausgewerteten Crates: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` sowie `itun_linux`, `itun_mac` und `itun_win` für die Zeilen mit realen Netzwerkkarten.

```sh
./itun_bench/bench/bench.js                 # Alle Hosts aus der Liste
./itun_bench/bench/bench.js --local         # Nur der lokale Host
./itun_bench/bench/bench.js --host n1,winyx # Bestimmte Hosts angeben
./itun_bench/bench/bench.js --real-tun      # Echte Gerätezilen hinzufügen und --features cmp verwenden
./itun_bench/bench/bench.js --render        # Keine Erfassung, Neudarstellung aus dem Cache
./itun_bench/bench/bench.js --offline       # Vorhandene SVG-Links beibehalten, nichts hochladen
./itun_bench/bench/bench.js --timeout 1800  # Echtzeit-Obergrenze pro Host, Standard 1800 s
```

Die Erfassung schreibt über ein Staging-Verzeichnis, sodass bei einem Hostfehler oder Timeout das letzte gute Ergebnis erhalten bleibt und keine halbschriebenen Dateien in den aktuellen Durchlauf gelangen.

- Fehlgeschlagene Hosts werden aus der aktuellen Zusammenführung entfernt; die übrigen Hosts fahren mit Validierung und Darstellung fort. Erst wenn kein Host mehr verbleibt, wird der gesamte Durchlauf abgebrochen.
- Verglichen werden die übersprungenen Mengen, die Berichtsfingerabdrücke, die Fingerabdrücke gemeinsamer Zeilen zwischen Loopback- und Echtgeräte-Familie sowie die internen Fingerabdrücke der Echtgerätezeilen.
- `--render --offline` liest nur den Cache und generiert Tabellen und Diagramme neu.

## Echte Geräte und Referenzvergleich

Echte Szenarien erfordern Berechtigungen zum Öffnen von `/dev/net/tun` (Linux), `utun` (macOS) oder Wintun (Windows) und ändern die Adress- und Routentabellen des Hosts. Empfohlen wird die Ausführung auf einem dedizierten Host oder in einem isolierten Namespace.

- Linux erfordert in der Regel `CAP_NET_ADMIN`, macOS benötigt Root, Windows benötigt Administratorenberechtigungen.
- Nicht berechtigte Hosts markieren die echten Zeilen als übersprungen, statt die gesamte Erfassung abzubrechen.
- Beide Implementierungen unter Windows laden `wintun.dll` selbst; bei einem abweichenden Pfad wird `ITUN_WINTUN_DLL` gesetzt und das Erfassungsskript übergibt es an die ferne Ausführungsumgebung.

Die `tun-rs`-Referenz ist nur vorhanden, wenn das `cmp`-Feature aktiviert ist. Sie verwendet dieselben IPv6-Adressen, MTU und UDP-Loopback-Verkehr; die Messmethode stimmt mit den `itun`-Zeilen überein, sodass Zeilen auf demselben Host direkt ablesbar sind.

Die Gesamtübersicht dieser Suite findet sich im Abschnitt „Performance-Benchmarks“ am Anfang des Dokuments; alle Szenarien und die Details zu den realen Netzwerkkarten sind im Abschnitt „Performance-Benchmarks im Detail“ am Ende des Dokuments aufgeführt. Die entsprechenden Abschnitte der einzelnen Crates werden aus derselben Messrunde generiert.

## Tests

Die im Bericht am anfälligsten für stille Fehler betroffene Arithmetik wird in `tests/` abgedeckt: P50/P99-Interpolation, Ratenumrechnung und dass übersprungene Zeilen nicht am Berichtsfingerabdruck beteiligt sind. Ausführen nach Aktivierung des `test-util`-Features:

```sh
cargo test -p itun_bench --features test-util
```

## Detail zur Leistungsbewertung

${ ./bench/detail.md }

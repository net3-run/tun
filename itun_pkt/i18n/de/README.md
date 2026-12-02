# itun_pkt

Paketpool, Header-Parsing, Noise-Filterung, Prüfsummen- und GRO/GSO-Engine für reine IPv6-Netzwerk-Adapter.

Plattform-Backends nutzen sie zum Empfangen und Senden von Paketen, virtuelle Netzwerke nutzen sie zum Kapseln und Segmentieren; beide Seiten teilen dieselbe Puffer-Geometrie und vermeiden dadurch das Verschieben oder Nullsetzen der Nutzlast im Hot-Path.

Einzelkern-Speicherpool auf Basis von [hio_buf](https://crates.io/crates/hio_buf), vergibt Allokationen in seitenbündigen Blockstufen.

## Leistungsbewertung

${ ./bench.md }

## Kernfähigkeiten

### Puffer ohne Nullsetzung

`PktPool` reduziert `hio_buf::BufPool` auf die vier Größenstufen, die für Pakete benötigt werden; ein einziger `alloc_one`-Aufruf schließt die Allokation ab.

`PktBuf` erfasst Startpunkt, Länge und initialisierten Bereich der Nutzlast (`init_lo..init_hi`). Neue Blöcke werden nicht nullgesetzt; nur wenn eine API nicht initialisierte Bytes als `&[u8]` exponieren muss, werden die entsprechenden Grenzen nachträglich ergänzt – so kann der Empfangspfad vollständig ohne Nullsetzungstraffik auskommen.

Headroom und Tailroom sind reine Zeigerverschiebungen: Edits von `push_head` / `pull_head` und `push_tail` / `pull_tail` verschieben die Nutzlast nicht; `spare_head_mut` und `spare_tail_mut` schreiben vor dem Commit direkt in die reservierten Bereiche.

Standardmäßig sind 128 Byte Headroom und 32 Byte Tailroom reserviert; eine Batch allokiert 64 Slots im Voraus. `block_byte` liefert die Poolblockgröße für eine gegebene Geometrie, `block_cap` den Nutzlast-Spielraum desselben Blocks nach Abzug von Head- und Tailroom, `cfg_fits_block` prüft, ob die Empfangsgeometrie in den maximalen Poolblock passt (inkl. IPv6-Festlängen-Header), und `max_block_byte` gibt die Obergrenze des Poolblocks an.

### Parsing und Filterung

`Ipv6View::parse` führt eine Grenzprüfung des festlängigen IPv6-Headers durch und schneidet die Ansicht gemäß der deklarierten Nutzlastlänge ab; wird `None` zurückgegeben, wenn die Versionsnummer nicht 6 ist oder die deklarierte Länge das Pufferende übersteigt.

`flow_hash` hashet nur Felder, die sich nicht je nach Einzelpaket ändern: Flow-Label, Quell-/Zieladresse, nächster Header sowie die TCP/UDP/SCTP-Ports unmittelbar nach dem festlängigen Header. Nutzlastlänge, Traffic Class und Hop-Limit werden nicht berücksichtigt, sodass Datagramme unterschiedlicher Größe derselben Flow in denselben Queue landen.

Die Port-Auswertung setzt voraus, dass der Transport-Header direkt dem festlängigen Header folgt; bei Extension-Headern geben `src_port` und `dst_port` `None` zurück – es wird kein Header-Traversal durchgeführt.

`should_keep` filtert ausschließlich nach der Zieladresse, da diese bestimmt, ob das Paket an die eigene Maschine gerichtet ist. `FilterCfg::strict` verwirft sowohl `fe80::/10` als auch `ff00::/8`; Nicht-IPv6-Pakete werden immer verworfen.

### Flow-Identität

`FlowKey` ist die gemeinsame Flow-Identität für GRO und Mux. `FlowKey::new(src, dst)` konstruiert einen Schlüssel aus einem Adresspaar (zwei `u128`-Adressen); `addr_hash` liefert den Hash dieses Adresspaars, den der Mux-Flow-Cache zur Gruppenauswahl verwendet. Die Felder sind Teil der internen Implementierung und nicht Teil der öffentlichen API.

### Prüfsummen

Die Prüfsummenimplementierung summiert gemäß RFC 1071 32-Bit-Wörter in nativer Endianordnung auf 8 parallelen `u64`-Akku-Kanälen und faltet anschließend in 16 Bit zusammen, um lange Abhängigkeitsketten zu vermeiden und die automatische Vektorisierung zu erleichtern.

- `inet_csum` addiert eine Bytesequenz in die vom Aufrufer gelieferte initiale Summe.
- `ipv6_pseudo_sum` summiert den IPv6-Pseudo-Header; `compute_partial_csum` liefert eine Teilsumme, die ein Offload-Gerät direkt weiterrechnen kann.
- `fill_l4_csum` akzeptiert TCP/UDP-Pakete mit festlängigem IPv6-Header, setzt das Prüfsummenfeld in-place auf Null und schreibt den vollständigen Wert; bei einem abgeschnittenen Header, widersprüchlichen Längenfeldern oder einem nicht unterstützten Protokoll wird `false` zurückgegeben und das Paket bleibt unverändert.
- Bei einem Ergebnis von 0 wird `0xffff` geschrieben, damit der Peer ein Nullfeld nicht als „Prüfsumme deaktiviert" interpretiert.

### Empfangs-Aggregation

`GroTable::coalesce` fasst innerhalb einer Batch Segmente derselben Flow linear zusammen (Sechs-Tupel inkl. `NetId`), erhält die ursprüngliche Reihenfolge der überlebenden Pakete und liefert die Anzahl der zusammengefassten Segmente.

Nur TCP-ACK-Segmente mit Daten werden zusammengeführt; Handshake-, Connection-Tear-down- und Segmente mit anderen Flags nehmen nicht teil. UDP wird standardmäßig nicht aggregiert; `coalesce_with(batch, true)` aktiviert es für Sendepfade, die UDP-Segment-Offload verhandelt haben.

Die Aggregation hält sich an die IPv6-16-Bit-Nutzlastlängen-Obergrenze und die Poolblock-Obergrenze: Bei Überschreitung endet die aktuelle Aggregation, und die folgenden Segmente werden zu einem neuen Aggregationskopf. Jedes modifizierte Aggregat erhält erst am Batch-Ende einmalig eine neu berechnete Transport-Prüfsumme; unveränderte Pakete behalten ihre ursprüngliche Prüfsumme.

`UDP_GSO_SEG_MAX` ist die maximale Segmenteanzahl, die der Kernel in einem einzelnen UDP-GSO-Super-Paket akzeptiert (ältere Kerne: 64); die Sendeseiten-Aggregation darf diesen Wert nicht überschreiten.

### Sendesegmentierung

`gso_split` zerteilt ein TCP/UDP-Super-Paket gemäß `PktMeta::gso_size` und hängt die Segmente an die Ausgabebatch an; das letzte Segment erhält die verbleibenden Bytes. Jedes Segment erbt `net_id` und `flow_hash` des Quellpakets, und der GSO-Deskriptor wird entfernt. `gso_split_with` erlaubt die Angabe von Head- und Tailroom pro Segment, damit eine Queue ihre eigene Geometrie-Verpflichtung einlösen kann.

`GSO_SEG_MAX` begrenzt die Anzahl der Segmente pro Entfaltung, um zu verhindern, dass ein winziges `gso_size` ein Paket in Zehntausende Allokationen aufbläht. Ein Super-Paket mit null Nutzlast erzeugt weiterhin ein reguläres Paket. TCP-Segmente inkrementieren die Sequenznummer und behalten `FIN`/`PSH` nur im letzten Segment; das erste Segment behält `CWR`.

Bei einem Segmentierungsfehler existieren bereits in die Ausgabebatch eingefügte vorangehende Segmente weiter; der Aufrufer muss diese Batch zurückrollen oder verwerfen – ein Halbfertiges darf nicht in den Live-Betrieb gehen.

`wire_ready` schreibt die gesamte Batch in eine Form um, die ohne Offload-Gerät direkt sendefähig ist: Super-Pakete werden in ursprünglicher Reihenfolge durch Segmente ersetzt, ausstehende Prüfsummen werden in-place berechnet. Pakete, die nicht umschreibbar sind, werden aus der Batch entfernt, statt die ganze Runde zu scheitern – denn jedes verbleibende Paket muss unverändert in den Live-Betrieb gehen. Liegt kein Offload-Paket in der Batch, erfolgt lediglich eine Deskriptor-Prüfung pro Paket ohne Datenzugriff.

### Test-Utilities

Die `test-util`-Feature stellt korrekt prüfsummenbasierte Packet-Konstrukteure `udp6`, `udp6_flow` und `tcp6` sowie `echo_swap` bereit (vertauscht Adressen und Ports und berechnet die Prüfsumme neu) für Tests, Beispiele und Benchmark-Suites.

## Verwendung

Der folgende Ablauf entspricht `examples/pkt_pool.rs`: Ein Paket aus dem Pool allozieren, eine IPv6/UDP-Nutzlast schreiben, den Header parsen und die Prüfsumme nachträglich ergänzen.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("kein IPv6-Paket")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Das Prüfsummenfeld ist ursprünglich null; fill_l4_csum ergänzt es in-place.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Prüfsummenberechnung fehlgeschlagen".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## API

### `PktPool::alloc_one`

Wählt nach `headroom + tailroom + cap` die kleinste verfügbare Größenstufe und allozierte ein leeres Paket. Wenn alle drei Werte null sind, ein Overflow auftritt oder keine Stufe ausreicht, wird `NoSpace` zurückgegeben. Die Stufe kann größer als die Anfrage sein; der Überschuss wird dem Tailroom zugeschlagen.

### `PktBuf::rx_buf_mut`

Liefert ein schreibbares Fenster von `head - prefix` bis zum Blockende; die Bytes bleiben im Zustand „vermutlich nicht initialisiert". Das Backend platziert den Kernel-Lesezeiger direkt in dieses Fenster, ohne vorher zu nullsetzen.

### `PktBuf::commit_rx`

Nach Rückkehr des Empfangsaufrufs werden die tatsächlich geschriebenen `total` Bytes als Nutzlast committet und der Startpunkt um `prefix` vorverlegt. Dies ist eine `unsafe`-Methode: Bei `true` muss der Kernel die ersten `total` Bytes des Fensters bereits initialisiert haben.

### `PktBuf::put_payload`

Hängt eine Bytesequenz an das Nutzlastende an und schreibt direkt in den Zielspeicher ohne vorheriges Nullsetzen. Bei unzureichendem Speicher wird `false` zurückgegeben, das Paket bleibt unverändert.

### `PktBatch`

`new` allokiert im Voraus eine Batch von Slots; `with_capacity` erlaubt eine eigene Kapazität. `drain` und `drain_prefix` behalten den zugrunde liegenden Vektor bei und leeren die Elemente; `retain` behält in-place die passenden Pakete. Die Batch implementiert gleichzeitig `TunBatch`, sodass `alloc_one` direkt aus dem zugehörigen Pool allozierte werden kann.

### `Ipv6View::parse`

Parst den festlängigen IPv6-Header und validiert die deklarierte Nutzlastlänge. Die zurückgegebene Ansicht leiht sich das Präfix des Pakets aus; nachfolgende Lese-/Schreibzugriffe sollten die Leihgabe so früh wie möglich beenden.

### `Ipv6View::should_keep`

Entscheidet anhand der Zieladresse, ob das Paket behalten wird. Äquivalent zum separaten `should_keep(pkt, cfg)`, das lediglich Parsing und Prüfung kombiniert.

### `Ipv6View::flow_hash`

Liefert den Flow-Hash, der zur Queue-Auswahl und zum Beibehalten der Flow-Affinität dient. Extension-Header erzeugen keinen Fehler; der Port-Bereich wird lediglich als nicht lesbar behandelt.

### `FlowKey`

Gemeinsame Flow-Identität für GRO und Mux. `FlowKey::new(src, dst)` konstruiert einen Schlüssel aus einem Adresspaar (zwei `u128`-Adressen); `addr_hash` liefert den Hash dieses Paares für die Bucket-Auswahl im Mux-Flow-Cache. Die Felder sind interner Implementierungsteil und nicht Teil der öffentlichen API.

### `fill_l4_csum`

Ergänzt die Prüfsumme für TCP/UDP-Pakete mit festlängigem IPv6-Header. Akzeptiert nur Transport-Header, die von dieser Crate vollständig dekodiert werden können; andere Protokolle oder defekte Pakete liefern `false`.

### `GroTable::coalesce`

Aggregiert in-place und liefert die Anzahl der Zusammenführungen. `coalesce_with(batch, udp)` steuert, ob UDP zusammengeführt wird; Sendepfade ohne verhandeltes UDP-Segment-Offload sollten `false` übergeben.

### `gso_split` / `gso_split_with`

Zerlegt ein Super-Paket gemäß Deskriptor und hängt die Segmente an die Ausgabebatch an. Standardmäßig werden 128/32 Bytes Head- bzw. Tailroom verwendet; verspricht eine Queue eine andere Geometrie, kommt `gso_split_with` zum Einsatz.

### `GSO_SEG_MAX`

Maximale Anzahl an Segmenten pro `gso_split`-Entfaltung, fixiert auf 2048.

### `wire_ready`

Schreibt alle Pakete in der Batch mit GSO oder ausstehender Prüfsumme in reguläre, sofort sendefähige Pakete um. Liegt kein Offload-Paket vor, besteht der Overhead lediglich aus einer Deskriptor-Prüfung pro Paket.

### Prüfsummen-Hilfsfunktionen

- `inet_csum(data, initial)`: Addiert eine Bytesequenz gemäß RFC 1071 in die 64-Bit-Initialsumme des Aufrufers.
- `csum_fold(acc)`: Faltet einen 64-Bit-Akku in eine 16-Bit-Ergänzungszweier-Prüfsumme.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: Teilsumme für den IPv6-Pseudo-Header.
- `compute_partial_csum(...)`: Liefert eine Prüfsummen-Saat, die ein Offload-Gerät direkt weiterrechnen kann.

### Protokoll-Konstanten

`IPV6_HDR_LEN` ist 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` sind 6, 17 bzw. 58 – genutzt für Packet-Konstruktion und Parsing-Entscheidungen.

### Geometrie- und Filter-Hilfsfunktionen

- `block_byte(headroom, tailroom, mtu)`: Liefert die Bytezahl des Poolblocks, in den diese Geometrie fällt; bei unzureichender Kapazität `None`.
- `block_cap(headroom, tailroom, mtu)`: Liefert die Nutzlastkapazität des Poolblocks nach Abzug von Head- und Tailroom; bei unzureichender Kapazität `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: Prüft, ob die Empfangsgeometrie in den maximalen Poolblock passt (IPv6-Festlängen-Header bereits berücksichtigt).
- `max_block_byte()`: Obergrenze des Poolblocks.
- `should_keep(pkt, cfg)`: Parst und entscheidet, ob ein Paket behalten werden soll; `FilterCfg::strict()` verwirft Link-Layer-lokale und Multicast-Zieladressen.

### Test-Packet-Konstrukteure

Das `test-util`-Feature exportiert `udp6`, `udp6_flow`, `tcp6` und `echo_swap`. Sie erzeugen korrekt prüfsummenbasierte Pakete und stehen Tests, Beispielen und Benchmark-Suites zur Verfügung; sie sind nicht Teil der Release-Builds.

## Abhängigkeiten

- [itun_trait](https://crates.io/crates/itun_trait): Vertrag für Pakete und Batches, `PktMeta` und `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): Seitenbündiger Block-Pool mit Größenstufen.
- [ihash](https://crates.io/crates/ihash): Flow-Hash.

## Leistungsbewertung – Details

${ ./bench/detail.md }

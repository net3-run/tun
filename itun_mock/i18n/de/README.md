# itun_mock

Privilegienloser bidirektionaler virtueller Netzwerkadapter-Simulator.

Koppelt zwei virtuelle Links im Speicher – ohne Administratorrechte, Kernel-Treiber oder physische Geräte – und ermöglicht den vollständigen Ablauf von Paketempfang, Filterung, Lastverteilung, Backpressure und Steuerungsfläche.

Geeignet für Unit-Tests, Beispiele und Benchmark-Suiten; läuft auch unter Miri.

## Kernfähigkeiten

### Gepaarte Endpunkte

`MockTunPair::new` legt beide Enden gemäß `TunCfg` an. Jedes Ende verfügt über eine eigenständige Steuerungsfläche und `queue_cnt` Warteschlangen; bei leerem Namen werden die Enden als `mock0` und `mock1` bezeichnet, bei konfiguriertem Namen teilen sich beide Enden denselben Namen, da sie dieselbe virtuelle Verbindung beschreiben.

Die Warteschlangen basieren auf `Rc<RefCell<..>>`; das gesamte Objekt ist `!Send` – entsprechend der von ihm ersetzten Single-Thread-Runtime muss es auf dem Thread bleiben, der es erstellt hat.

### Datenfläche

Pakete, die an ein Ende gesendet werden, durchlaufen zunächst dessen eigenes Rausch- und MTU-Filtering und werden anschließend per IPv6-Fünf-Tupel-Hash in eine der Warteschlangen am Gegenende abgeleitet – so wird das RSS-Verhalten echter Mehrwarteschlangen-Netzwerkadapter nachgebildet.

Poolblöcke werden direkt zwischen den Enden übergeben; eine Hin- und Rücksendung verschiebt lediglich einen Zeiger, ohne Nutzdaten zu kopieren. Wird der letzte Halter eines Blocks freigegeben, kehrt dieser in den ursprünglichen Pool zurück.

Jede Warteschlange speichert maximal `QUEUE_CAP` (64) Pakete:

- `send_batch` akzeptiert nur den längsten Präfixabschnitt, der in die Warteschlange passt und sequentiell geroutet wurde; passt bereits das erste Paket nicht, wird 0 zurückgegeben, der Rest verbleibt im Batch.
- `recv_batch` blockiert an einer leeren Warteschlange, bis das Gegenende schreibt und sie aufweckt – geeignet zur Verifikation von Backpressure und Abbruchsicherheit.

Sowohl Sende- als auch Empfangsseite filtern Rauschen und MTU-Überschreitungen; echte Backends filtern nur auf der Empfangsseite – der Stub ist strikter.

Beim Empfang wird die `PktMeta` der Sendeseite direkt wiederverwendet, einschließlich `net_id` und GSO-Deskriptoren – eine Neuverifikation wie bei echten Geräten entfällt. Tests, die auf geräteübergreifende Metadaten angewiesen sind, gelten nur für den Stub.

Die Anzahl der Warteschlangen je Seite entspricht exakt `queue_cnt`; Lastverteilungstests mit mehreren Warteschlangen repräsentieren daher nur Linux. Die echten Backends unter macOS und Windows öffnen jeweils nur eine Warteschlange.

### Steuerungsfläche

`MockTunCtl` verwaltet MTU, virtuelle IPv6-Adressen und die Routentabelle im Speicher; dynamische Steuerungseffekte lassen sich in Echtzeit zurücklesen und verifizieren. Die Semantik ist mit den echten Backends abgestimmt:

- Eine Adresse, eine Präfixart; ein Zielpräfix, eine Route; Löschen wirkt identitätsbasiert.
- Linklokale, Multicast-, Loopback- und unbestimmte Adressen geben `NotSupported` zurück.
- Das Löschen einer Adresse entfernt den bevorzugten Quellendpunkt gepinnter Routen.
- `add_route` ersetzt eine Zeile nur, wenn sich der Metricwert unterscheidet – konsistent mit Linux und Windows; macOS behält die alte Zeile, ein Metricwechsel erfordert bei `sync_route_li` ein Löschen und ein Hinzufügen.
- `del_route` löscht nach dem Zielpräfix – konsistent mit macOS und Windows; Linux löscht nach Ziel und Metric und entfernt nur Schnappschusszeilen.
- Ein Präfixwechsel räumt den bevorzugten Quellendpunkt nicht auf – konsistent mit macOS und Windows; Linux tut es.
- `norm_route` faltet den Metricwert `0` gemäß Linux-Konvention zu `1024` zusammen.

Der Stub übernimmt die Linux-Metric-Faltkonvention, damit dieselbe Deklaration auf allen drei Backends konsistent verglichen werden kann; `del_addr` entfernt den bevorzugten Quellendpunkt gepinnter Routen – konsistent mit Linux und macOS. Für strikte Linux-Routenlöschsemantik den Geräte-Stub in den mux-Tests verwenden.

Beim Öffnen wird die 10-Byte-Header-Reserve von `vnet_hdr` und die Warteschlangenzahl-Obergrenze von 256 geprüft – konsistent mit Linux. `set_mtu` lehnt Werte ab, die unter dem IPv6-Minimum liegen oder über der beim Öffnen gesetzten MTU: Das Empfangsfenster ist beim Öffnen festgelegt und kann, wie bei echten Geräten, nur durch Neuaufruf vergrößert werden.

## Verwendung

Der folgende Ablauf entspricht `examples/pair_echo.rs`: Einer Seite eine Adresse hinzufügen, von der anderen Seite ein IPv6/UDP-Paket senden, dann am Gegenende empfangen und die Steuerungsfläche zurücklesen.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Konstruiert ein IPv6/UDP-Paket; der simulierte Adapter filtert und leitet nur nach IPv6-Header weiter.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // Das Gegenende leitet per IPv6-Fünf-Tupel-Hash weiter; bei einer einzigen Warteschlange landet das Paket zwingend hier.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "{sent} Pakete gesendet, {got} Pakete empfangen, erstes Payload {} Byte",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, Adresse={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Schnittstelle

### `MockTunPair::new`

Legt beide Enden gemäß Konfiguration an. Bei ungültiger Konfiguration, wenn die Empfangsgeometrie nicht in einen Poolblock passt, wenn die `vnet_hdr`-Header-Reserve weniger als 10 Bytes beträgt oder die Warteschlangenzahl 0 ist oder 256 überschreitet, wird ein Fehler zurückgegeben – es verbleibt kein halbfertiges Objekt.

### `MockSide`

Die beiden öffentlichen Felder eines Endes: `ctl` ist die Steuerungsfläche, `queue_li` die nach `queue_idx` sortierten Warteschlangen.

### `MockTunQueue::rx_len`

Gibt die Anzahl der Pakete zurück, die derzeit in dieser Warteschlange warten. Tests können vor dem Blockieren in `recv_batch` prüfen, ob die Warteschlange nicht leer ist.

### `QUEUE_CAP`

Die Kapazität einer einzelnen Empfangswarteschlange, fest auf 64 gesetzt.

### `MockTunCtl`

Implementiert `TunCtl` und bietet `name`, `if_idx`, `mtu`, `set_mtu`, Hinzufügen und Löschen sowie Zurücklesen von Adressen und Routen, zusätzlich `norm_route`. Hinzufügen und Löschen sind idempotent; `sync_addr_li` und `sync_route_li` konvergieren ohne Sonderfälle.

## Abhängigkeiten

- [itun_trait](https://crates.io/crates/itun_trait): Verträge für Geräte, Warteschlangen, Steuerungsfläche und virtuelles Netzwerk.
- [itun_pkt](https://crates.io/crates/itun_pkt): Poolblöcke, IPv6-Parsing und Rauschfilterung.
- [hio](https://atomgit.com/net3/hio): Single-Thread-Aufwachprimitive über die `sync`-Feature-Flag.

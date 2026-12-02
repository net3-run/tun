# itun_linux

Natives Multi-Queue- und Offload-beschleunigtes TUN-Backend für Linux.

Durch `IFF_MULTI_QUEUE` wird jedem Kern eine eigenständige Queue-Deskriptor-Zuweisung gebunden, über `IFF_VNET_HDR` werden virtio-Offload-Header im reservierten Kopfbereich direkt an Ort und Stelle gelesen und geschrieben, und über nativem `AF_NETLINK` werden IPv6-Adressen und Routen verwaltet.

Geeignet für Overlay-Netzwerke oder Weitergabeprogramme auf Linux, die je Kern eine exklusive Queue benötigen und GSO/GRO-Offload bei geringem Systemsaufruf-Overhead erfordern.

## Leistungsbewertung

${ ./bench.md }

## Kernfähigkeiten

### Geräte und Queues

`LinuxTun::open` erstellt eine TUN-Schnittstelle und gibt den Steuer-Handle sowie die konfigurierte Anzahl geöffneter Queues zurück. Die erste Queue erstellt die Schnittstelle und erhält den Namen vom Kernel; die übrigen Queues werden an dieselbe Schnittstelle angehängt. Die Obergrenze für die Queue-Anzahl beträgt 256.

Bei aktiviertem `vnet_hdr` liest und schreibt jede Queue einen 10-Byte-`virtio_net_hdr` im reservierten Kopfbereich; der Headroom muss mindestens 10 Bytes betragen.

Beim Öffnen des Geräts werden Offload-Fähigkeiten verhandelt:

- `TUN_F_CSUM`, `TUN_F_TSO6` und `TUN_F_USO6` werden angefordert.
- Lehnt ein älterer Kernel `TUN_F_USO6` ab, wird auf TCP-only-Offload zurückgefallen; das Gerät lässt sich weiterhin normal öffnen. `LinuxTunCtl::udp_gso` meldet, ob UDP-Segmentation-Offload verfügbar ist.
- Bei deaktiviertem `vnet_hdr` wird die gerätebezogene Offload-Maske auf null gesetzt, damit persistente Schnittstellen nicht die Konfiguration eines vorherigen Prozesses übernehmen.

Beim Öffnen wird über `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` die Geräte-GRO-Obergrenze auf „Pool-Block − Headroom − Tailroom" herabgesetzt, um GRO-Lesezugriffe nahe 64 KiB ohne Unterbau-Frame zu vermeiden. Ältere Kernels, die dieses Attribut nicht akzeptieren, überspringen diesen Schritt; es entgeht lediglich ein einzelnes GRO-Paket in der Nähe der Obergrenze, die Öffnung bleibt unberührt.

### Empfang

Queue-Deskriptoren werden mit `O_NONBLOCK` geöffnet. Jeder Empfangsversuch führt einen einzigen nicht blockierenden Lesezugriff aus; leere Queues übergeben den Deskriptor an `wait_raw_fd` von `hio` und lesen erst nach der Bereitschaftssignalisierung – kein Leerlauf-Polling.

Bei aktiviertem `vnet_hdr` werden zwei `readv`-Segmentierungen verwendet: Die erste liest direkt in den reservierten Kopfbereich, die zweite in einen wiederverwendbaren 64-KiB-Overflow-Puffer. GSO-Superpakete, die den ersten iovec überschreiten, werden genau einmal in einen ausreichend großen Pool-Block kopiert und anschließend regulär übergeben.

Nach dem Empfang eines Pakets:

- Der virtio-Header wird dekodiert, das 10-Byte-Frame abgestreift; nicht parsebare Frames werden verworfen.
- Pakete mit GSO-Deskriptor werden gemäß Queue-Geometrie in reguläre Segmente aufgeteilt; bei Aufteilungsfehler werden bereits angefügte Segmente zurückgerollt.
- Pakete mit gesetztem `needs_csum` werden an Ort und Stelle mit korrekter Prüfsumme versehen und die Markierung wird gelöscht.
- Linklokale und Multicast-Destinationsadressen werden gefiltert, anschließend wird der Flow-Hash berechnet.

Queues, die gerade Pakete erhalten haben, führen einige sofortige Wiederholungen aus, bevor sie in den Wartemodus wechseln – um den pro Batch fälligen Scheduling-Rundlauf zu reduzieren. Idle-Queues gehen bereits nach dem ersten leeren Lesezugriff in den Wartezustand über.

Ohne `hio`-Runtime geben Queues `NotSupported` zurück – kein Panic.

### Senden

Ohne aktiviertes `vnet_hdr` werden GSO- und Prüfsummen-Offload-Pakete zunächst per `wire_ready` in direkt übertragbare reguläre Pakete umgeschrieben.

Bei aktiviertem `vnet_hdr`:

- Zuerst werden ungültige Deskriptoren entfernt, die der Kernel ablehnen würde, damit ein einzelnes Paket den gesamten Schreibdurchlauf nicht zunichtemacht.
- Bei mindestens zwei Paketen im Batch werden Segmente desselben Flusses zu Superpaketen zusammengefasst, die der Kernel in einem Durchgang segmentiert.
- UDP-Koaleszenz wird nur nach erfolgreicher Verhandlung von `TUN_F_USO6` aktiviert.
- Pro Paket wird ein permanent bereitstehender 10-Byte-Scratch-Header für `writev` verwendet; das Originalpaket bleibt unverändert.

Bei `EAGAIN` während des Sendens wird auf Schreibbereitschaft gewartet. Ein Kurzschreibzugriff bedeutet, dass bereits einige Bytes auf der Leitung waren; das Paket wird zusammen mit dem Fehler verworfen – kein Retry.

### Control-Plane

`LinuxTunCtl` fügt per nativem `AF_NETLINK` IPv6-Adressen und statische Routen hinzu und entfernt diese, ohne `ip` oder `ifconfig` aufzurufen.

- Bei der Adresseninjektion wird `IFA_F_NODAD` gesetzt, um die Duplicate-Address-Detection-Verzögerung zu umgehen.
- Adress- und Routen-Snapshots werden beim Öffnen, beim Starten/Stoppen der Schnittstelle und bei Präfixkonflikten aktualisiert; reguläre Hinzufügungen werden nach Kernelbestätigung verbucht, nach der Adressentfernung wird der Routen-Snapshot neu eingelesen, da der Kernel dabei den Preferred Source der gepinnten Routen löst.
- Pro Adresse wird nur ein Präfix behalten; ein anderes Präfix derselben Adresse wird erst entfernt und erneut hinzugefügt – die Entfernung löscht den Preferred Source der gepinnten Routen.
- Metric `0` wird auf die Kernel-Standardpriorität `1024` normalisiert.
- Es werden ausschließlich im Snapshot registrierte Routen entfernt; gleichzielige Routen des Systems oder anderer Prozesse bleiben unverändert.
- Beim Deaktivieren von Offloads wird die Gerätemaske auf null gesetzt.

## Verwendung

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adressen und Routen wirken erst, wenn die Schnittstelle im up-Zustand ist.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Der Kernel hat UDP-Segmentation-Offload nicht verhandelt; die Sendeseite koalesziert keine UDP-Datagramme.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Jede Queue sollte einem eigenen Kern zugeordnet werden; hier ist nur der Empfangsaufruf einer einzelnen Queue dargestellt.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Adressen und Routen per Control-Plane hinzufügen und entfernen:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Der Preferred Source muss eine bereits auf dieser Schnittstelle deklarierte Adresse sein.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Berechtigungen

Das Öffnen von `/dev/net/tun`, `TUNSETIFF`, die Änderung von Schnittstellen-MTU und -Flags sowie das Hinzufügen/Entfernen von Adressen und Routen über Netlink erfordern `CAP_NET_ADMIN` – in der Regel wird als root ausgeführt.

Bei unzureichenden Berechtigungen wird der OS-Fehler in `TunError::PermissionDenied` umgeleitet. Das Crate stufte nicht eigenständig Berechtigungen; für Stufung oder Servicebetrieb kann [elev](https://crates.io/crates/elev) in Kombination mit dem `hot`-Feature von `itun` verwendet werden.

## Schnittstellen

### `LinuxTun::open`

Erstellt das Gerät und gibt `(LinuxTunCtl, Vec<LinuxTunQueue>)` zurück. Bei ungültiger Konfiguration, Queue-Anzahl über 256, unzureichendem Headroom für den virtio-Header, Geometrie über dem Pool-Block oder fehlgeschlagenem Systemaufruf wird ein Fehler zurückgegeben.

### `LinuxTunQueue`

Implementiert `TunQueue<Batch = PktBatch>` mit `queue_idx`, `recv_batch` und `send_batch`. Jede Queue sollte einem eigenen Kern zugeordnet werden.

### `LinuxTunCtl::set_up`

`SIOCGIFFLAGS` / `SIOCSIFFLAGS` wird verwendet, um ausschließlich `IFF_UP` umzuschalten; alle übrigen Flags bleiben erhalten, und Adress- sowie Routen-Snapshots werden aktualisiert.

### `LinuxTunCtl::udp_gso`

Meldet, ob das Gerät `TUN_F_USO6` akzeptiert. Erst wenn wahr, koalesziert die Sendeseite UDP-Segmente.

### `TunCtl`-Implementierung von `LinuxTunCtl`

Stellt `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route` bereit. Die MTU darf den Öffnungswert nicht überschreiten; Adress- und Routen-Entfernungen werden nach Geräteidentität abgeglichen – bereits nicht vorhanden gilt als Erfolg.

## Abhängigkeiten

- [itun_trait](https://crates.io/crates/itun_trait): Queue-, Control-Plane- und Adresstypen.
- [itun_pkt](https://crates.io/crates/itun_pkt): Pool, IPv6-Parsing, Prüfsummen und GRO/GSO.
- [hio](https://atomgit.com/net3/hio): FD-Bereitschaftswartung über das `watch`-Feature.
- [libc](https://crates.io/crates/libc): TUN-ioctl und Netlink-Systemaufrufe.

## Details zur Leistungsbewertung

${ ./bench/detail.md }

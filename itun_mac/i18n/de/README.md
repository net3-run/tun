# itun_mac

macOS-`utun`-Batchvektorsendung und -empfang sowie nativer BSD-Steuerungsbackend.

Überträgt per einzeltem Systemaufruf via `recvmsg_x` / `sendmsg_x` von XNU bis zu 64 Datenpakete, trennt über zwei `iovec`-Segmente den 4-Byte-Protokollfamilienkopf von der IPv6-Nutzlast; der Empfangspfad verschiebt die Nutzlast weder noch setzt er sie auf Null.

Die Steuerungsebene verwendet direkt BSD-`ioctl` und `PF_ROUTE`-Routenmeldungen, ohne `ifconfig`- oder `route`-Prozesse zu starten.

## Leistungsbewertung

${ ./bench.md }

## Kernfähigkeiten

### Batch-Verkehr

Eine `utun`-Steuerungssocket entspricht einer Queue, unabhängig von der konfigurierten Queuenzahl; für Multicore-Einsatz fächert die obere Schicht per Flow-Hash auf einer einzelnen Queue aus.

`MacTunQueue` erkennt beim Öffnen die privaten Symbole `recvmsg_x` und `sendmsg_x`:

- Sind die Symbole verfügbar, verschiebt ein Aufruf maximal 64 Pakete.
- Versteckt die Sandbox die Symbole, wird automatisch auf je einen `recvmsg`- bzw. `sendmsg`-Aufruf pro Paket zurückgefallen.

Die Empfangs-Slots weisen Poolpakete vorab zu; der zweite `iovec` zeigt direkt auf die Paketnutzungslast, der erste auf den 4-Byte-Protokollfamilien-Scratch-Bereich. Nach dem Schreiben durch den Kernel wird nur die tatsächliche Länge übermittelt – kein Kopieren, kein Nullsetzen.

Beim Senden wird für jeden Slot die IPv6-Familienmarke wiederhergestellt und über zwei `iovec`-Segmente gesendet; ein Empfangsrundgang überschreibt diese Scratch-Slots, daher wird bei jedem Sendevorgang neu geschrieben.

Leere Queues werden über den kqueue-Readiness-Wait von `hio` in den Wartestand versetzt; Queues, die soeben Pakete empfangen haben, führen zuerst einige sofortige Versuche durch, bevor sie warten. Ohne `hio`-Runtime wird `NotSupported` zurückgegeben.

Die vom Empfangsslot aufnehmbare Rahmenlänge ergibt sich aus der Poolblockgröße abzüglich Kopf- und Fußreserven, daher kann `mtu_bound` kleiner als die Blockgröße sein; Rahmen, die das Limit überschreiten, werden nicht empfangen.

### Steuerungsebene

`MacTunCtl` verwaltet Aktivierung/Deaktivierung des Interfaces, MTU, IPv6-Adressen und Routen:

- Interface-Flags und MTU werden über `SIOCGIFFLAGS` / `SIOCSIFMTU` gesetzt.
- Adressen werden über `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` verwaltet; beim Hinzufügen wird `IN6_IFF_NODAD` mitgegeben.
- Routen werden über `RTM_ADD` / `RTM_DELETE` auf dem `PF_ROUTE`-Socket verwaltet.

Beim Adresspräfixwechsel wird zuerst die alte Form entfernt und dann die neue hinzugefügt, da Darwin einen zweiten Alias akzeptiert, aber die alte Maske beibehält. Das Löschen einer Adresse schreibt die Kernel-Route nicht um, sondern räumt nur den fixierten bevorzugten Quelladresse im Snapshot auf: Der Kernel behält die Route bei und lässt das System eine andere Quelladresse auswählen; ein Überschreiben könnte die Route stattdessen entfernen.

Beim Adresspräfixwechsel wird die fixierte Route zuerst erfasst und nach dem erneuten Einsetzen der Adresse wiederhergestellt:

- Löschen fehlgeschlagen: Snapshot wird auf die Form ohne Quelle umgestellt.
- Löschen erfolgreich, aber erneutes Hinzufügen mit Quelle fehlgeschlagen: Es wird versucht, eine Route ohne Quelle wieder einzurichten, um ein Dead End am Ziel zu vermeiden; nur wenn auch dieser Fallback fehlschlägt, wird der Eintrag aus dem Snapshot entfernt.

Im Routen-Snapshot wird pro Zielpräfix nur ein Eintrag gehalten, da der Routen-Socket nach Ziel plus Maske abgleicht. Ein `EEXIST` beim Hinzufügen bedeutet, dass bereits eine Route diesen Präfix besitzt, aber nicht garantiert von diesem Handle installiert wurde – daher wird er nicht im Snapshot erfasst; beim Löschen werden ausschließlich die im Snapshot erfassten Ziele übermittelt, um versehentlich eigene Host-Routen zu löschen.

## Verwendung

Da der Kernel den `utun`-Einheitennamen zuweist, wird zuerst die Queue geöffnet, um den Namen zu erhalten, und dann Name, MTU und das vom Queue unterstützte Maximum an die Steuerungsebene übergeben:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Die Steuerungsebene wendet zuerst das MTU an und startet das Interface.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Der Paketversand und -empfang entspricht dem anderer Backends:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Berechtigungen

Zum Anlegen eines `utun`-Steuerungssockets, Ändern von Interface-Flags und MTU sowie Hinzufügen/Löschen von Adressen und Routen sind root-Berechtigungen erforderlich.

Bei unzureichenden Berechtigungen wird der Fehler als `TunError::PermissionDenied` abgebildet. Das Crate privilegiert nicht selbst; wenn ein Betrieb als Systemdienst oder mit erhöhten Rechten erforderlich ist, kann in Kombination mit dem `hot`-Feature von `itun` [elev](https://crates.io/crates/elev) verwendet werden.

## Schnittstelle

### `MacTunQueue::open`

Öffnet eine `utun`-Queue gemäß `TunCfg`. Ein leerer Name oder `utun` lässt den Kernel die Einheit zuweisen; `utun<N>` verlangt eine bestimmte Einheit. Bei ungültiger Konfiguration, wenn die Empfangsgeometrie nicht in den Poolblock passt oder die Socketeinstellungen fehlschlagen, wird ein Fehler zurückgegeben; ein Fehlschlag der Puffereinstellungen beeinträchtigt das Öffnen nicht.

### `MacTunQueue::name`

Gibt den vom Kernel zugewiesenen Interface-Namen zurück.

### `MacTunQueue::mtu_bound`

Gibt das maximal empfangbare MTU unter Berücksichtigung des aktuellen Poolblocks und der Reserven zurück. Die Steuerungsebene nutzt es, um MTU-Werte abzulehnen, die beim Empfang gekürzt würden.

### `MacTunCtl::open`

Öffnet die Steuerungsebene, wendet das MTU an und startet das Interface. Für `max_mtu` wird in der Regel `queue.mtu_bound()` übergeben; ein MTU unter dem IPv6-Minimum gibt `InvalidMtu` zurück, über das Maximum `NoSpace`.

### `TunCtl`-Implementierung von `MacTunCtl`

Stellt `name`, `if_idx`, `mtu`, `set_mtu`, Hinzufügen/Löschen von Adressen und Routen sowie Lesezugriff bereit. Das Löschen von Adressen und Routen ist idempotent; Routen werden nach dem Ziel abgegleicht.

## Abhängigkeiten

- [itun_trait](https://crates.io/crates/itun_trait): Queues, Steuerungsebene und Adresstypen.
- [itun_pkt](https://crates.io/crates/itun_pkt): Pool, IPv6-Parsing, Prüfsumme und Fragmentierung.
- [hio](https://atomgit.com/net3/hio): kqueue-Readiness-Wait über das `watch`-Feature.
- [libc](https://crates.io/crates/libc): Darwin-Steuerungssocket, `ioctl` und Routenmeldungen.

## Details der Leistungsbewertung

${ ./bench/detail.md }

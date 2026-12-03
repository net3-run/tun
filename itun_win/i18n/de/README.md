# itun_win

Gemeinsam genutzte Wintun-Speicherringe unter Windows und IP-Helper-Steuerungsbackend.

Lädt `wintun.dll` dynamisch, bindet das Leseereignis in den IOCP-Wartepaketmechanismus von `hio` ein und führt eine notwendige Kopie zwischen dem gemeinsam genutzten Ring und den Pool-Paketen durch.

Die Steuerungsebene ruft IP Helper anhand der Schnittstellen-LUID auf, konfiguriert die MTU, deaktiviert die Erkennung doppelter Adressen und verwaltet IPv6-Adressen und -Routen.

## Benchmarks

${ ./bench.md }

## Kernfunktionen

### Dynamische Bindung von Wintun

`Wintun` lädt die Bibliothek bei der ersten Verwendung und löst alle Einstiegspunkte auf; im Hot Path werden ausschließlich Funktionszeiger aufgerufen.

Standard-Ladereihenfolge:

1. Der über die Umgebungsvariable `ITUN_WINTUN_DLL` angegebene Pfad.
2. `wintun.dll` im selben Verzeichnis wie die ausführbare Datei.
3. Die Standardsuchreihenfolge des Systems.

Die ersten beiden Schritte werden zuerst ausgeführt, um zu verhindern, dass bösartige `PATH`-Einträge die DLL über den reinen Dateinamen kapern. Soll die Standardsuche vollständig vermieden werden, sollte bei der Bereitstellung die Umgebungsvariable gesetzt oder die DLL neben der ausführbaren Datei abgelegt werden.

Ein bereits vorhandener Adapter mit demselben Namen wird direkt geöffnet, andernfalls wird er erstellt. Die Adapter-GUID wird aus dem Namen abgeleitet, sodass seine Identität über Neustarts hinweg stabil bleibt.

Wintun stellt pro Adapter nur ein Paar gemeinsam genutzter Ringe bereit. Daher wird unabhängig von der Konfiguration von `queue_cnt` nur eine Warteschlange geöffnet; die Verteilung auf mehrere Kerne erfolgt in höheren Schichten per Flow-Hash. Pro Adapter ist nur eine Sitzung zulässig. Wurde ein Adapter mit demselben Namen bereits von einem anderen Prozess geöffnet, wird `AlreadyExists` zurückgegeben.

### Paketempfang

`WinTunQueue` holt Pakete aus dem Empfangsring, parst und filtert IPv6, kopiert sie in Pool-Pakete und gibt den Ring-Slot anschließend sofort frei.

Ist der Ring leer, wird das Read-Wait-Ereignis der Sitzung an die IOCP-Wartepaket-Brücke von `hio` übergeben, ohne einen Polling-Thread zu belegen. Da synchrone Ereignisse weder Hang-ups noch Fehler melden, ist die Wartezeit auf 1 Sekunde begrenzt. Beim nächsten Paketempfang wird ein verschwundener Adapter in `ERROR_HANDLE_EOF` umgewandelt, sodass der Vorgang nicht dauerhaft hängen bleibt.

Pro Paketempfang werden höchstens 64 Runden verarbeitet, damit ein Filtersturm nicht einen ganzen Kern belegt. Gewartet wird nur, wenn in der aktuellen Runde noch kein Paket empfangen wurde; wurde bereits ein Paket empfangen, wird sofort an den Aufrufer zurückgekehrt.

### Paketversand

Wintun bietet weder Segmentierungs- noch Prüfsummen-Offloading. Vor dem Senden werden GSO-Superpakete daher mit `wire_ready` in normale Segmente zerlegt und ihre Prüfsummen vervollständigt.

Anschließend wird für jedes Paket ein Slot im Sendering reserviert, die Nutzlast kopiert und der Slot committet:

- Ist der Ring voll, wird zunächst mehrmals die Ausführung abgegeben, damit der Adapterthread Zeit hat, ihn zu leeren.
- Ist er weiterhin voll, verbleiben die restlichen Pakete bis zur nächsten Runde, und die Anzahl der gesendeten Pakete wird zurückgegeben.
- Pakete mit leerer Nutzlast gelten unmittelbar als verarbeitet.

Bei einem Fehler bleiben die bereits committeten führenden Pakete außerhalb des Batches. Der Aufrufer verwirft diese Einträge, damit Wiederholungsversuche keine Duplikate erzeugen.

### Steuerungsebene

`WinTunCtl` adressiert über die LUID der Schnittstelle; durch eine Umbenennung des Adapters werden Befehle nicht an eine andere Schnittstelle umgeleitet.

Beim Öffnen wird die Schnittstellenzeile wie folgt festgelegt:

- `DadTransmits = 0`; neue Adressen müssen nicht auf die Erkennung doppelter Adressen warten.
- Router Advertisements sowie die Managed-/Stateful-Konfiguration werden deaktiviert, damit das System keine Adressen einfügt, die der Tunnel später wieder löscht.
- `NlMtu` verwendet den konfigurierten Wert.

Die Adress- und Routen-Snapshots werden beim Öffnen aus dem Kernel befüllt, sodass auch das erneute Öffnen des Geräts idempotent bleibt:

- Ist eine hinzuzufügende Adresse bereits mit einem anderen Präfix vorhanden, wird die vorhandene Zeile gelesen und auf das neue Präfix aktualisiert.
- Das Löschen einer nicht vorhandenen Adresse gilt als erfolgreich.
- Routen werden über Schnittstelle, Zielpräfix und Next Hop adressiert; es werden nur On-Link-Zeilen mit `MIB_IPPROTO_NETMGMT` installiert und gelöscht.
- Beim Löschen von Routen werden nur Zielpräfixe übermittelt, die im Snapshot erfasst wurden. So werden keine Zeilen versehentlich gelöscht, die nach `open` von anderen Prozessen erstellt wurden.
- Vom System automatisch für Schnittstellenadressen erstellte Zeilen werden weder überschrieben noch gelöscht.
- Windows-Forwarding-Zeilen besitzen kein Feld für die bevorzugte Quelladresse; `pref_src` fließt daher nur in den Cache-Vergleich ein. Bei kollidierenden Zeilen wird die Metrik auf den angeforderten Wert zurückgeschrieben.

## Verwendung

Öffnen mit der Standardsuchreihenfolge:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL-Pfad angeben:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // LibLoad wird zurückgegeben, wenn der Pfad nicht existiert oder die Bibliothek nicht geladen werden kann.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Das Senden und Empfangen von Paketen erfolgt wie bei den anderen Backends:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Berechtigungen und Bereitstellung

Das Erstellen oder Öffnen von Wintun-Adaptern sowie das Konfigurieren von Schnittstellen und von Adressen/Routen über IP Helper erfordern Administratorrechte.

`wintun.dll` muss zusammen mit dem Programm bereitgestellt werden. Schlägt das Laden fehl, wird `Error::LibLoad` zurückgegeben; fehlt ein Einstiegspunkt, wird `Error::Symbol` zurückgegeben. Bei unzureichenden Berechtigungen wird der Win32-Status auf `TunError::PermissionDenied` abgebildet.

Das Crate erhöht seine Berechtigungen nicht selbst und deinstalliert auch keine Treiberpakete: Der Wintun-Treiber ist eine maschinenweit gemeinsam genutzte Ressource und wird von der für die Bereitstellung verantwortlichen Stelle verwaltet.

## API

### `itun_win::open`

Lädt Wintun über die Standardsuchreihenfolge, öffnet oder erstellt den Adapter, startet die Sitzung und gibt `(WinTunCtl, Vec<WinTunQueue>)` zurück. Ein Fehler wird zurückgegeben, wenn die Konfiguration ungültig ist, die Geometrie nicht in die Pool-Blöcke passt, die Bibliothek nicht geladen werden kann oder ein Win32-Aufruf fehlschlägt.

### `itun_win::open_with_dll`

Wie `open`, lädt die DLL jedoch aus einem expliziten Pfad; ist der Pfad nicht verwendbar, wird `LibLoad` zurückgegeben.

### `DLL_ENV`

Name der Umgebungsvariablen zum Überschreiben des DLL-Pfads; ihr Wert lautet `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementiert `TunQueue<Batch = PktBatch>`; `queue_idx` ist immer 0. Beim Empfang werden Pakete in Pool-Pakete kopiert, beim Senden werden sie nach der Segmentierung in den gemeinsam genutzten Ring geschrieben.

### `WinTunCtl`

Implementiert `TunCtl` und stellt `name`, `if_idx`, `mtu`, `set_mtu` sowie das Hinzufügen, Entfernen und Zurücklesen von Adressen und Routen bereit. Die MTU darf nicht höher als der Wert beim Öffnen sein; das Löschen einer inzwischen nicht mehr vorhandenen Adresse oder Route gilt als erfolgreich.

## Abhängigkeiten

- [itun_trait](https://crates.io/crates/itun_trait): Warteschlangen, Steuerungsebene und Adresstypen.
- [itun_pkt](https://crates.io/crates/itun_pkt): Pools, IPv6-Parsing und Segmentierung mit `wire_ready`.
- [hio](https://atomgit.com/net3/hio): IOCP-Wartepaket-Brücke, bereitgestellt durch das Feature `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): Laden von Wintun und Aufrufe von IP Helper.

## Benchmark-Details

${ ./bench/detail.md }

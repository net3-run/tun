# itun

Ein plattformübergreifendes IPv6-Virtual-NIC-Fassaden-Modul auf Basis von [hio](https://atomgit.com/net3/hio).

Abstrahiert die Kernel-Interface-Unterschiede von Linux, macOS und Windows für die Anwendungsschicht und stellt einen an Kerne gebundenen Sende-/Empfangs-Loop, einen Ein-Kern-Paketpool, eine Laufzeitsteuerung von Adressen und Routen sowie die Fähigkeit bereit, mehrere virtuelle Netze über eine einzelne virtuelle Netzwerkkarte abzubilden.

Die Implementierung von Netzwerk-, Tunnel- und Transportprotokolen erfordert nur die Abhängigkeit von dieser Crate – ein direktes Auswählen der Plattform-Backends ist nicht nötig.

## Leistungsbewertung

${ ./bench.md }

## Modulstruktur

- [itun_trait](https://crates.io/crates/itun_trait): IPv6-Gerätesteuerung, dynamische Adress-/Routing-Änderungen, asynchrone Verträge für `TunQueue` und `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): Null-initialisierter Ein-Kern-`PktPool` (Standard: 128 Byte Kopfreservierung und 32 Byte Fußreservierung), IPv6-Parsing- und -Filterung, RFC-1071-Prüfsummen und GRO/GSO-Engine.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` mit eigenständigen Queues pro Kern, `IFF_VNET_HDR` für TCP/UDP-GSO/GRO-Offloading, `AF_NETLINK`-Steuerung und `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` mit `recvmsg_x` / `sendmsg_x` für vektorbasierten Batch-Sende- und -Empfang sowie BSD-`ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun-Shared-Memory-Ring, an IOCP-Warte-Events für Pakete angeschlossen, mit IP-Helper-Konfiguration `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Deterministische bidirektionale Simulations-Netzwerkkarte ohne privilegierten Zugriff.
- [itun_mux](https://crates.io/crates/itun_mux): Prefix-Überschneidungs-Prüftabelle, minimale Steuerungsinkremente und Ein-Kern-Flow-Cache-Dispatcher (standardmäßig über das `mux`-Feature aktiviert).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Plattformübergreifende Berechtigerweiterung und Systemdienste, Hot-Upgrade-Überwachung für dynamische Bibliotheken und ausführbare Dateien sowie asynchrone Wiederaufbereitung älterer Versionen (über das `hot`-Feature aktiviert).

Die Plattform-Backends werden zur Kompilierzeit über die Aliase `PlatCtl`, `PlatQueue` und `open_plat` ausgewählt; weder der Paketpfad noch der Steuerpfad verwenden `dyn`-Dispatch.

## Beziehung zu hio

Runtime, Kanäle und Signalverarbeitung sind in [hio](https://atomgit.com/net3/hio) vereinheitlicht; die Blockzuweisung für Pakete in [hio_buf](https://crates.io/crates/hio_buf).

Diese Crate aktiviert die Features `chan` und `signal` von hio:

- `CtlHandle` nutzt den lock-freien MPMC-Kanal und die Einmal-Antwort-Einheit aus `hio::chan`, um Steuerbefehle von jedem Kern an den Geräte-Kern zu leiten.
- `stop::ctrl_c` verwendet die Einmal-Stopp-Beobachtung aus `hio::signal` und teilt sich denselben Latch mit dem Prozess-Signal-Backend.

Die jeweiligen Plattform-Backends aktivieren das `watch`-Feature und nutzen `hio::watch::wait_raw_fd`, um auf die Bereitschaft von TUN-Deskriptoren, Steuer-Sockets oder Wintun-Events zu warten, ohne idle zu pollen.

Anwendungsschicht-Code benötigt lediglich `itun` – ein direktes Auswählen oder Konfigurieren der hio-Plattform-Treiber ist nicht erforderlich.

## Ausführung

`run_pinned` erwartet `&TunCfg` sowie eine Closure, die ein virtuelles Netz nach Index erzeugt; `serve_local` erhält bereits geöffnete Queues, Steuerebene, Paketpool und ein virtuelles Netz.

### `serve_local`

Der aktuelle Thread besitzt eine Queue exklusiv; Senden und Empfangen sind in derselben Runde verzahnt – geeignet für Single-Core-Forwarding, Tests oder Szenarien, in denen der Aufrufende die Threads selbst verwaltet.

Der Steuerkanal wird auf demselben Kern parallel angetrieben, sodass lokal oder von anderen Kernen eingereichte Steuerbefehle den Steuerkern aufwecken, ohne zeitgesteuertes Polling.

### `run_pinned`

Ausführung nach `queue_cnt` an Kerne gebunden. Das virtuelle Netz jedes Kerns wird von der Closure nach Index erzeugt; die Closure wird zweimal aufgerufen: vor dem Öffnen des Geräts wird lediglich `Vnet::spec` gelesen, um untaugliche Geometrien abzulehnen, danach wird auf dem jeweiligen Kern die operative Instanz erzeugt. Der Konstruktor darf keine exklusiven Ressourcen binden, da die Probe-Instanz sofort verworfen wird.

Verhältnis von Queue-Anzahl zu Kernanzahl:

- Weicht die vom Backend zurückgegebene Queue-Anzahl von der Kernanzahl ab, hat jeder Kern eine exklusive Queue und steuert das Gerät direkt.
- Stellt das Backend nur eine Queue bereit (`utun`, Wintun), hält Kern 0 das Gerät und verteilt Pakete per Flow-Hash an die übrigen Kerne.
- Weicht die Queue-Anzahl sowohl von der Kernanzahl als auch von 1 ab (0 oder mehr als eine, aber nicht gleich der Kernzahl), gilt das als nicht vom Backend unterstützt, und es wird ein Fehler zurückgegeben, statt die restlichen Queues auf mehrere Kerne aufzuteilen.

Der Routing-Key für die Verteilung ist ein unidirektionaler 5-Tupel-Hash; die beiden Richtungen derselben Verbindung landen auf unterschiedlichen Kernen, daher muss der Zustand pro Stream nach Richtung getrennt verwaltet werden.

Bei vollem Kanal in der Verteilkette wird wie bei einer Netzwerkkarten-Verlustlage behandelt – der Steuerkern blockiert nicht. Upstream-Antworten belegen pro Batch maximal ca. `64 - 64/(Kernanzahl+1)`, um den eigenen Ausgang des jeweiligen Kerns freizuhalten.

Die Ausgänge von Direkt-, Verteilungs-Owner- und Arbeitskernen werden parallel zu Empfang/Downstream gepollt: Solange `poll_tun_tx` über längere Zeit `Pending` ist, kann weiterhin empfangen und auf Stopps reagiert werden; er muss abbrechbar sein. Nach `Ok(0)` wird erst beim nächsten Empfang, Upstream- oder Downstream-Ereignis erneut gepollt.

### Geometrie-Validierung

Die Geometrie der Empfangspuffer wird durch `TunCfg` festgelegt; `Vnet::spec` darf nur geringere Werte verlangen. Übersteigt die Kopfreservierung, Fußreservierung oder MTU die Konfiguration, lehnt `run_pinned` das Netz vor dem Öffnen des Geräts ab – es werden keine schmaleren Blöcke übergeben als vereinbart.

`serve_local` hat keinen Zugriff auf `TunCfg`; dieser Vergleich liegt in der Verantwortung des Aufrufenden.

### Stopp und Fehler

Beendet sich ein Kern (Fehler oder Stop), wird das Stoppereignis an alle übrigen Kerne gesendet; das Verhalten ist bei Direkt- und Verteilkonfiguration identisch.

Nach dem Abschluss aller Kerne wird der Fehler des Kerns mit dem kleinsten Index zurückgegeben, nicht der zeitlich früheste; `Closed` dient nur als Fallback – bei Vorliegen eines tatsächlichen Fehlers wird dieser zurückgegeben.

`run_pinned` verfügt selbst über keinen Stopp-Parameter; die Stop-Quelle wird nie abgeschlossen und das Verfahren endet daher ausschließlich mit einem Fehler. Für einen sauberen Stopp wird `run_pinned_with_stop` verwendet; nach Abschluss laufen alle Kerne den regulären `on_detach`-Pfad und geben `Ok(())` zurück.

## Sauberer Stopp

`run_pinned_with_stop` erwartet eine Stopp-Factory. Die Factory wird pro Kern einmal aufgerufen; sobald **irgendein** Future abgeschlossen ist, sendet der Runner das Stoppereignis an alle übrigen Kerne. Die gespeicherte Erlaubnis von `Notify::notify_one` reicht aus, um das „noch nicht gepollt"-Fenster abzudecken; `notify_waiters` würde das Ereignis ohne Wartende verlieren.

`itun::stop::ctrl_c` wird beim ersten Ctrl+C abgeschlossen und reagiert unter Unix zusätzlich auf `SIGTERM`. Es muss innerhalb der hio-Runtime zum ersten Mal gepollt werden, um aktiviert zu sein; Backend ohne Signalunterstützung lassen das Future dauerhaft hängen, sodass das Gerät weiterläuft, anstatt fehlende Signalfunktionen in einen stillen Stopp zu verwandeln.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // Die Factory wird pro Kern einmal aufgerufen; wird irgendein Future abgeschlossen, werden alle Kerne gestoppt.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Die Steuerebene existiert ausschließlich auf dem Kern mit dem Steuergriff. Dieser Kern verarbeitet Befehle, bis `on_detach` der übrigen Kerne abgeschlossen ist; das Warten auf die Portschließung ist auf 5 Sekunden begrenzt, damit jeder Kern in `detach` Adressen und Routen bereinigen kann. Die Rückkehr des Aufrufs hängt jedoch weiterhin davon ab, ob die Futures aller Kerne abgeschlossen sind; wird ein Netz selbst nicht beendet, erfolgt kein erzwungener Abbruch.

`serve_local` akzeptiert ebenso ein `stop`-Future. Ein vollständiges Beispiel für einen lokalen Simulationsstopp findet sich in `examples/ctrl_c.rs`.

Wird im Render-Loop gepollt statt auf ein Future gewartet, nutzt man den `CtrlC`-Latch aus [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Aktiviert Ctrl+C und Unix SIGTERM innerhalb der hio-Runtime.
  if !sig.watch_shutdown() {
    // Der aktuelle Thread befindet sich nicht in der hio-Runtime; Signale sind nicht aktiviert.
    return;
  }
  loop {
    // Rendert eine Frame; pro Frame wird lediglich ein atomares Lesen ausgeführt, es wird kein Future erzeugt.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` und `hio_ctrl_c` teilen sich dasselbe Signal-Backend. Solange weder `watch` noch `watch_shutdown` aufgerufen werden, installiert das Halten des Latches selbst keinen Prozess-Handler und erzeugt keine globalen Nebenwirkungen.

## Dynamische Steuerung

Jeder Einstiegspunkt übergibt das virtuelle Netz einen klonbaren `CtlHandle`. Abhängige Aufgaben können während des Gerätebetriebs virtuelle IPv6-Adressen und Routen hinzufügen oder entfernen sowie die MTU anpassen.

Der Griff reicht eine Anweisung ein und wartet auf die Anwendung durch den Steuerkern: durchgehend lock-frei, die Anweisung wird verschoben statt kopiert, die Queue wird nur bei Erweiterung allokiert.

- Ein für eine bereits beendete Ausführung erstellter Griff gibt sofort `Closed` zurück.
- Ein Griff, der erstellt wird, bevor ein Runner den Steuerungsdienst hält, wartet auf die nächste Ausführung, da erst dann ein Steuerkern existiert und Anweisungen verarbeitet.
- Der Steuerungsdienst schließt am Ende der Ausführung die aktuelle Generation und öffnet eine leere neue Generation, sodass verspätete Einsendungen im Race `Closed` erhalten und nicht auf eine Antwort warten.

## Verwendungsdemo

### Eigenes virtuelles Netz mit dynamischer Steuerung

Implementieren Sie `Vnet`, um IPv6-Pakete vom Kernel zu verarbeiten, und verwenden Sie `CtlSink`, um Adressen und Routen zur Laufzeit hinzuzufügen, zu entfernen oder die MTU anzupassen:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // Schreibt die initialen virtuellen IPv6-Adressen beim Mounten.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Fügt im reservierten Fußbereich In-Place-Verpackungs-Flags hinzu, ohne die Nutzdaten zu verschieben.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Fügt beim ersten Paket Adressen und Routen hinzu und passt die MTU an – nachfolgende Batches wiederholen die Systemaufrufe nicht.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

Ein vollständig lauffähiges Beispiel befindet sich in `examples/echo_mock.rs`.

### Lokale Ausführung

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` liegt in `itun::mock` und wird nicht an der Crate-Wurzel neu exportiert; `CtlServer`, `serve_local` und `run_pinned_with_stop` werden dagegen direkt von der `itun`-Wurzel importiert.

### Mehrere virtuelle Netze über eine gemeinsame Netzwerkkarte verteilen

Das standardmäßig aktivierte `mux`-Modul validiert Prefix-Überschneidungen über die `ClaimTable` und sendet minimale Steuerungsinkremente; die `MuxRouter` verteilt per Flow-Cache an das zugehörige virtuelle Netz:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // Der dritte Parameter ist die MTU des Geräts selbst: Wird das letzte Netz mit deklarierter MTU abgetrennt, wird diese verwendet, um die MTU wiederherzustellen.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

Ein vollständiges Beispiel findet sich in `examples/mux_demo.rs`.

## Schnittstellen

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

Steuert auf dem aktuellen Kern eine Queue und ein virtuelles Netz. Zuerst wird validiert, dass `Vnet::spec` von den Poolblöcken abgedeckt werden kann, dann wird das Netz gemountet, Senden und Empfangen werden verzahnt; nach Stopp oder Fehler wird `on_detach` ausgeführt. Loop-Fehler werden vorrangig gemeldet, andernfalls der Aushangfehler.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

Ausführung nach `queue_cnt` an Kerne gebunden, ein virtuelles Netz pro Kern. `Placement` wählt die CPU, standardmäßig mit Vorzug für physische Leistungskerne. Ohne Stoppquelle wird nur bei Gerätefehler oder Abschluss eines Verteilungs-Arbeitkerns zurückgekehrt.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

Wie `run_pinned`, wobei jeder Kern zusätzlich ein Stopp-Future erhält; wird eines davon abgeschlossen, wird der Stopp an alle Kerne gesendet und es wird mit `Ok(())` beendet. Kernanzahl, Topologie und Geometrie werden vor dem Öffnen des Geräts geprüft.

### `CtlServer::new`

Kapselt einen geöffneten synchronen Geräte-Steuergriff. Pro Geräte-Kern sollte nur eine Dienstinstanz existieren.

### `CtlServer::handle`

Erstellt einen `CtlHandle`, der auf die aktuelle Steuerungs-Generation zeigt. Nach Beendigung der Ausführung geben durch diesen Griff eingesandte Anweisungen `Closed` zurück; vor der Ausführung erstellte Griffe warten auf die nächste Ausführung.

### `CtlServer::ctl`

Hält den vom Dienst gehaltenen synchronen Gerätegriff; dient der Konfiguration vor der Ausführung oder dem Auslesen danach.

### `CtlHandle`

Implementiert `CtlSink` mit `'static + Send + Sync + Clone`. `submit` reicht ein `CtlCmd` in die lock-freie Queue ein und wird nach Anwendung auf dem Steuerkern abgeschlossen; Komfortmethoden für Adressen, Routen und MTU werden von `CtlSink` bereitgestellt.

### `stop::ctrl_c`

Wartet auf das erste Ctrl+C, unter Unix zusätzlich auf `SIGTERM`. Wird als Factory für `run_pinned_with_stop` oder als Stopp-Future für `serve_local` verwendet. Ohne verfügbares Signal-Backend hängt es dauerhaft.

### `open_plat`

Öffnet das Gerät für die Zielplattform und gibt `(PlatCtl, Vec<PlatQueue>)` zurück. Linux hebt die Schnittstelle an; macOS öffnet zuerst die Queues und leitet daraus die Steuerebene ab; Windows öffnet oder erstellt einen Wintun-Adapter und eine Session.

### `PlatCtl` / `PlatQueue`

Zur Kompilierzeit ausgewählte Plattform-Steuergriff- und Queue-Typen: Linux verwendet `LinuxTunCtl` / `LinuxTunQueue`, macOS `MacTunCtl` / `MacTunQueue`, Windows `WinTunCtl` / `WinTunQueue`. Sie implementieren jeweils `TunCtl` bzw. `TunQueue<Batch = PktBatch>`.

### `Error`

Fassade-Ebene-Fehler: `Tun(TunError)` leitet Vertragsverletzungen weiter, `Io(std::io::Error)` leitet Betriebssystemfehler der Runtime oder des Geräts weiter.

### `Result`

`Result<T>` ist ein Alias für `std::result::Result<T, Error>` und wird von `serve_local`, `run_pinned` und `run_pinned_with_stop` verwendet.

## Optionale Features

- `mux` (Standard): exportiert `itun_mux` als `itun::mux` neu, um mehrere virtuelle Netze über eine einzelne Netzwerkkarte abzubilden.
- `mock`: exportiert `itun_mock` als `itun::mock` neu und stellt ein nicht privilegiertes Testgerät bereit. `MockTunPair` kann ausschließlich hieraus importiert werden.
- `hot`: exportiert `elev` unverändert; exportiert `hotup` als `itun::hot` und `hotup::abi` als `itun::abi`, für Berechtigerweiterung, Systemdienste, Hot-Upgrade dynamischer Bibliotheken und ausführbarer Dateien.
- `full`: aktiviert `mux`, `hot` und `mock` gleichzeitig.

## Leistungsbewertung im Detail

${ ./bench/detail.md }

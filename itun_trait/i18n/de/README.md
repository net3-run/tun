# itun_trait

Vertragslage für Daten- und Kontrolle der reinen IPv6-Virtual Interface.

Plattform-Backends, Paketverarbeitungs-Engines und die darüberliegenden virtuellen Netze hängen ausschließlich an den hier definierten Typen und Traits – jede Schicht muss daher nur einmal implementiert werden, ohne wissen zu müssen, ob darunter Linux TUN, macOS `utun`, Wintun oder ein In-Memory-Simulationsgerät liegt.

Dieses Crate hält weder Geräte, Puffer noch Runtimes und legt nicht fest, wie virtuelle Netze ihre Peers ansprechen.

Alle asynchronen Methoden liefern nackte `impl Future` mit expliziter `use<..>`-Captur-Liste – ohne `dyn`, geboxte Futures oder `Send`-Beschränkungen: Die Runtime pinnt Cores an Threads, sodass ein Future `!Send`-Lehnberechtigungen über seine gesamte Lebensdauer halten darf.

## Kernfunktionen

### Zero-Copy-Pakete und Batches

`TunPkt` hält vor und nach der Nutzlast je einen schreibbaren Bereich vor: Kapselungs-Header, AEAD-Nonce und Authentifizierungstags werden an Ort und Stelle gelesen und geschrieben, die Nutzlastbytes werden nicht verschoben.

`TunBatch` trägt Pakete in Ankunftsreihenfolge und recycelt den zugrunde liegenden Vektor; der Sendepfad ruft direkt `alloc_one` auf, um aus dem Pool des Batches zu allozieren, ohne den Pool selbst zu berühren.

### Asynchrone Warteschlangen

`TunQueue` bietet batchweises Senden und Empfangen. Der Empfang hängt an der vom Aufrufer übergebenen Batch an und gibt die Anzahl der neu hinzugefügten Einträge zurück; `Ok(0)` bedeutet, dass derzeit keine Pakete vorliegen. Das Abbrechen des Empfangs-Futures muss die Batch unverändert lassen, weil die Runtime sie mit dem Shutdown-Signal um die Wette rennt.

Das Senden gibt die Anzahl tatsächlich vom Gerät verarbeiteter führender Einträge zurück; die restlichen bleiben für die nächste Runde. Backends können Pakete desselben Flusses zusammenfassen, daher kann diese Anzahl kleiner sein als die übergebene Paketanzahl. Ein fehlgeschlagenes Senden kann bereits teilweise verarbeitet worden sein – der Aufrufer darf nur die gesamte Batch verwerfen, nicht erneut versuchen, um doppelte Aufnahme zu vermeiden.

### Kontrollebene

`TunCtl` ist ein synchroner Handle auf dem Geräte-Kern, `CtlSink` ein asynchroner Submissions-Port, den jeder Kern halten kann, und `CtlCmd` der gemeinsame Befehlssatz beider: Adressen hinzufügen/entfernen, Routen hinzufügen/entfernen, Volltabellen-Synchronisation und MTU-Anpassung.

- Eine Adresse behält nur eine Präfixlänge; das Entfernen wirkt nach Adressidentität – ein bereits nicht vorhandener Eintrag gilt als Erfolg.
- Ein verwaltetes Zielprefix behält nur eine Route; das Entfernen wirkt nach Identität – ein bereits nicht vorhandener Eintrag gilt ebenfalls als Erfolg.
- Vom System selbst angelegte Einträge werden durch Snapshot-geleitete Lösche nicht entfernt; normales Hinzufügen und Entfernen überschreibt Systemeinträge ebenfalls nicht.
- `sync_addr_li` und `sync_route_li` sind Geräte-Abgleiche: Sie vergleichen nach Adresse oder Zielprefix und senden nur die Differenz. Kommt dieselbe Adresse mehrfach vor, gewinnt die letzte Schreibweise; ein Präfixwechsel ist ein Entfernen plus ein Hinzufügen.
- Beim Routenvergleich werden beide Seiten durch `norm_route` geführt. Die Standardimplementierung maskiert das Zielprefix auf die Netzwerkadresse und faltet einen nicht angegebenen Preferred Source auf `None`; Linux faltet zusätzlich die Metrik `0` auf die Kernel-Standardpriorität `1024`, sodass `metric: 0` auf Linux die Standardpriorität bedeutet, keine Wildcard. Die Implementierung muss idempotent sein, und `add_route`, `del_route`, `route_li` müssen dieselbe Normalform verwenden.

### Kontrollebene-Snapshot

`CtlCache` speichert die installierten Adressen und Routen eines Geräts, sodass `TunCtl::addr_li` und `TunCtl::route_li` nicht jedes Mal den Kernel abfragen müssen.

Es pflegt nur den Snapshot und die Identitätsregeln; Systemaufrufe, errno-Idempotenz und die Normalisierungsform je Plattform bleiben in den Backends:

- Eine Adresse behält nur eine Präfixlänge; das Entfernen wirkt nach Adressidentität und löscht alle Präfixformen dieser Adresse.
- Standardmäßig behält ein Zielprefix nur eine Route; verwaltete Routen unter Linux werden nach Zielprefix plus Metrik unterschieden, während macOS, Windows und Simulationsgeräte nach Zielprefix entdoppeln.
- Beim Überdecken der gesamten Kernele-Tabelle werden nur exakte Duplikate entfernt, daher bleiben in der Kernel-Tabelle mehrere Routen mit gleichem Ziel und unterschiedlichen Metriken sichtbar, bis das Backend die alten Einträge löscht.
- Nach dem Entfernen einer Adresse wird bei Routen, die sie festpinnen, nur der Preferred Source geleert; der Eintrag selbst bleibt erhalten.

### Lebenszyklus des virtuellen Netzes

`Vnet` definiert vier Phasen: Anbinden, Empfang, Sendepolling und Lösen. Der Kontroll-Handle wird pro Aufruf übergeben, nicht im Netz gespeichert – das Netz kann daher keine Handles über die Lebensdauer des Geräts hinaus halten.

Von `VnetSpec` deklarierte Header-Reserve, Footer-Reserve und MTU dürfen nur kleiner oder gleich den `TunCfg`-Konfigurationswerten sein. Die Geometrie des Empfangspuffers wird vom Gerät bestimmt; `run_pinned` lehnt breitere Deklarationen ab, bevor das Gerät geöffnet wird. `serve_local` hat keinen `TunCfg` zum Vergleich – dafür ist der Aufrufer verantwortlich.

### Paketbeschreibung und Adresstypen

`PktMeta` ist auf maximal 16 Bytes fixiert und trägt Flow-Hash, `NetId`, GSO-Segmentgröße, Prüfsummenposition und -status. GSO-Pakete haben drei Zustände: keine Offload mit vollständiger Prüfsumme, keine Offload aber Prüfsumme ausstehend, mit Segmentierungs-Offload. Bei Offload wird der Prüfsummen-Slot aus dem Offload-Typ abgeleitet; `needs_csum` ist dann keine Autorität mehr.

`Ipv6Cidr` behält die Host-Bits aus der Konstruktion, da Adressdeklarationen unverändert an den Kernel gehen; nur `network` und `Ipv6Route::masked` behandeln das gemaschte Netzwerk als Identität. `is_claimable` prüft nur die Adresse und lehnt Linklocal, Multicast, Loopback und nicht spezifizierte Adressen ab; die Präfixlänge ist Sache des Aufrufers, Backends geben für diese Deklarationen einheitlich `NotSupported` zurück.

`pref_src` von `Ipv6Route` wirkt auf Linux und macOS; die Forwarding-Einträge unter Windows haben dieses Feld nicht und nehmen nur am Cache-Delta teil. `metric` wirkt auf Linux und Windows; macOS-Routingnachrichten haben dieses Feld nicht und nehmen ebenfalls nur am Cache-Delta teil.

Die Standardwerte von `TunCfg` erlauben direkt die Eröffnung einer Ein-Queue-IPv6-Karte: MTU 1500, Header-Reserve 128 Bytes, Footer-Reserve 32 Bytes, Filterung von Linklocal- und Multicast-Rauschen, `vnet_hdr` aktiviert. Der Name ist auf maximal 15 Bytes aus Buchstaben, Ziffern, `_`, `-`, `.` beschränkt und darf nicht mit Punkt oder Leerzeichen enden.

## Minimale Implementierung

Implementiere ein Netz, das nur die Empfangsbatch leert, und deklariere beim Anbinden eine Adresse:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Beim Anbinden die virtuelle IPv6-Adresse schreiben; bei Fehlschlag beendet das die laufende Session.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Die Batch wird wiederverwendet; wenn das Netz Pakete behalten will, muss es sie selbst kopieren.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Keine Pakete zum Senden – gibt 0 zurück; der Sendepfad wartet auf das nächste Geräteereignis zum Pollen.
    Ok(0)
  }
}
```

## Schnittstellen

### `Vnet`

Der einzige Einstiegspunkt des Netzwerk-Lebenszyklus. `on_attach` und `on_detach` sind standardmäßig erfolgreich; `on_tun_rx` und `poll_tun_tx` müssen implementiert werden. Die Runtime pollt Empfang und `poll_tun_tx` parallel – wenn der Empfang zuerst fertig wird, wird der Sendefuture verworfen. Das Netz kann Pakete daher vorab in die Batch legen, aber jedes darin befindliche Paket muss einzeln sendbar sein.

### `VnetSpec`

Deklariert die vom Netz benötigte Header-Reserve, Footer-Reserve und maximale Paketlänge. Die Standardwerte entsprechen `TunCfg`.

### `TunQueue`

Geräte-Warteschlange. `recv_batch` darf nur in der Warte-Phase auf Pakete abgebrochen werden; `send_batch` garantiert keine Abbruch-Sicherheit und wird nur beim Abreißen des Geräts verworfen.

### `TunCtl`

Synchroner Kontroll-Handle. `apply_cmd` leitet `CtlCmd` auf konkrete Methoden weiter; `sync_addr_li` und `sync_route_li` liefern die minimale Deltasynchronisierung; `norm_route` definiert die Form, in der das Gerät Routen speichert.

### `CtlSink`

Asynchroner Kontroll-Submissions-Port. `submit` überreicht einen Befehl und ist fertig, wenn das Gerät ihn angewendet hat; die übrigen Methoden sind Kurzformen der gleichnamigen `TunCtl`-Operationen. Eine Volltabellen-Synchronisation gleicht ebenfalls das gesamte Gerät ab – bei mehreren Netzen auf einem Gerät sollten Änderungen einzeln hinzugefügt oder entfernt werden.

### `CtlCache`

Gemeinsamer Adress- und Routen-Snapshot für Backends. `addr_li` / `route_li` liefern sortierte, deduplizierte schreibgeschützte Listen; `replace_addr_li` / `replace_route_li` überdecken per Kernel-Volltabelle; `record_addr` / `forget_addr` pflegen nach Adressidentität ein Präfix, `addr` nimmt die erste Form dieser Adresse, `contains_addr` prüft, ob die exakte Form vorhanden ist; `record_route` / `forget_route` pflegen nach Zielprefix eine Route, `record_route_at` / `forget_route_at` dienen Linux zum Pflegen nach Zielprefix plus Metrik; `route_other_metric` sucht alte Einträge mit gleichem Ziel aber anderer Metrik; `clear_pref_src` leert den Preferred Source von festgenagelten Routen nach Adressentfernung. Systemaufrufe und errno-Handling liegen außerhalb dieses Typs.

### `CtlCmd`

Kontroll-Befehl-Enum: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

In-place-Bearbeitung von Kopf und Fuß eines einzelnen Pakets. Jeder Vorgang schlägt entweder fehl oder das Paket bleibt unverändert: bei ungenügender Reserve wird `false` oder `None` zurückgegeben, die Nutzlast wird nie gekürzt.

### `TunBatch`

Ordnungsgemäßer Batch-Container: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` entfernt die vom Gerät bereits empfangenen führenden Pakete.

### `TunCfg`

Geräte-Konfiguration. `validate` prüft vor dem Öffnen die Mindest-MTU, dass die Queue-Zahl ungleich Null ist und die Gültigkeit des Schnittstellennamens; Plattformen können Werte, die dieser Typ akzeptiert, trotzdem ablehnen – das meldet das jeweilige Backend.

### `Ipv6Cidr`

Adresse plus Präfixlänge. `FromStr`-Support: eine nackte Adresse wird als `/128` geparst, `addr/prefix` als das entsprechende Präfix; Präfix über 128 liefert `InvalidCidr`. `is_claimable` prüft, ob die Adresse deklariert werden kann.

### `Ipv6Route`

Zielprefix, Preferred Source und Metrik. `masked` maskiert das Ziel auf die Netzwerkadresse und faltet einen nicht angegebenen Preferred Source auf `None`.

### `NetId`

Virtuelle-Netz-Identifikator, der mit dem Paket in `PktMeta` gelangt und dem Dispatcher erlaubt, Netze zu unterscheiden, ohne die Nutzlast erneut zu parsen.

### `TunError`

Vereinheitlichter Fehler des Vertrags. Backends mappen OS-Fehler auf semantische Varianten wie `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; nicht zuordenbare Fehler bleiben als `Io`.

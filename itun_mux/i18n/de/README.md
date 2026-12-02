# itun_mux

Ermöglicht mehreren unabhängigen virtuellen Netzen die gemeinsame Nutzung desselben TUN-Geräts.

Die Kontrollebene belegt zunächst, dass sich die Adress- und Routing-Präfixe der einzelnen Netze nicht überschneiden, und komprimiert jede Änderung auf ein minimales Inkrement; die DatenEbene teilt den Verkehr anhand der längsten Präfix-Übereinstimmung der Zieladresse auf und nutzt einen begrenzten Flow-Cache, um validierte Flussrichtungen an das jeweilige Netz zu binden.

Geeignet für Szenarien, in denen mehrere Overlay-Netze auf demselben Host betrieben werden und sämtlicher Traffic eine einzige virtuelle Netzwerkschnittstelle sowie einen an Kerne gebundenen Sende-/Empfangszyklus teilen soll.

## Leistungsbewertung

${ ./bench.md }

## Kernfunktionalitäten

### Exklusive Deklarationen

`MuxClaim` beschreibt die lokalen Adressen, Routen und MTU, die ein Netz beanspruchen soll. Beide Seitenlisten werden als Mengen behandelt: sortieren, deduplizieren und dann vergleichen – die vom Aufrufer gegebene Reihenfolge beeinflusst das Inkrement nicht.

Innerhalb derselben Deklaration wird pro Adresse nur das breiteste Präfix beibehalten, pro Ziel-Präfix nur die niedrigste Metrik; dies entspricht den Einträgen, die der Kernel letztlich aufbewahrt.

`ClaimTable::upsert` führt zunächst alle Validierungen durch und übergibt anschließend in einem einzigen Schritt:

- Adressen müssen deklarierbar sein; linklokale, Multicast-, Loopback- und unbestimmte Adressen geben `NotSupported` zurück.
- Die primäre Quelladresse der Route muss zur Adresse dieses Netzes gehören, andernfalls wird `Conflict` zurückgegeben. Der Kernel löst den primären Quell einer Route auf, wenn die Adresse verschwindet; wenn ein anderes Netz diese Adresse entfernt, bleibt diese Deklaration dauerhaft vor dem Gerät, und kein nachfolgendes Inkrement kann dies wiederherstellen.
- Neue Deklarationen dürfen keine Adress- oder Routing-Präfixe mit denen der übrigen Netze überschneiden, andernfalls wird `Conflict` zurückgegeben; abgewiesene Deklarationen werden nicht teilweise übernommen.

Ändert eine Adresse ihr Präfix, werden auch die Routen, die daran gebunden sind, neu geschrieben, sodass der primäre Quell nach dem erneuten Anbringen der Adresse wiederhergestellt wird; wird die Adresse dauerhaft entfernt, werden die Routen dieses Netzes, die an sie gebunden sind, ihres primären Quells beraubt.

### Minimale Inkremente und Fehlerbehebung

`MuxDelta` enthält nur tatsächlich veränderte Einträge: Hinzufügen/Entfernen von Adressen, Hinzufügen/Entfernen von Routen, die neue minimale MTU oder ein Flag, dass „das letzte Netz mit MTU-Deklaration verlassen hat".

`ClaimTable::sync_ctl` spiegelt das Inkrement auf den synchronen Geräte-Handle wider; der dritte Parameter ist die MTU beim Öffnen des Geräts – sie wird zur Wiederherstellung verwendet, wenn das letzte Netz mit MTU-Deklaration verlassen hat.

- Vor der Wiedergabe wird überprüft, ob das Inkrement noch der aktuellen Tabelle entspricht, einschließlich der geteilten MTU. Wurde in der Zwischenzeit durch neue Deklarationen ein neues Inkrement erzeugt, gibt das alte Inkrement `Superseded` zurück und versetzt das Gerät nicht in einen veralteten Zustand zurück.
- Adressen und Routen werden zuerst übernommen, die MTU zuletzt angewendet; lehnt das Gerät eine MTU ab, blockiert dies nicht gleichzeitig Adressen und Routen desselben Inkrements.
- Entfernungen erfolgen vor Hinzufügungen, damit Adressen nicht kurzzeitig doppelt erscheinen; bereits auf dem Gerät vorhandene Einträge werden übersprungen, daher ist die Wiedergabe desselben Inkrements idempotent.
- Das Entfernen einer Adresse löscht den primären Quell der daran gebundenen Routen; daher wird der Routensnapshot nach der Adressphase gelesen, damit anschließende Hinzufügungen die betreffende Zeile neu schreiben können.

Fehlschlägt ein beliebiger Schritt, wird die Tabelle als zu reparierend markiert. Die nächste Deklarationsänderung meldet anschließend alle aktuellen Einträge neu und ergänzt die unvollendeten Entfernungen des fehlgeschlagenen Inkrements; andernfalls bleiben Adressen oder Routen bereits entfernter Netze dauerhaft auf dem Gerät.

`ClaimTable::submit` übergibt über den asynchronen `CtlSink` und nutzt dieselben Frische-Validierung und Fehlerbuchführung. `MuxDelta::submit` ist der rohe Übergabepunkt ohne Tabelle: Es kann weder den Gerätesnapshot vergleichen noch prüfen, ob das Inkrement noch aktuell ist, und eignet sich nur für Stellen, an denen kein `ClaimTable` verfügbar ist.

### Lockfreier Traffic-Splitting

`MuxRouter` legt Hash-Buckets nach Präfixlänge an und fragt vom längsten zum kürzesten Präfix ab; die Quelladresse eines Flusses muss, falls sie nicht im Ziel-Präfix liegt, zusätzlich zum erkannten Netz gehören.

Weder der Sendepfad noch der Empfangspfad verwenden Sperren, berühren atomare Variablen oder führen paketweise Heap-Allokationen aus; es gibt auch keine Zwischenpuffer-Batches:

- `dispatch_rx` wählt das Netz anhand der Zieladresse, validiert die Zugehörigkeit der Quelladresse, schreibt in `PktMeta::net_id` und übergibt anschließend in der ursprünglichen Reihenfolge an den Callback.
- `collect_tx` validiert lediglich, dass die Zieladresse zum sendenden Netz gehört. Virtuelle Netze sind Code innerhalb desselben Prozesses, der den Geräte-Handle hält – Quelladresse-Vergiftung ist keine Grenze, die auf dieser Ebene verteidigt werden kann; die Prüfung nur der Zieladresse erlaubt Netzen auch die legitime Verwendung linklokaler Quelladressen.

`FlowCache` verwendet das Adresspaar aus `itun_pkt::FlowKey` als Schlüssel, wählt über `addr_hash` die Gruppe und nutzt 4-Way-Set-Associativity mit fester Obergrenze `FLOW_CACHE_LIMIT` (4096 Einträge); Einträge verfallen nach `FLOW_TTL_SEC` (180 Sekunden) Nichtbenutzung. Die Typen werden von `itun_pkt` definiert; `itun_mux` exportiert den gleichnamigen Typ nicht mehr. Das Leeren der gesamten Tabelle erfolgt über eine Generationszahl in konstanter Zeit, ohne den Heap zu berühren.

Hot-Updates ohne Änderung der Präfixliste (z. B. nur MTU-Anpassung) erhalten den Flow-Cache; jede Präfixänderung leert den Cache, da ein im Cache gespeichertes Netz die daran gebundene Zieladresse möglicherweise nicht mehr besitzt.

### Fassade

`Mux` hält sowohl `ClaimTable` als auch `MuxRouter`. Eine Deklarationsänderung aktualisiert zugleich Kontrolltabelle, Routing-Präfixe und Inkrement, damit nicht nur die Tabelle aktualisiert wird, die Routen aber vergessen bleiben und Traffic weiter an entfernte Netze geleitet würde.

Beide Objekte bleiben auch einzeln verwendbar: Wenn Kontroll- und DatenEbene von verschiedenen Kernen aus gesteuert werden müssen, kann `ClaimTable` einfach mit `MuxRouter` kombiniert werden.

## Verwendung

Der folgende Ablauf entspricht `examples/claim_router.rs`: Zwei sich nicht überschneidende Präfixe deklarieren, prüfen, dass konfligierende Deklarationen abgelehnt werden, und danach Pakete anhand des Zielpräfixes dem jeweiligen Netz zuweisen.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Konstruktion eines IPv6/UDP-Pakets; das Routing liest nur die Adressen und validiert keine Transportschicht-Prüfsummen.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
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

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} Adressen +{} Routen; net_b +{} Adressen +{} Routen; gültige MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Eine Adresse oder Route kann nur zu einem Netz gehören; überschneidende Deklarationen werden vor der Übernahme abgewiesen.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Route zu {net:?}, Nutzlast {} Bytes", pkt.payload().len());
  });
  Ok(())
}
```

Bei der Übernahme des Inkrements auf das Gerät wird der synchrone Handle verwendet:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Der dritte Parameter ist die MTU beim Öffnen des Geräts; sie dient zur Wiederherstellung, wenn die letzte MTU-Deklaration entfernt wird.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Schnittstellen

### `ClaimTable::upsert`

Ersetzt die vollständige Deklaration eines Netzes und gibt das minimale Inkrement zurück. Bei Validierungsfehlern bleiben Tabelle und Gerät unverändert.

### `ClaimTable::add_addr` / `del_addr`

Fügt eine Adresse zur bestehenden Deklaration hinzu oder entfernt sie und gibt das Inkrement zurück. Ist die Adresse bereits in der Deklaration oder nicht mehr vorhanden, wird ein leeres Inkrement zurückgegeben, ohne dass ein Systemaufruf ausgelöst wird.

### `ClaimTable::add_route` / `del_route`

Fügt eine Route zur bestehenden Deklaration hinzu oder entfernt sie und gibt das Inkrement zurück. Die Route wird zunächst an die Netz-Adresse normalisiert, bevor sie in den Vergleich einfließt.

### `ClaimTable::remove`

Entfernt ein Netz und gibt alle von ihm freigegebenen Adressen und Routen zurück.

### `ClaimTable::claim` / `effective_mtu`

Liest die aktuelle Deklaration eines Netzes sowie die minimale MTU aller angehängten Netze.

### `ClaimTable::sync_ctl`

Spiegelt das Inkrement auf `TunCtl` wider. Zuerst wird die Frische geprüft, bei Fehler wird der Reparaturbedarf protokolliert; die MTU wird zuletzt angewendet.

### `ClaimTable::submit`

Übergibt das Inkrement asynchron über `CtlSink`; Validierung und Fehlerbuchführung entsprechen `sync_ctl`.

### `MuxDelta::is_empty`

Prüft, ob das Inkrement keine Geräteoperationen enthält.

### `MuxDelta::submit`

Übergibt das Inkrement direkt, wenn kein `ClaimTable` verfügbar ist: zuerst Entfernungen, dann Hinzufügungen, zuletzt MTU. Frische kann nicht validiert werden; wiederholte Übermittlungen konvergieren nur über die Idempotenz der Geräteoperationen.

### `MuxRouter::upsert`

Installiert oder ersetzt die Ziel-Präfixe eines Netzes. Die Präfixliste wird nach Normalisierung verglichen; nur bei einer Listenänderung werden die Buckets neu aufgebaut und der Flow-Cache geleert.

### `MuxRouter::remove`

Entfernt ein Netz und leert die daran gebundenen Flows.

### `MuxRouter::dispatch_rx`

Löst über längste Präfix-Übereinstimmung der Zieladresse auf, validiert die Quelladresse, schreibt `net_id` und übergibt an den Callback. Pakete ohne Treffer oder mit Quelladresse außerhalb des Netzes werden verworfen.

### `MuxRouter::collect_tx`

Fügt Pakete, deren Zieladresse zu `net` gehört, in den Ausgabe-Batch der Netzwerkschnittstelle ein und schreibt `net_id`; übrige Pakete werden verworfen.

### `MuxRouter::flow_len`

Gibt die Anzahl der aktuell gebundenen Flows zurück, um Cache-Thrashing zu beobachten.

### `FlowCache::get` / `insert`

Öffentliche Cache-Abfrage- und Schreibschnittstellen; der Schlüsseltyp stammt aus `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Schlüssel mit nur dem Adresspaar; die übrigen Felder sind interne Implementierung von itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` aktualisiert den Zeitstempel nicht; `insert` überschreibt bei vollem Set einen abgelaufenen oder den ältesten Eintrag.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` aktualisiert zugleich Deklarationstabelle und Routing-Präfixe; wird es abgewiesen, bleibt beide unverändert.

## Abhängigkeiten

- [itun_trait](https://crates.io/crates/itun_trait): Adressen, Routen, `TunCtl`, `CtlSink` und `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-Parsing, Paketbatches und der Flow-Cache-Schlüssel `FlowKey`.
- [ihash](https://crates.io/crates/ihash): Präfixtabellen- und Flow-Cache-Hash.
- [coarsetime](https://crates.io/crates/coarsetime): Grobe Uhr für den Flow-Cache.

## Leistungsbewertung – Details

${ ./bench/detail.md }

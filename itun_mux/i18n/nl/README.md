# itun_mux

Laat meerdere onafhankelijke virtuele netwerken hetzelfde TUN-apparaat delen.

Het controleplan bewijst eerst dat de adres- en routeprefixen van de netwerken onderling niet overlappen en comprimeert elke wijziging tot een minimale increment; het datavlan routeert op basis van langste-prefixmatching van het bestemmingsadres en gebruikt een begrenste stroomcache om geverifieerde stromingen aan het desbetreffende netwerk te binden.

Geschikt voor scenario's waarin meerdere overlay-netwerken op dezelfde host draaien en alle traffic via één virtuele netwerkkaart en één set core-gebonden verzend- en ontvangstloops wordt gedeeld.

## Prestatietest

${ ./bench.md }

## Kernenfunctionaliteit

### Exclusieve claims

`MuxClaim` beschrijft de lokale adressen, routes en MTU die een netwerk in beslag neemt. Beide lijsten worden als verzamelingen behandeld: sorteren, duplicaten verwijderen en pas dan vergelijken; de volgorde die de aanroeper opgeeft heeft geen invloed op de increment.

Binnen dezelfde claim wordt per adres alleen de breedste prefix behouden en per bestemmingsprefix alleen de laagste metric; dit komt overeen met de items die de kernel uiteindelijk behoudt.

`ClaimTable::upsert` voert eerst alle validaties uit en committeert vervolgens in één keer:

- Adressen moeten declareerbaar zijn; link-lokaal, multicast, loopback en ongespecificeerde adressen retourneren `NotSupported`.
- De preferred source van een route moet behoren tot de adressen van dit netwerk, anders wordt `Conflict` geretourneerd. De kernel verwijdert de preferred source van een route wanneer het adres verdwijnt; als een ander netwerk dat adres verwijdert, loopt deze claim permanent voor op het apparaat en er is geen latere increment die dit kan herstellen.
- Een nieuwe mag geen adressen- of routeprefixen overlappen met de overige netwerken, anders wordt `Conflict` geretourneerd; een geweigerde claim wordt niet half toegepast.

Als een adres van prefix wisselt, worden de routes die eraan gekoppeld zijn mee herschreven, zodat de preferred source hersteld wordt nadat het adres is teruggeplaatst; als een adres permanent wordt verwijderd, wissen de daaraan gekoppelde routes van dat netwerk de preferred source.

### Minimale incrementen en herstel na falen

`MuxDelta` draagt alleen daadwerkelijk gewijzigde items: toegevoegde of verwijderde adressen, toegevoegde of verwijderde routes, een nieuwe minimale MTU, of de markering "het laatste netwerk dat een MTU heeft gedeclareerd is vertrokken".

`ClaimTable::sync_ctl` speelt de increment af op de synchrone apparaat-handler; de derde parameter is de MTU waarmee het apparaat is geopend: wanneer het laatste netwerk dat een MTU heeft gedeclareerd vertrekt, wordt deze voor herstel gebruikt.

- Voor de afspeelvalidatie wordt eerst gecontroleerd dat de increment nog overeenkomt met de huidige tabel, inclusief de gedeelde MTU. Als er ondertussen een nieuwe claim een increment heeft opgewekt, retourneert de oude increment `Superseded` en duwt het apparaat niet terug naar een oude status.
- Adressen en routes worden eerst toegepast, de MTU komt als laatste; wanneer het apparaat een bepaalde MTU weigert, worden de adressen en routes in dezelfde increment niet mee geblokkeerd.
- Verwijdering gaat voor toevoeging, zodat een adres niet tweemaal kortstondig voorkomt; items die het apparaat al heeft gematcht worden overgeslagen, waardoor het opnieuw afspelen van dezelfde increment idempotent is.
- Het verwijderen van een adres wist de preferred source van de daaraan gekoppelde routes, dus de routesnapshot wordt na de adresfase gelezen, zodat opvolgende toevoegingen die regel kunnen herschrijven.

Een falen op welke stap dan ook markeert de tabel als herstel vereist. De volgende claimwijziging meldt alle huidige items opnieuw aan en voegt de onvoltooide verwijderingen uit de gefaalde increment toe; anders blijven de adressen of routes van een gedetacheerd netwerk permanent op het apparaat staan.

`ClaimTable::submit` committeert via de asynchrone `CtlSink` en hergebruikt dezelfde versheidsvalidatie en faalregistratie. `MuxDelta::submit` is een kale commit-invoer zonder tabel: het kan geen apparaatsnapshot vergelijken of controleren of de increment nog actueel is, en is alleen toepasbaar waar geen `ClaimTable` beschikbaar is.

### Slotvrije routing

`MuxRouter` bouwt hashbuckets op basis van prefixlengte en queryt van langste naar kortste prefix; als het bronadres van een stroom niet binnen de bestemmingsprefix valt, moet het nog steeds behoren tot het gematchte netwerk.

Nog het verzend- noch het ontvangspad neemt sloten, raakt atomaire variabelen niet aan, doneert geen per-pakket heap-allocaties en gaat niet via tussengevulde batchen:

- `dispatch_rx` kiest het netwerk op basis van het bestemmingsadres, valideert de toewijzing van het bronadres, schrijft naar `PktMeta::net_id` en verstuur het in de oorspronkelijke volgorde naar de callback.
- `collect_tx` valideert alleen dat het bestemmingsadres tot het verzendnetwerk behoort. Een virtueel netwerk is code in hetzelfde proces die de apparaat-handler bezit; bronadresfraude is geen grens die dit niveau kan bewaken; alleen het bestemmingsadres controleren maakt het ook mogelijk om legitiem link-lokaal bronadressen te gebruiken.

`FlowCache` gebruikt het adrespaar van `itun_pkt::FlowKey` als sleutel, selecteert de set via `addr_hash`, gebruikt 4-way set-associativiteit, een vaste limiet van `FLOW_CACHE_LIMIT` (4096 entries) en entries verlopen na `FLOW_TTL_SEC` (180 seconden) ongebruik. De types worden gedefinieerd door `itun_pkt`; `itun_mux` exporteert niet langer een type met dezelfde naam. Een volledige tabelclearing wordt via een generatienummer in constante tijd voltooid, zonder de heap aan te raken.

Een hot-update waarin de prefixlijst ongewijzigd blijft (bijv. alleen de MTU wordt aangepast) behoudt de stroomcache; elke prefixverandering leest de cache, omdat netwerken in de cache het bestemmingsadres dat eraan gekoppeld is mogelijk niet langer bezitten.

### Facade

`Mux` bezit zowel `ClaimTable` als `MuxRouter`. Een claimwijziging werkt tegelijk de controle-tabel, de routeprefixen en de increment bij, zodat de tabel niet alleen bijgewerkt wordt zonder de routes, wat zou leiden tot traffic dat nog steeds naar een gedetacheerd netwerk wordt gestuurd.

Beide objecten blijven onafhankelijk bruikbaar: wanneer het controleplan en datavlan op verschillende cores moeten worden aangedreven, `ClaimTable` en `MuxRouter` rechtstreeks combineren is voldoende.

## Gebruik

De onderstaande workflow is identiek aan `examples/claim_router.rs`: twee niet-overlappende prefixen declareren, verifiëren dat een conflicterende claim wordt geweigerd en pakketten daarna op basis van de bestemmingsprefix aan het betreffende netwerk passeren.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Bouwt een IPv6/UDP-pakket; de routing leest alleen adressen en valideert geen transportlaag-checksum.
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
    "net_a +{} adressen +{} routes; net_b +{} adressen +{} routes; effectieve MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Een adres of route kan alleen tot één netwerk behoren; overlappende claims worden vóór toepassing geweigerd.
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
    println!("gerouteerd naar {net:?}, payload {} bytes", pkt.payload().len());
  });
  Ok(())
}
```

Bij het toepassen van een increment op het apparaat, gebruik de synchrone handler:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // De derde parameter is de MTU waarmee het apparaat is geopend; wanneer de laatste MTU-claim vertrekt, wordt deze voor herstel gebruikt.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interface

### `ClaimTable::upsert`

Vervang de volledige claim van een netwerk en retourneer de minimale increment. Bij een validatiefalen blijven tabel en apparaat ongewijzigd.

### `ClaimTable::add_addr` / `del_addr`

Voeg een adres toe of verwijder het uit de bestaande claim en retourneer de increment. Als het adres reeds in de claim aanwezig is of niet langer bestaat, wordt een lege increment geretourneerd, zonder systeemcall.

### `ClaimTable::add_route` / `del_route`

Voeg een route toe of verwijder deze uit de bestaande claim en retourneer de increment. Routes worden eerst genormaliseerd op basis van het netwerkadres en pas daarna vergeleken.

### `ClaimTable::remove`

Detacheer een netwerk en retourneer alle daardoor vrijgegeven adressen en routes.

### `ClaimTable::claim` / `effective_mtu`

Lees de huidige claim van een netwerk op, evenals de minimale MTU van alle aangesloten netwerken.

### `ClaimTable::sync_ctl`

Speel de increment af op `TunCtl`. Eerst de versheid checken, bij falen een herstelstatus registreren; de MTU wordt als laatste geconfigureerd.

### `ClaimTable::submit`

Committeer de increment asynchroon via `CtlSink`; validatie en faalregistratie zijn identiek aan `sync_ctl`.

### `MuxDelta::is_empty`

Bepaal of de increment geen enkele apparaatoperatie bevat.

### `MuxDelta::submit`

Committeer een increment rechtstreeks zonder `ClaimTable`: eerst verwijderen, dan toevoegen, tot slot de MTU. Versheid kan niet worden geverifieerd; herhaalde commits convergeren uitsluitend door de idempotentie van de apparaatoperaties.

### `MuxRouter::upsert`

Installeer of vervang de bestemmingsprefixen van een netwerk. De prefixlijst wordt genormaliseerd en vergeleken; alleen bij verandering van de lijst worden de buckets herbouwd en de stroomcache geleegd.

### `MuxRouter::remove`

Detacheer het netwerk en wis de daaraan gekoppelde stromen.

### `MuxRouter::dispatch_rx`

Match op de langste prefix van het bestemmingsadres, valideer de toewijzing van het bronadres, schrijf naar `net_id` en verstuur het pakket naar de callback. Pakketten die niet matchen of waarvan het bronadres niet tot dat netwerk behoort, worden verworpen.

### `MuxRouter::collect_tx`

Combineer pakketten waarvan het bestemmingsadres tot `net` behoort in de NIC-uitgangsbatch, schrijf naar `net_id`; overige pakketten worden verworpen.

### `MuxRouter::flow_len`

Retourneer het aantal momenteel vastgeplakte stromen, ter observatie van cache-beweging.

### `FlowCache::get` / `insert`

Het openbare cache-lees- en schrijfinterface, sleuteltype afkomstig uit `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Een sleutel die alleen adresparen bevat; de overige velden zijn interne implementatie van itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` ververst de timestamp niet; `insert` overschrijft bij een volle set de verlopen of oudste entry.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` werkt zowel de claimtabel als de routeprefixen bij; bij afwijzing blijven beide ongewijzigd.

## Afhankelijkheden

- [itun_trait](https://crates.io/crates/itun_trait): adressen, routes, `TunCtl`, `CtlSink` en `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-parse, pakketbatchen en stroomcachesleutel `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hashing voor de prefixtabel en de stroomcache.
- [coarsetime](https://crates.io/crates/coarsetime): grove-tijd-klok voor de stroomcache.

## Prestatietestdetails

${ ./bench/detail.md }

# itun_mux

Låt flera oberoende virtuella nätverk dela samma TUN-enhet.

Kontrollplanet bevisar först att adress- och routesuffixen för respektive nätverk inte överlappar, och komprimerar sedan varje förändring till ett minimiincrement; dataplanet dirigerar trafiken via längstsuffixmatchning på destinationsadress och använder en begränsad flödes-cache för att låsa verifierade flöden till motsvarande nätverk.

Lämpar sig för scenarier där flera overlay-nätverk körs på samma värddator och all trafik delar en enda virtuell nätverksadapter och en uppsättning kärnfasta sänd-/mottagslopp.

## Prestanda

${ ./bench.md }

## Kärnfunktioner

### Exkluderande deklareringar

`MuxClaim` beskriver de lokala adresser, rutter och MTU som ett nätverk ska tilldela. Listorna på båda sidor behandlas som mängder: sortering, deduplicering och sedan jämförelse – ordningen som anroparen anger påverkar inte incremet.

Inom samma deklaration sparas endast den bredaste prefixen för en given adress och det lägsta metricet för en given destinationsprefix; detta motsvarar de poster som kärnet i slutändan behåller.

`ClaimTable::upsert` utför alla verifieringar först och skickar sedan allt som ett block:

- Adresser måste vara deklarerbara; länkslokal, multicast, loopback och ospecificerade adresser returnerar `NotSupported`.
- Ruttens prefererade källa måste tillhöra nätverkets adresser, annars returneras `Conflict`. Kärnet upplåser ruttens prefererade källa när adressen försvinner; om ett annat nätverk borttar adressen blir deklarationen permanent i förhållande till enheten och inget senare increment kan reparera detta.
- En ny deklaration får inte överlappa adresser eller routesuffix i övriga nätverk, annars returneras `Conflict`; en avslårdd deklaration implementeras inte delvis.

När en adress byter prefix skrivs rutterna som är nitsade till den om, så att den prefererade källan återställs när adressen monteras tillbaka; när en adress tas bort permanent rensar nätverkets rutter som är nitsade till den sin prefererade källa.

### Minimialkrement och felreparation

`MuxDelta` innehåller endast de poster som faktiskt ändrats: tillagda eller borttagna adresser, tillagda eller borttagna rutter, nytt minimi-MTU, eller en markör för att "det sista nätverk som deklarerade MTU har lämnat".

`ClaimTable::sync_ctl` spelar tillbaka incremet till den synkrona enhetshandtagen; den tredje parametern är MTU:n vid öppning av enheten, den används för att återställa när det sista nätverk som deklarerade MTU lämnar.

- Innan uppspelning verifieras att incremet fortfarande motsvarar aktuell tabell, inklusive delat MTU. Om nya deklareringar har producerat increment under tiden returnerar det gamla incremet `Superseded` och drar inte enheten tillbaka till ett tidigare tillstånd.
- Adresser och rutter implementeras först, MTU sista; om enheten avvisar ett MTU påverkar det inte adresserna och rutterna i samma increment.
- Raderingar utförs före tillägg så att adresser inte tillfälligt visas dubbla; poster som enheten redan matchar hoppas över, så uppspelning av samma increment är idempotent.
- Radering av adress rensar den prefererade källan på nitsade rutter, så rutt-snapshotten läses efter adressfasen för att senare tillägg ska kunna skriva om raden.

Om något steg misslyckas markeras tabellen som att reparera. Nästa deklarationsförändring omrapporterar alla aktuella poster och kompletterar de raderingar som det misslyckade incremet inte klarade; annars skulle adresser eller rutter för borttagna nätverk permanent kvarstå på enheten.

`ClaimTable::submit` skickas via asynkron `CtlSink` och återanvänder samma friskhetsverifiering och felregistrering. `MuxDelta::submit` är ett blott skickningsgränssnitt utan tabell: det kan inte jämföra enhetssnapshot eller verifiera att incremet fortfarande är aktuellt – det används endast där `ClaimTable` inte är tillgängligt.

### Låsfrig trafikdirigering

`MuxRouter` bygger hashbehållare efter prefixlängd och frågar från längst till kortaste prefix; en flödes källadress som inte ligger inom destinationsprefixet måste dessutom tillhöra det matchade nätverket.

Varken sänd- eller mottagningsvägen tar lås, berör atomära variabler, utför per-paket-heapalokeringar eller går via mellanstaging:

- `dispatch_rx` väljer nätverk baserat på destinationsadress, verifierar källadressens tillhörighet, skriver `PktMeta::net_id` och lämnar vidare till callbacken i originalordning.
- `collect_tx` verifierar endast att destinationsadressen tillhör sändnätverket. Virtuella nätverk är kod i samma process som innehar enhetshandtagen; källadressförfalskning är inte en gräns denna lager kan skydda; att bara kontrollera destination gör det dessutom möjligt för nätverk att legalt använda länkslokala källadresser.

`FlowCache` använder `itun_pkt::FlowKey:s` adresspar som nyckel, väljer grupp med `addr_hash`, använder 4-vägs grupp-associativitet, med fast övre gräns `FLOW_CACHE_LIMIT` (4096 poster). Poster utgår efter `FLOW_TTL_SEC` (180 sekunder) av inaktivitet. Typen definieras i `itun_pkt`; `itun_mux` exporterar inte längre typen med samma namn. Tömning av hela tabellen sker via generationsnummer på konstant tid utan att röra heapen.

Heta uppdateringar där prefixlistan är oförändrad (t.ex. enbart MTU-justering) behåller flödes-cachen; någon prefixförändring tömmer cachen eftersom nätverk i cachen kanske inte längre äger den destinationsadress som nitsat dem.

### Facade

`Mux` innehåller både `ClaimTable` och `MuxRouter`. En deklarationsförändring uppdaterar kontrolltabellen, routesuffix och increment samtidigt, för att undvika att bara tabellen uppdateras medan rutterna glöms och trafiken fortsätter skickas till borttagna nätverk.

Båda objekten förblir användbara var för sig: när kontrollplanet och dataplanet ska drivas från olika kärnor kombinerar man helt enkelt `ClaimTable` och `MuxRouter`.

## Användning

Nedansta flöde stämmer med `examples/claim_router.rs`: deklarera två icke-överlappande prefix, verifiera att konfliktdelareringar avslås, och lämnar vidare paketen till motsvarande nätverk baserat på destinationsprefix.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Bygger ett IPv6/UDP-paket; trafikdirigering läser endast adresser och verifierar inte transportlags checksummor.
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
    "net_a +{} adresser +{} rutter; net_b +{} adresser +{} rutter; tillämpat MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // En adress eller rutt kan endast tillhöra ett nätverk; överlappande deklarationer avslås innan implementation.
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
    println!("Ruttas till {net:?}, last {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Vid implementation av incrementet på enheten, använd den synkrona handtagen:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Den tredje parametern är MTU:n vid öppning av enheten; den används för att återställa när det sista MTU-deklarationen lämnar.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Gränssnitt

### `ClaimTable::upsert`

Ersätter ett nätverks fullständiga deklaration och returnerar minimiincrement. Vid verifieringsmisslyckande ändras neither tabell än enhet.

### `ClaimTable::add_addr` / `del_addr`

Tillför eller tar bort en adress i en befintlig deklaration och returnerar incremet. Om adressen redan finns i deklarationen eller inte längre finns returneras tomt increment utan systemkall.

### `ClaimTable::add_route` / `del_route`

Tillför eller tar bort en rutt i en befintlig deklaration och returnerar incremet. Rutten normaliseras först mot nätverkets adresser innan den deltar i jämförelsen.

### `ClaimTable::remove`

Tar bort ett nätverk och returnerar alla adresser och rutter som det frigör.

### `ClaimTable::claim` / `effective_mtu`

Läser ett nätverks aktuella deklaration samt det minsta MTU:t bland alla monterade nätverks deklarationer.

### `ClaimTable::sync_ctl`

Spelar tillbaka incremet till `TunCtl`. Kollar först friskhet, registrerar att-reparera-status vid misslyckande; MTU sänds som sista.

### `ClaimTable::submit`

Skickar incremet asynkront via `CtlSink`; verifiering och felregistrering samma som `sync_ctl`.

### `MuxDelta::is_empty`

Avgör om incremet innehåller några enhetsoperationer.

### `MuxDelta::submit`

Skickar incremet direkt utan `ClaimTable`: radera först, sedan tillägga, slutligen MTU. Friskhet kan inte verifieras; upprepade skick konvergerar enbart genom enhetsoperationernas idempotens.

### `MuxRouter::upsert`

Installerar eller ersätter de destinationsprefix ett nätverk innehar. Prefixlistan normaliseras och jämförs; endast en ändrad lista bygger om behållarna och tömmer flödes-cachen.

### `MuxRouter::remove`

Tar bort nätverk och rensar nitsade flöden.

### `MuxRouter::dispatch_rx`

Matchar längsta prefix på destinationsadress, verifierar källadressens tillhörighet, skriver `net_id` och lämnar vidare till callbacken. Paketen som inte matchar eller vars källa inte tillhör nätverket kasseras.

### `MuxRouter::collect_tx`

Samlar paketen vars destinationsadress tillhör `net` i nätverkskortets utgångsbatch, skriver `net_id`; övriga paket kasseras.

### `MuxRouter::flow_len`

Returnerar antalet nitsade flöden för närvarande, används för att observera cache-fluktuationer.

### `FlowCache::get` / `insert`

Publika gränssnitt för cache-query och -skrivning, nyckeltypen från `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Nyckel som endast innehåller adresspar; övriga fält är itun_pkts interna implementation.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` förnyar inte tidsstämpeln; `insert` skriver över en utgången eller äldsta post när gruppen är full.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` uppdaterar deklarationstabellen och routesuffix samtidigt; vid avvisande ändras ingen.

## Beroenden

- [itun_trait](https://crates.io/crates/itun_trait): adresser, rutter, `TunCtl`, `CtlSink` och `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-parsning, paketbatch och flödes-cachenyckeln `FlowKey`.
- [ihash](https://crates.io/crates/ihash): prefixtabell och flödes-cache-hash.
- [coarsetime](https://crates.io/crates/coarsetime): grovkornig klocka för flödes-cachen.

## Prestanda – detaljer

${ ./bench/detail.md }

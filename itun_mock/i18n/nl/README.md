# itun_mock

Een onbevoorrechte bidirectionele virtuele netwerkadapter-emulator.

Koppelt twee virtuele links in het geheugen aan elkaar en maakt de volledige pakketontvangst-, filter-, distributie-, backpressure- en stuurvlaktakketen mogelijk, zonder beheerdersrechten, kerneldrivers of fysieke apparaten.

Geschikt voor eenheidstests, voorbeelden en benchmarks; kan ook onder Miri worden uitgevoerd.

## Kernfuncties

### Gekoppelde eindpunten

`MockTunPair::new` legt beide uiteinden aan op basis van `TunCfg`. Elk uiteinde heeft een eigen stuurvlak en `queue_cnt` wachtrijen; bij een lege naam worden de uiteinden respectievelijk `mock0` en `mock1` genoemd, bij een ingestelde naam delen beide uiteinden dezelfde naam, omdat ze dezelfde virtuele link beschrijven.

De wachtrijen zijn gebaseerd op `Rc<RefCell<..>>`; het hele object is `!Send`, conform de single-threaded runtime die het vervangt, en moet op de thread blijven die het heeft aangemaakt.

### Datavlak

Pakketten die naar één uiteinde worden verzonden, gaan eerst door het eigen ruis- en MTU-filter van dat uiteinde en worden vervolgens via een IPv6-vijftupel-hash naar een van de wachtrijen aan de overkant geroutet, waarmee het RSS-gedrag van een echte multi-queue-adapter wordt nagebootst.

Poolblokken worden rechtstreeks tussen de uiteinden overgedragen; een heen-terugcyclus verplaatst slechts één pointer zonder de beladingbytes te kopiëren; wanneer de laatste houder van een blok het vrijgeeft, keert het terug naar de oorspronkelijke pool.

Elke wachtrij bevat maximaal `QUEUE_CAP` (64) pakketten:

- `send_batch` accepteert alleen de opeenvolgende, gerouteerde prefix die past; als het eerste pakket al niet past, wordt 0 teruggegeven en de rest blijft in de batch.
- `recv_batch` hangt op bij een lege wachtrij tot het andere uiteinde schrijft en ontwaakt; dit kan worden gebruikt om backpressure en annuleringveiligheid te verifiëren.

Zowel de verzend- als de ontvangszijde filtert op ruis en MTU-overschrijding; de echte back-end filtert alleen aan de ontvangstzijde, de dubbel is strenger.

De ontvangst hergebruikt de `PktMeta` van de zender rechtstreeks, inclusief `net_id` en GSO-descriptors, zonder de descriptorreconstructie van een echt apparaat te simuleren. Tests die afhankelijk zijn van metadata over meerdere apparaten zijn alleen geldig voor de dubbel.

Het aantal wachtrijen per zijde is strikt gelijk aan `queue_cnt`; multi-queue-distributietestgevallen stellen dus alleen Linux voor; de echte back-ends van macOS en Windows openen slechts één wachtrij.

### Stuurvlak

`MockTunCtl` beheert in het geheugen de MTU, virtuele IPv6-adressen en de routetabel, met realtime-leesomslag om dynamische controle-effecten te verifiëren. De semantiek is afstemd op de echte back-end:

- Eén adres per prefix, één route per bestemmingsprefix, verwijdering werkt per identiteit.
- Link-lokaal, multicast, loopback en ongespecificeerde adressen retourneren `NotSupported`.
- Een adres verwijderen wist de voorkeursbron van vastgezette routes.
- `add_route` vervangt een regel alleen wanneer de metric verschilt, overeenkomstig Linux en Windows; macOS behoudt de oude regel, en een metric-wissel vereist één verwijdering plus één toevoeging via `sync_route_li`.
- `del_route` verwijdert per bestemmingsprefix, overeenkomstig macOS en Windows; Linux verwijdert per bestemming plus metric en alleen snapshot-regels.
- Een prefix wijzen wist de voorkeursbron niet, overeenkomstig macOS en Windows; Linux wist deze wel.
- `norm_route` vouwt metric `0` uit tot `1024`, conform Linux.

De dubbel hanteert de metric-vouwwijze van Linux, zodat dezelfde declaratie redelijk consistent is over de drie back-ends; `del_addr` wist de voorkeursbron van vastgezette routes, overeenkomstig Linux en macOS. Voor strikte Linux-route-verwijderingssemantiek: gebruik de apparaatdubbel in de mux-testen.

Bij het openen worden de 10-byte-headerservering van `vnet_hdr` en het maximum van 256 wachtrijen gecontroleerd, in overeenstemming met Linux. `set_mtu` weert waarden die onder de IPv6-minimum liggen of boven de MTU bij opening: het ontvangstvenster is bij het openen al vastgesteld en kan, net als bij een echt apparaat, alleen worden vergroot door opnieuw te openen.

## Gebruik

De hieronder getoonde workflow komt overeen met `examples/pair_echo.rs`: een adres toevoegen aan één uiteinde, een IPv6/UDP-pakket versturen vanuit het andere uiteinde, en op het tegenovergestelde uiteinde ontvangen en het stuurvlak lezen.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Maakt een IPv6/UDP-pakket; de gesimuleerde adapter filtert en distribueert alleen op basis van de IPv6-kop.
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

    // Het andere uiteinde routeert via een IPv6-vijftupel-hash; bij één wachtrij komt het pakket per definitie in die wachtrij terecht.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Verzonden {sent} pakketten, ontvangen {got} pakketten, eerste belading {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adres={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interface

### `MockTunPair::new`

Legt beide uiteinden aan op basis van de configuratie. Geeft een fout terug en laat geen half aangelegd object achter wanneer de configuratie ongeldig is, de ontvangstgeometrie niet in een poolblok past, de `vnet_hdr`-headerservering minder dan 10 bytes is, of het aantal wachtrijen 0 is of meer dan 256.

### `MockSide`

De twee openbare velden van een uiteinde: `ctl` is het stuurvlak, `queue_li` zijn de wachtrijen gesorteerd op `queue_idx`.

### `MockTunQueue::rx_len`

Geeft het aantal pakketten terug dat in deze wachtrij wordt verwacht. Tests kunnen vóór het ophangen van `recv_batch` controleren of de wachtrij niet leeg is.

### `QUEUE_CAP`

De capaciteit van een enkele ontvangstwachtrij, vastgelegd op 64.

### `MockTunCtl`

Implementeert `TunCtl` en biedt `name`, `if_idx`, `mtu`, `set_mtu`, toevoegen/verwijderen en leesomslag van adressen en routes, alsook `norm_route`. Toevoegen en verwijderen zijn idempotent; `sync_addr_li` en `sync_route_li` convergeren zonder uitzonderingen.

## Afhankelijkheden

- [itun_trait](https://crates.io/crates/itun_trait): contracten voor apparaten, wachtrijen, stuurvlak en virtuele netwerken.
- [itun_pkt](https://crates.io/crates/itun_pkt): poolblokken, IPv6-parsing en ruisfiltering.
- [hio](https://atomgit.com/net3/hio): single-threaded-wakeupprimitieven via de `sync`-feature.

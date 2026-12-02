# itun_mock

Onbevoorregte dubbelrigting virtuele NIC-simulator.

Koppel twee virtuele skakels in geheue en voer die volledige pakketontvangst-, filter-, verspreiding-, backpressure- en beheervlak-flow uit sonder administratiewe regte, kernedruwer of werklike hardeware.

Geskik vir eenheidsteste, voorbeelde en benchmark-suite; dra ook onder Miri.

## Kernvermoë

### Geparde punte

`MockTunPair::new` bou beide punte volgens `TunCfg`. Elke punt het 'n onafhanklike beheervlak en `queue_cnt` queues; met 'n leë naam word die punte onderskeidelik `mock0` en `mock1` genoem, en met 'n opgestelde naam deel beide punte dieselfde naam, aangesien hulle dieselfde virtuele skakel beskryf.

Queues is gebaseer op `Rc<RefCell<..>>`; die hele voorwerp is `!Send`, ooreenstemmend met die enkel-draad-uitvoeringstypie wat dit vervang, en moet op die draad bly wat dit geskep het.

### Datavlak

Pakkette wat na een punt gestuur word, gaan eers deur daardie punt se eie ruis- en MTU-filters, en word dan volgens die IPv6-vyftupel-hashing na 'n queue by die oorkantse punt versprei, en simuleer die RSS-gedrag van 'n werklike multi-queue-NIC.

Poolblokke word direk tussen die oorkantse punte oorgedra; 'n heen-en-terugbeweging verskuif slegs een wyserp, met geen payload-baie gekopieer nie; wanneer die laaste houers van 'n blok dit vrystel, keer dit terug na die oorspronklike pool.

Elke queue stoor hoogstens `QUEUE_CAP` (64) pakkette:

- `send_batch` aanvaar slegs 'n voorloop wat pas en reeds in volgorde gerouteer is; as die eerste pakket nie pas nie, word 0 teruggegee, en die res bly in die batch.
- `recv_batch` gaan oop op 'n leë queue totdat die oorkantse kant skryf en wakkermaak, bruikbaar vir backpressure- en kansellasie-veiligheidsverifikasie.

Beide stuur- en ontvangskante doen ruis- en oorkruising-MTU-filters; werklike agterkante filter slegs op die ontvangsies; die stub is streng.

Ontvangst hergebruik die stuurder se `PktMeta` direk, insluitende `net_id` en GSO-beskrywers, sonder om werklike toerusting se beskrywerhervorming te simuleer. Teste wat van inter-toerusting-metadata afhang, geld slegs vir die stub.

Queuegetal per kant is streng gelyk aan `queue_cnt`, dus verteenwoordig multi-queue-verspreiding toevalsake slegs Linux; die werklike agterkante op macOS en Windows open slegs een queue.

### Beheervlak

`MockTunCtl` onderhou MTU, virtuele IPv6-adresse en die roetetafel in geheue; kan reeltyd teruglees om dinamiese beheereffekte te verifieer. Semantiek is gelyk met werklike agterkante:

- Een adres, een voorvoegsel; een bestemmingsvoorvoegsel, een roete; verwydering is identiteitsgebaseer.
- Skakel-lokale, multicat, lus en onbepaalde adresse gee `NotSupported` terug.
- Verwydering van 'n adres skrap die vaste-roete se voorkeurbronne.
- `add_route` vervang slegs 'n reël as die metrieke verskil, in ooreenkoms met Linux en Windows; macOS behou die ou reël, en om die metrieke te verander, vereis 'n `sync_route_li`-verwydering plus 'n toevoeging.
- `del_route` verwyder volgens bestemmingsvoorvoegsel, in ooreenkoms met macOS en Windows; Linux verwyder volgens bestemming plus metrieke en slegs momentopname-reëls.
- Voorvoegsel-verandering skrap nie die voorkeurbronne nie, in ooreenkoms met macOS en Windows; Linux sal dit skrap.
- `norm_route` vou Linux se metrieke `0` in as `1024`.

Die stub gebruik Linux se metrieke-vouregels, sodat dieselfde deklaration oor drie agterkante koherent is; `del_addr` skrap die vaste-roete se voorkeurbronne, in ooreenkoms met Linux en macOS. Vir streng Linux-roeteverwyderingsemantiek, gebruik die toerusting-stub in die mux-toetse.

By oopmaak word `vnet_hdr` se 10-baie kopreserwe en queuegetal-maksimum van 256 geverifieer, in ooreenkoms met Linux. `set_mtu` weier waardes onder die IPv6-minimum of bo die oopmaak-MTU: die ontvangsvenster is by oopmaak reeds vasgestel; soos werklike toerusting kan dit slegs heropen word om te verbreed.

## Gebruik

Die hieronder beskryfte flow stem ooreen met `examples/pair_echo.rs`: voeg 'n adres by een kant, stuur 'n IPv6/UDP-pakket vanaf die ander kant, en ontvang dan by die oorkantse kant en lees die beheervlak terug.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Bou 'n IPv6/UDP-pakket; die gesimuleerde toerusting filter en versprei slegs volgens die IPv6-kop.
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

    // Die oorkantse kant versprei volgens IPv6-vyftupel-hashing; met 'n enkele queue val dit noodwendig op hierdie queue.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Gestuur {sent} pakkette, ontvang {got} pakkette, eerste payload {} baie",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adres={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Koppelvlak

### `MockTunPair::new`

Bou beide punte volgens die konfigurasie. Onwettige konfigurasie, ontvangsgeometrie wat nie in 'n poolblok pas, `vnet_hdr`-kopreserwe onder 10 baie, queuegetal van 0 of bo 256, gee 'n fout terug en laat geen halfgeboude voorwerp oor nie.

### `MockSide`

Twee openbare velders by een punt: `ctl` is die beheervlak, `queue_li` is queues geplaas volgens `queue_idx`.

### `MockTunQueue::rx_len`

Gee die huidige aantal pakkette wat hierdie queue wag terug. Teste kan bevestig dat die queue nie leeg is nie voordat `recv_batch` oopgaan.

### `QUEUE_CAP`

Kapasiteit van 'n enkele ontvangqueue, vas by 64.

### `MockTunCtl`

Implementeer `TunCtl`; bied `name`, `if_idx`, `mtu`, `set_mtu`, adres- en roete-toevoeging/verwydering en teruglees, en `norm_route`. Toevoeging en verwydering is beide idempotent; `sync_addr_li` en `sync_route_li` konvergeer sonder spesiale gevalle.

## Afhanklikhede

- [itun_trait](https://crates.io/crates/itun_trait): Toerusting, queues, beheervlak en virtuele netwerk-ooreenkoms.
- [itun_pkt](https://crates.io/crates/itun_pkt): Poolblokke, IPv6-ontsluiting en ruisfiltering.
- [hio](https://atomgit.com/net3/hio): Enkel-draad-ontwaakprimitiewe verskaf deur die `sync`-eie.

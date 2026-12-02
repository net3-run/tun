# itun_mock

Privilegiummentes, kétszempirányú virtuális hálózati adapter szimulátor.

Memóriában kapcsol össze két virtuális linket; rendszergazdai jogosultság, kernel-modul vagy valós eszköz nélkül futtatható a teljes csomagfogadó, szűrő, terosztó, backpressure- és kontrollsík-folyamat.

Megfelelő egységtesztekhez, példákhoz és referencakészletekhez; Miri alatt is futtatható.

## Fő képességek

### Páros végpontok

A `MockTunPair::new` a `TunCfg` alapján hozza létre a két végpontot. Mindkét végpontnak saját kontrollsíkja és `queue_cnt` sora van; ha a név üres, a két végpontot külön-külön `mock0`-nak és `mock1`-nek nevezi el, ha pedig név van beállítva, mindkét végpont ugyanazt a nevet használja, mivel ugyanarra a virtuális linkre utalnak.

A sorok `Rc<RefCell<..>>` alapúak; az egész objektum `!Send`, ami a helyettesített szálkötött futtató környezetnek felel meg – a létrehozó szálban kell maradnia.

### Adatsík

Egy végpontra küldött csomagok először a saját zajelem- és MTU-szűrőn esnek át, majd IPv6 öt elemű tuple hash-alapú terosztással kerülnek a távoli végpont valamelyik sorába, utánozva a valós többsoros hálózati adapter RSS-viselkedését.

A pool-blokkok közvetlenül átadódnak a két végpont között; az oda-vissza utazásnál csupán egy pointer mozog, a terhelés byte-jai nem másolódnak. Amikor a blokk utolsó birtokosa felszabadítja, az visszakerül az eredeti poolba.

Egy-egy sor maximum `QUEUE_CAP` (64) csomagot tarthat:

- A `send_batch` csak a batch-ból annyi elemet fogad el, amennyi elfér és sorrendben van útvonalazva; ha az első csomag sem fér el, 0-t ad vissza, a többi a batch-ben marad.
- A `recv_batch` üres soron felfüggeszt, amíg a távoli végpont ír és fel nem ébreszti; a backpressure és a cancel-biztonság ellenőrzésére is használható.

Mind a küldő, mind a fogadó oldalon zaj- és túlméretes MTU-szűrés történik; a valós backend csak a fogadó oldalon szűr, a szimulált eszköz szigorúbb.

A fogadás közvetlenül átvesszi a küldő `PktMeta`-ját, beleértve a `net_id`-t és a GSO leírókat; a valós eszköz leíró-újraépítését nem szimulálja. Az eszközön átívelő metaadatoktól függő tesztek csak a szimulált eszközön érvényesek.

Mindkét oldalon a sorok száma pontosan megegyezik a `queue_cnt`-tel; a többsoros terosztási esetek ezért csak a Linuxt képviselik. A macOS és Windows valós backend-jei csupán egy sort nyitnak.

### Kontrollsík

A `MockTunCtl` memóriában karbantartja a MTU-t, a virtuális IPv6-címeket és a útválasztótáblát; valós idejű visszakeresszel a dinamikus vezérlési hatások ellenőrizhetők. A szémantika a valós backend-ekkel egyezik:

- Egy cím egy prefixet, egy célprefix egy útvonalat jelent; a törlés azonosítás alapján hat.
- Link-local, multicast, loopback és nem meghatározott címekre `NotSupported`-t ad vissza.
- Egy cím törlése eltávolítja a rögzített útvonalak preferált forrását.
- Az `add_route` csak akkor helyettesíti a sort, ha a metric eltér – Linux- és Windows-szal megegyezően. A macOS megtartja a régi sort; a metric-csere a `sync_route_li`-vel egy törlést és egy hozzáadást igényel.
- A `del_route` a célprefix alapján töröl – macOS- és Windows-szal megegyezően; a Linux a célt és a metric-t veszi figyelembe, és csak a snapshot-sort törli.
- A prefix módosítása nem törli a preferált forrást – macOS- és Windows-szal megegyezően; a Linux törli.
- A `norm_route` Linux-szerint a `0` metric-et `1024`-re hajt.

A szimulált eszköz a Linux metric-hajlítását alkalmazza, hogy ugyanaz a deklaráció mindhárom backenden viszonylag konzisztens legyen; a `del_addr` eltávolítja a rögzített útvonalak preferált forrását, Linux- és macOS-szal megegyezően. Szigorú Linux útvonaltörlési szémantikához a mux tesztekben található eszköz-szimulátor használata javasolt.

Nyitásnál ellenőrzi a `vnet_hdr` 10 bájt fejezetfenntartását és a sorok 256-os felső korlátját, Linux-szal konzisztens módon. A `set_mtu` elutasítja az IPv6 minimum alatti vagy a nyitásnál megadott MTU feletti értékeket: a fogadóablak a nyitásnál meghatározott, valós eszközökkel megegyezően csak újranyitással lehet tágítani.

## Használat

Az alábbi folyamat az `examples/pair_echo.rs`-sal egyezik: egy végpontra címet adunk, a másik végpontról egy IPv6/UDP csomagot küldünk, majd a távoli végpont fogad és a kontrollsíkot visszakeresi.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Egy IPv6/UDP csomag létrehozása; a szimulált eszköz csak IPv6-fejléc alapján szűr és teroszt.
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

    // A távoli végpont IPv6 öt elemű tuple hash-alapú terosztással juttatja el; egyetlen sor esetén biztosan ebbe a sorba kerül.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "{sent} csomag küldve, {got} csomag fogadva, első terhelés {} bájt",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, cím={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfész

### `MockTunPair::new`

A konfiguráció alapján hozza létre a két végpontot. Hiba esetén – érvénytelen konfiguráció, a fogadó geometria nem fér bele pool-blokkba, `vnet_hdr` fejezetfenntartása 10 bájnál kisebb, a sorszámláló 0 vagy 256 feletti – nem marad félkész objektum.

### `MockSide`

Egy végpont két nyilvános mezője: `ctl` a kontrollsík, `queue_li` a `queue_idx` szerinti sorrendben rendezett sorok.

### `MockTunQueue::rx_len`

Visszaadja a jelenleg ebben a sorban várakozó csomagok számát. A tesztek a `recv_batch` felfüggesztése előtt ellenőrizhetik, hogy a sor nem üres.

### `QUEUE_CAP`

Egy fogadó sor kapacitása, fixen 64.

### `MockTunCtl`

Implementálja a `TunCtl`-t; megadja a `name`-et, `if_idx`-t, `mtu`-t, `set_mtu`-t, a címek és útvonalak hozzáadását/törlését és visszakeresését, valamint a `norm_route`-ot. A hozzáadás és törlés idempotens; a `sync_addr_li` és a `sync_route_li` speciális esetek nélkül konvergens.

## Függőségek

- [itun_trait](https://crates.io/crates/itun_trait): eszköz-, sor-, kontrollsík- és virtuális hálózati szerződések.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool-blokkok, IPv6-feldolgozás és zajszűrés.
- [hio](https://atomgit.com/net3/hio): a `sync` feature-vel biztosított szálkötött felébresztő primitív.

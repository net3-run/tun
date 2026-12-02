# itun_mock

Baimenik gabeko, bikoitzeko birtual sare-kartaren simulatzailea.

Memoria barruan bi birtual lotura lotu, kudeatzaile baimenik, nukleo driverik edo gailu errealezik behar izan gabe, paketea jasotze, iragazte, banatze, presio kontraria eta kontrol-zenbakalaren prozesu osoa exekuta daiteke.

Unitate-igorpen, adibide eta oinarri-kolekzioetan egokia da, Miriren azpian ere exekuta daiteke.

## Gaitasun nagusiak

### Paretako muturrak

`MockTunPair::new`-ek `TunCfg` arabera bi mutur eraikitzen ditu. Mutur bakoitzak bere kontrol-zenbakala propioa eta `queue_cnt` ilara ditu; izena hutsa bada, mutur bakoitza `mock0` eta `mock1` izendatzen dira; izena ezarrita badu, bi muturrak izen bereanna partekatzen dute, birtual lotura bereanna deskribatzen dutelako.

Ilарak `Rc<RefCell<..>>` oinarritzat hartzen dituzte, objektu osoa `!Send` da, ordezkatzen duen saile bakoko exekuzioarekin bat datorrela, sortu zuen sailean geratu behar da.

### Datu-zenbakala

Mutur batean bidalitako paketea lehen bere zarata eta MTU iragazkietatik pasatzen da, gero IPv6 bost-elementuko metataupla bidez hashatu eta aurkako muturaren ilara batera bidaltzen da, benetako multilarako karten RSS portaera imitatuz.

Pool blokeak aurkako muturreen artean zuzenean transferitzen dira, joan-etorriak pointer bakana mugitzen du, karga byteak ez ditu kopiatzen; blokearen azken jabeak askatzen denean, jatorrizko poolera itzultzen da.

Ilарa bakoitza gehienez `QUEUE_CAP` (64) pakete gordetzen ditu:

- `send_batch` bakarrik sartu daitezkeen eta ordenan bideratutako aurrezkoak onartzen ditu; lehen paketea sartu ezin bada, 0 itzultzen du, gainerakoak baten barran geratzen dira.
- `recv_batch` ilara hutsean gelditzen da, aurkako muturrak idatzi eta piztu arte; presio kontraria eta ezagotze segurtasuna baliozteko erabil daiteke.

Bidatu eta jaso bi aldeetan zarata eta MTU gaineko iragazketa egiten da; benetako atzealdeak paketea jaso aldean bakarrik iragazten du, ordezkoa zuzenagoa da.

Paketea jasotzeak bidaltzailearen `PktMeta` zuzenean erabiltzen du, `net_id` eta GSO deskriboreak barne, benetako gailuak deskriboreak berreraikitzen ez imitatuz. Gailu arteko metadatai dagokion testek ordezkoan bakarrik balio dute.

Alde bakoitzeko ilara kopurua zehazki `queue_cnt` da, beraz multilara banatze kasuak Linux bakarrik ordezten du; macOS eta Windows-en benetako atzealdeek ilara bakana zabaltzen dute.

### Kontrol-zenbakala

`MockTunCtl` memoria barruan MTU, IPv6 birtual helbidea eta bide taula mantentzen ditu, dinamiko kontrol-efektuak denbora errealean irakurri eta egiaztatzeko aukera emanez. Semantikak benetako atzealdearekin bat datoz:

- Helbide bakoitzak aurrezki mota bat, helburu aurrezki bakoitzak bide bat, ezabatzea identitatean oinarritzen da.
- Lotura lokala, multicast, loopback eta definitu gabeko helbideek `NotSupported` itzultzen dute.
- Helbidea ezabatzeak fikdatutako bideen ituri lehentasun handiena garbitzen du.
- `add_route` metrika ezberdina denean bakarrik ordezkatzen du, Linux eta Windows-ekin bat; macOS-ek aurreko erroa gordetzen du, metrika aldatzeko `sync_route_li`-ren ezabatze eta gehitze bat behar da.
- `del_route` helburu aurrezkiaren arabera ezabatzen du, macOS eta Windows-ekin bat; Linux-ek helburua eta metrika bidez eta argazki-erroak bakarrik ezabatzen du.
- Aurrezki aldatzeak ez du ituri lehentasun handiena garbitzen, macOS eta Windows-ekin bat; Linux-ek garbitzen du.
- `norm_route` Linux-ek metrika `0` `1024`-ra tolesten duen araua aplikatzen du.

Ordezkoak Linux-en metrika tolestu araua hartzen du, beran adierazpena hiru atzealeetan konparagarria izan dadin; `del_addr`-k fikdatutako bideen ituri lehentasun handiena garbitzen du, Linux eta macOS-ekin bat. Linux bide ezabatze semantika zorroztea behar bada, mux testetako gailu ordezkoa erabil.

Zabaltzean `vnet_hdr`-ren 10 byte buru hutsik eta ilara kopuru muga 256 egiaztatzen dira, Linux-ekin bat. `set_mtu` IPv6 minimoa baino txikiagoak edo zabaltzean MTU baino handiagoak baztertzen ditu: paketea jaso leihoa zabaltzean finkatzen da, benetako gailuekin bezala berriz zabaltzea soilera zabaltzeko.

## Erabilera

Beheko fluxua `examples/pair_echo.rs`-ekin bat dator: mutur batean helbidea gehitu, aurkako muturretik IPv6/UDP paketea bidali, eta aurkako muturrean jaso eta kontrol-zenbakala irakurri.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// IPv6/UDP pakete bat eraikitzen du; gailu ordezkoak IPv6 buruaren arabera bakarrik iragazi eta banatu egiten du.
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

    // Aurkako aldea IPv6 bost-elementuko metataupla bidez hashatzen du, ilara bakarrekoa denean zehazki ilara horretan erortzen da.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Bidali {sent} paketeak, jaso {got} paketeak, lehen karga {} byte",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, helbidea={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfazea

### `MockTunPair::new`

Konfigurazioak arabera bi mutur eraikitzen ditu. Konfigurazio baliogabea, paketea jaso geometria pool blokean sartzen ez bada, `vnet_hdr` buru hutsik 10 byte baino txikiagoa, ilara kopurua 0 edo 256 baino handiagoa denean erro itzultzen du, erdian eraikitako objekturik ez utziz.

### `MockSide`

Mutur baten bi eremu publikoak: `ctl` kontrol-zenbakala da, `queue_li` `queue_idx` arauera ordenatutako ilarak dira.

### `MockTunQueue::rx_len`

Ilарaren uneko pakete espero kopurua itzultzen du. Testek `recv_batch` gelditu aurretik ilara ez-hutsa egiaztatu dezakete.

### `QUEUE_CAP`

Ilарa bakarreko jasotze ilararen gaitasuna, finkatuta 64.

### `MockTunCtl`

`TunCtl` inplementatzen du, `name`, `if_idx`, `mtu`, `set_mtu`, helbide eta bide gehitze/ezabatzea eta irakurketa, eta `norm_route` eskaintzen ditu. Gehitzea eta ezabatzea idempotenteak dira, `sync_addr_li` eta `sync_route_li` kasu bereziei gabe konbergatu daitezke.

## Mendotasunak

- [itun_trait](https://crates.io/crates/itun_trait): gailu, ilara, kontrol-zenbakala eta birtual sare kontrakta.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool blokeak, IPv6 analisia eta zarata iragazketa.
- [hio](https://atomgit.com/net3/hio): `sync` ezaugarriak ematen duen saile bakoko pizte primitivea.

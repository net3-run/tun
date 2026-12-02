# itun_mock

Modelwr cerdyn rhwydolaidd rhithwir ddeu-ddirieddol heb bwerwdyd.

Cyffwrdd dau ddolen rhithwir mewn cof, heb orfod pwerau gweinydd, gyrrwyr cram neu ddyfeisiau go iawn, i redeg prosesau llawn derbyn pecynnau, haedu, rhannu, gwasg-ddiwrwydd a chynfas rheolyddol.

Addas ar gyfer profion uned, enghreifftiau a chytiau seiliau; gellir hefyd ei redeg dan Miri.

## Gallerau craidd

### Pwyntiau terfyn parau

Fe godel `MockTunPair::new` yr ddau ben yn ôl `TunCfg`. Mae gan bob ben gynfas rheolyddol annibynol a `queue_cnt` ciw; pan fo'r enw'n wag, nodir yr ddau ben fel `mock0` a `mock1` yn wahanol; pan nodir enw, rhannir yr enw un rhwng y ddau ben oherwydd bod yr un ddolen rhithwir yn cael ei ddisgrifio.

Mae'r ciwiau'n seiliedig ar `Rc<RefCell<..>>`, mae'r gwrthrych cyfan yn `!Send`, yn gyson â'r amser-rhedeg un-linell mae'n ei ddisgyrchu; rhaid ei gadw ar y linell a'i greu hi.

### Wyneb data

Mae pecynnau a anfonir at un ben yn pasio trwy haedu sŵn a MTU yr enyn ar ôl, yna'n cael eu haddysgu i un o giwiau'r pen arall trwy hash pumtupl IPv6, yn modelu gweithrediad RSS cerdyn rhwydolaidd lluos-ciw go iawn.

Mae blociau'r pwl yn cael eu symud yn uniongyrchol rhwng yr enynau; mae taith drodd yn symud un pwyntydd yn unig, heb gopïo beunyddau llwyth; pan fydd yr olaf o'r rhagorwyr yn rhyddhau'r bloc, mae'n dychwelyd i'r pwl wreiddiol.

Mae pob ciw yn cadw hyd at `QUEUE_CAP` (64) o fecynnau:

- Mae `send_batch` yn derbyn dim ond yr rhagosod sydd yn ffitio a wedi'i roddio'n drefn; pan nad yw'r pecyn cyntaf yn ffitio, mae'n dychwelyd 0, gan gadw'r gennin yn y twf.
- Mae `recv_batch` yn stop ar giw gwag, nes bod yr enyn arall yn ysgrifennu ac yn gaffall, yn cael ei ddefnyddio i ddilysu gwasg-ddiwrwydd a diogelwch canslo.

Mae haedu sŵn a thros-gydyn MTU'n cael eu gwneud ar yr ddwy ochr derbyn ac anfon; mae cefnderoedd go iawn yn haedu ar ochr derbyn pecynnau yn unig; mae'r mocs yn fwy llym.

Mae derbyn pecynnau'n aildefnyddio `PktMeta` yr anfonwr yn uniongyrchol, gan gynnwys `net_id` a disgrifwyr GSO, heb fodelu dyfeisiau go iawn yn ail-greu disgrifwyr. Mae profion sy'n dibynnu ar amgylchynol rhwng dyfeisiau yn dal i'r mocs yn unig.

Mae nifer y ciwiau ar bob ochr yn gywir yn hafal i `queue_cnt`, felly mae achosion rhannu lluos-ciw yn cynrychioli Linux yn unig; mae cefnderoedd go iawn macOS a Windows yn agor un ciw yn unig.

### Cynfas rheolyddol

Mae `MockTunCtl` yn cadw MTU, cyfeiriadau IPv6 rhithwir a thafael llwybrau mewn cof, yn gallu ail-ddarllen ar gyfer dilysu effeithiau rheolyddol dynamig. Mae'r semantig yn gyson â'r cefnderoedd go iawn:

- Un cyfeiriad, un rhagosod; un rhagosod targed, un llwybr; mae dileu yn gweithredu yn ôl hunaniaeth.
- Mae cyfeiriadau lleol ddolen, grŵp-lan, troell a heb eu penodi'n dychwelyd `NotSupported`.
- Mae dileu cyfeiriad yn clirio ffynhonnell dewisol llwybr sydd wedi'i phinio.
- Mae `add_route` yn amnewyd rhes dim ond pan fydd y metrig yn wahanol, yn gyson â Linux a Windows; mae macOS yn cadw'r hên rhes; mae newid metrig yn angen `sync_route_li` gyda dileu unwaith a chyhoeddi unwaith.
- Mae `del_route` yn dileu yn ôl rhagosod targed, yn gyson â macOS a Windows; mae Linux yn dileu yn ôl targed a metrig, ac yn dileu rhosyneddau llwybr yn unig.
- Mae newid rhagosod heb glirio ffynhonnell dewisol, yn gyson â macOS a Windows; mae Linux yn ei glirio.
- Mae `norm_route` yn plygu metrig `0` i `1024` yn ôl Linux.

Mae'r mocs yn cymryd rheol plygu metrig Linux, gan wneud yr un datganiad yn gysonoddaeth gynerchiol ar y tri chefnder; mae `del_addr` yn clirio ffynhonnell dewisol llwybr sydd wedi'i phinio, yn gyson â Linux a macOS. Pan fod angen semantig dileu llwybr Linux llym, defnyddiwch dddefnyddwr dyfais mewn prawf mux.

Ar agor, dilysrwydd 10 beunydd gwestyn pen `vnet_hdr` a uchafswm 256 o giwiau, yn cyson â Linux. Mae `set_mtu` yn gwrthod gwerthoedd is na'r isafswm IPv6 neu uwch na MTU pryd agor: mae ffenestr derbyn pecynnau wedi'i bennu ar agor; fel dyfais go iawn, dim ond ail-agor i ehangu.

## Defnydd

Mae'r fludwriaeth ganol yn gyson â `examples/pair_echo.rs`: ychwanegu cyfeiriad at un ben, anfon pecyn IPv6/UDP o'r ben arall, yna derbyn ar yr enyn arall a darllen yr amgylchynol rheolyddol.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Creu pecyn IPv6/UDP; mae dyfais symlu'n haedu a rhannu yn ôl pen IPv6 yn unig.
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

    // Mae'r enyn arall yn hash pumtupl IPv6; gyda chiw unigol, bydd yn sicr yn cael ei osod ar y ciw hwn.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Anfonir {sent} pecynnau，derbynnir {got} pecynnau，llwyth cyntaf {} beunydd",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}，cyfeiriad={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Rhyngwyneb

### `MockTunPair::new`

Mae'n adeiladu'r ddau ben yn ôl y gosodiad. Pan fo'r gosodiad yn anillicit, pan nad yw geometreg derbyn pecynnau'n ffitio mewn bloc pwl, pan fo gwestyn pen `vnet_hdr` llai na 10 beunydd, pan fo nifer y ciwiau yn 0 neu dros 256, dychwelyd gwall, heb adael gwrthrych hanner-adeiledig.

### `MockSide`

Dau faes cyhoeddus un pen: `ctl` yw'r cynfas rheolyddol, `queue_li` yw ciwiau wedi'u trefnu yn ôl `queue_idx`.

### `MockTunQueue::rx_len`

Dychwelyd nifer y pecynnau sy'n aros yn y chiw hwn ar hynny. Gall prawf brofi bod y ciw nid yn wag cyn stopio `recv_batch`.

### `QUEUE_CAP`

Capasiti ciw derbyn unigol, sefydlog ar 64.

### `MockTunCtl`

Gweithredu `TunCtl`, cynnig `name`, `if_idx`, `mtu`, `set_mtu`, ychwanegu/dileu cyfeiriadau a llwybrau a darllen, a `norm_route`. Mae ychwanegu a dileu yn eithlon; mae `sync_addr_li` a `sync_route_li` yn cyfarnegu heb achosion arbennig.

## Dibynion

- [itun_trait](https://crates.io/crates/itun_trait): contract dyfeisiau, ciwiau, cynfas rheolyddol a rhwydolaeth rhithwir.
- [itun_pkt](https://crates.io/crates/itun_pkt): blociau pwl, dadansoddeg IPv6 a haedu sŵn.
- [hio](https://atomgit.com/net3/hio): manwl gaffal un-linell a gynnydd gan nodwedd `sync`.

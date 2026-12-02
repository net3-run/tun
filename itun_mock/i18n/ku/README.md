# itun_mock

Sîmulatekera du-alî ya karteya torê ya bîrûjuyî, bê-mesrûdî.

Du xetên bîrûjuyî di bîrê de girêdidin; bêyî mesrûdiya admin, şopendêra navkî an amûra rastîn, rêbaza tevahî ya wergirtina paka, pargirandin, belavbûn, paş-pahe û rûyê kontrolê biyarîne.

Ji testên yekîne, nimûne û komên referansê re guncaw e, û li binî Miri jî dikare were meşandin.

## Kudretên bingehîn

### Kuncên cûpî

`MockTunPair::new` li gorî `TunCfg` du alî ava dike. Her alî rûyê kontrolê serbixwe û `queue_cnt` rêz hene; dema nav vala be, du alî wekî `mock0` û `mock1` tên navkirin; dema nav hate destnîşankirin, her du alî heman nav parve dikin, ji ber ku ew heman xeta bîrûjuyî nîşan didin.

Rêz li ser `Rc<RefCell<..>>` bingehdar in, hemû obje `!Send` e; bi rêya yek-hilo ya ku ew cih digire li hev dike, divê li ser hîlo ya ku ew çêdike bimîne.

### Rûyê daneyê

Paka ku ber bi aliyekî ve tê şandin, pêşî ji pargirandina noise û MTU ya wî alî derbas dibe, paşê bi hashing-a pênc-şîyeya IPv6 ber bi rêzeke li aliyê din ve tê hûrgulandin, wekî tevgera RSS ya karteya rastîn a pir-rêz mimîkide.

Bloka havzûyê di navbera aliyên de rasterast tên veguhastin; li ser rê wê tenê yek nîşanker tê tevgirkirin, bayên berbarê nayên kopîkirin; dema dawî hilberînera blokê berê dibe, dîsî diçe havzûya xwe.

Her rêz bi qasî `QUEUE_CAP` (64) paka hildigire:

- `send_batch` tenê pêş-kevsara ku dicihirê û li gorî rêbûnê hatiye nîşandarkirin qebûl dike; dema paka yekem ne dicihirê, 0 dide vegerandin, yên din di komê de dimînin.
- `recv_batch` li ser rêza vala digelîne, heta ku aliyê din binivîse û wî derxîne; ji bo piştraskirina paş-pahe û bê-vegerandîya bê-xetî bikar tene.

Her du aliyên şandin û wergirtinê noise û derbasa MTU-yê pargirandinê dikin; beşa rastîn tenê li aliyê wergirtinê pargirandinê dike, cihgir bêtir tawîz e.

Wergirtina paka rasterast `PktMeta` ya aliyê şandinê dubare bikar tîne, tevî `net_id` û nîşanderê GSO, nîşanderên amûra rastîn nayên nûjenkirin. Testên ku li ser metadata ya navber-amûrî girêdayî in tenê ji bo cihgirê rast in.

Hejmara rêzên li her alî tam wekî `queue_cnt` e, lewma rewşa belavbûna pir-rêz tenê ji bo Linux nîşan dide; beşa rastîn a macOS û Windows tenê yek rêz vedike.

### Rûyê kontrolê

`MockTunCtl` di bîrê de MTU, navnîşana bîrûjuyî ya IPv6 û tabloya rêyê hê diparêze, dikare bi dem-basandî were xwendin ji bo piştraskirina bandora kontrola dînamîk. Ma'na bi beşa rastîn li hev dike:

- Yek navnîşan yek pêş-birê, yek pêş-birê armanc yek rê, jêbirîn li gorî navxweyî ye.
- Navnîşanên xeta-navxweyî, pir-birîn, loopback û nayê destnîşankirin `NotSupported` dide vegerandin.
- Jêbirîna navnîşanê çavkaniya jêhatî ya rêyên ve-girtî paşguh dike.
- `add_route` tenê dema metric cuda be rêzê diguherîne, wekî Linux û Windows; macOS rêza kevn diparêze, guhertina metric hewcedariya `sync_route_li` yek jêbirîn û yek zêdekirin heye.
- `del_route` li gorî pêş-birê armancê jê dike, wekî macOS û Windows; Linux li gorî armanc û metric e û tenê rêza wêneyê jê dike.
- Guhertina pêş-birê çavkaniya jêhatî na-paşguh dike, wekî macOS û Windows; Linux ew paşguh dike.
- `norm_route` li gorî Linux metric `0` dibe `1024`.

Cihgir qaîdeya berikandina metric a Linux digire, da ku heman destnîşankirin li ser sê beşan wekhev be; `del_addr` çavkaniya jêhatî ya rêyên ve-girtî paşguh dike, wekî Linux û macOS. Dema ku ma'na jêbirîna rêyê ya Linux a tund pêwîst be, cihgira amûrê di testên mux de bikar bîne.

Dema vekirinê, 10 bayên serînavê `vnet_hdr` û sînorê jorîn a hejmara rêzên 256 kontrol dibin, wekî Linux. `set_mtu` nirxa ji kêmîna IPv6 kêmtir an ji MTU ya dema vekirinê zêdetir red dike: pencereya wergirtina paka di dema vekirinê de hate diyarkirin, wekî amûra rastîn tenê bi veger vekirinê dikare berfireh bibe.

## Bikaranîn

Rêbaza jêrîn wekî `examples/pair_echo.rs` e: navnîşanek ji aliyekî re zêde dike, ji aliyê din yek paka IPv6/UDP dişîne, paşê li aliyê din wê digire û rûyê kontrolê xwendinê dadike.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Yek paka IPv6/UDP çêdike; amûra mimîkî tenê li ser serînavê IPv6 pargirandin û belavbûnê dike.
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

    // Aliyê din bi hashing-a pênc-şîyeya IPv6 hûrgulandinê dike, dema yek rêz be nehatî ku li ser vê rêzê bisekine.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "{sent} paka hatine şandin, {got} paka hatine wergirtin, berbarê yekem {} bay",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, navnîşan={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Rûyê interface

### `MockTunPair::new`

Li gorî destnîşankirinê du alî ava dike. Dema destnîşankirin bê-qanûn be, geometrîya wergirtinê di nav bloka havzûyê de nacihirê, serînavê `vnet_hdr` ji 10 bay kêm be, hejmara rêzên 0 an ji 256 zêdetir be, xeletî dide vegerandin, objeya nîma-avakirî bihêle.

### `MockSide`

Du qadên weşanî yên aliyekî: `ctl` rûyê kontrolê ye, `queue_li` rêzên li gorî `queue_idx` rêzkirî ne.

### `MockTunQueue::rx_len`

Hejmara paka ku niha li vê rêzê digelênin dide vegerandin. Test dikare berî ku `recv_batch` bigelêje, piştrast bibe ku rêz ne vala ye.

### `QUEUE_CAP`

Qebûlkeriya rêza wergirtina yekane, di 64 de sabit e.

### `MockTunCtl`

`TunCtl` pêk tîne, `name`, `if_idx`, `mtu`, `set_mtu`, zêdekirin û jêbirîna navnîşan û rêyê, xwendina dûbare, û `norm_route` peyda dike. Zêdekirin û jêbirîn her du idempotent in; `sync_addr_li` û `sync_route_li` bêyî rewşên taybet digelên.

## Girêdayî

- [itun_trait](https://crates.io/crates/itun_trait): amûr, rêz, rûyê kontrolê û peymana torê ya bîrûjuyî.
- [itun_pkt](https://crates.io/crates/itun_pkt): bloka havzûyê, parçebûna IPv6 û pargirandina noise.
- [hio](https://atomgit.com/net3/hio): bingeha vekirinê ya yek-hilo ya ku taybetmendiya `sync` peyda dike.

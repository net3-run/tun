# itun_mock

Emulator ng bidireksyonal na virtual network interface na hindi nangangailangan ng privilege.

Nag-uugnay ng dalawang virtual na link sa memory; walang kailangan ng admin privilege, kernel driver, o physical device upang i-run ang buong proseso ng packet reception, filtering, traffic splitting, backpressure, at control plane.

Angkop para sa unit test, sample, at benchmark suite; maaaring i-run din sa Miri.

## Pangunahring Kakayahan

### Magkakasong Endpoint

Ang `MockTunPair::new` ay nagbuuo ng dalawang dulo base sa `TunCfg`. Bawat dulo ay may sariling control plane at `queue_cnt` na queue; kung walang pangalan, ang dalawang dulo ay tinatawag na `mock0` at `mock1`; kung may nakapangalan, ang dalawang dulo ay nagbabahagi ng iisang pangalan dahil ginagamit ang iisang virtual na link.

Ang mga queue ay base sa `Rc<RefCell<..>>`, ang buong object ay `!Send`, na tugma sa single-threaded runtime na pinalitan nito; kailangan manatili sa thread na gumawa nito.

### Data Plane

Ang mga packet na ipinapadala sa isang dulo ay lumalampas muna sa sariling noise at MTU filtering ng dulong iyon, pagkatapos ay inilalagay sa isang queue sa kabaligtad base sa hash ng IPv6 five-tuple, na sumasalamin sa RSS behavior ng tunay na multi-queue network card.

Ang mga pool block ay direktang inililipat sa pagitan ng dalawang dulo; ang round-trip ay naglilipat lamang ng isang pointer, walang pag-copy ng payload bytes; kapag inilabas ng huling holder ng block, ibinalik ito sa orihinal na pool.

Bawat queue ay maaaring maglagay ng hanggang `QUEUE_CAP` (64) na packet:

- Ang `send_batch` ay tumatanggap lamang ng prefix na kasya at naka-route ayon sa sequence; kapag ang unang packet pa ay hindi kasya, binibigay ang 0, ang natitira ay nananatili sa batch.
- Ang `recv_batch` ay naghihintay sa empty queue hanggang sa may sulat at bangon mula sa kabaligtad; maaaring gamitin upang i-verify ang backpressure at cancellation safety.

Ang send at receive side ay magkasing-magna sa noise at over-MTU filtering; ang tunay na backend ay nag-filter lamang sa receive side, mas mahigpit ang mock.

Ang packet reception ay direktang gumagamit ng `PktMeta` ng sender, kasama ang `net_id` at GSO descriptor, hindi nagsimulate ng pag-rebuild ng descriptor sa tunay na device. Ang mga test na nakadepende sa cross-device metadata ay tutunay lamang sa mock.

Ang bilang ng queue sa bawat dulo ay eksaktong `queue_cnt`, kaya ang multi-queue traffic splitting case ay kumakatawan lamang sa Linux; ang tunay na backend ng macOS at Windows ay buksan lamang ang isang queue.

### Control Plane

Ang `MockTunCtl` ay pangangasiwaan ng MTU, virtual IPv6 address, at route table sa memory; maaaring i-read back sa real-time upang i-verify ang dynamic control effect. Ang semantics ay nakasama sa tunay na backend:

- Isang address, isang prefix; isang destination prefix, isang route; ang pag-delete ay epektibo base sa identity.
- Ang link-local, multicast, loopback, at unspecified na address ay nagbabalik ng `NotSupported`.
- Ang pag-delete ng address ay lumilikas ng preferred source ng pinned route.
- Ang `add_route` ay nagpapalit lamang ng entry kung magkaiba ang metric, na pareho sa Linux at Windows; ang macOS ay nananatili ang lumang entry, ang pagpapalit ng metric ay nangangailangan ng isang delete plus isang add sa `sync_route_li`.
- Ang `del_route` ay nag-delete base sa destination prefix, na pareho sa macOS at Windows; ang Linux ay base sa destination plus metric at nag-delete lamang ng snapshot entry.
- Ang pagbabago ng prefix ay hindi lumilinis ng preferred source, na pareho sa macOS at Windows; ang Linux ay lumilinis.
- Ang `norm_route` ay ayon sa Linux, ang metric `0` ay ginagawang `1024`.

Ang mock ay gumagamit ng metric folding rule ng Linux, upang ang iisang declaration ay magiging magkasing-semantics sa tatlong backend; ang `del_addr` ay lumilinis ng preferred source ng pinned route, na pareho sa Linux at macOS. Kung kailangan ng strict Linux route deletion semantics, gamitin ang device mock sa mux test.

Sa pag-open, iniview ang 10-byte header reservation ng `vnet_hdr` at ang queue count limit na 256, na pareho sa Linux. Tumatanggi ang `set_mtu` ng halagang mas mababa sa IPv6 minimum o mas mataas sa MTU noong buksan: ang receive window ay nakadecide na sa pag-open, na pareho sa tunay na device, maaaring palawakin lamang sa pag-reopen.

## Paggamit

Ang sumusunod na flow ay pareho sa `examples/pair_echo.rs`: idagdag ang address sa isang dulo, ipadala ang isang IPv6/UDP packet mula sa kabaligtad, pagkatapos tanggapin sa kabaligtad at i-read back ang control plane.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Buuan ang isang IPv6/UDP packet; ang mock device ay nag-filter at nag-split base sa IPv6 header lamang.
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

    // Ang kabaligtad ay inilalagay base sa hash ng IPv6 five-tuple; kung single queue, laging lalagay ito sa queue na ito.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Ipinadala {sent} na packet, tinanggap {got} na packet, unang payload {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, address={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interface

### `MockTunPair::new`

Nagbuuo ng dalawang dulo base sa configuration. Kung illegal ang config, ang receive geometry ay hindi kasya sa pool block, ang `vnet_hdr` header reservation ay menos ng 10 bytes, o ang queue count ay 0 o mas mataas sa 256, nagbabalik ng error, walang naiiwanang half-constructed object.

### `MockSide`

Dalawang public field ng isang dulo: `ctl` ang control plane, `queue_li` ang mga queue ayon sa `queue_idx`.

### `MockTunQueue::rx_len`

Nababawi ang bilang ng packet na kasagana na sa queue na ito. Maaaring i-verify ng test na hindi empty ang queue bago ang hang sa `recv_batch`.

### `QUEUE_CAP`

Ang capacity ng isang receive queue, nakatala sa 64.

### `MockTunCtl`

Ginagawa ang `TunCtl`, nagbibigay ng `name`, `if_idx`, `mtu`, `set_mtu`, pagdagdag at pagtanggal ng address at route pati read-back, at `norm_route`. Ang pag-add at pag-delete ay idempotent; ang `sync_addr_li` at `sync_route_li` ay nawawala nang walang special case.

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): contract para sa device, queue, control plane, at virtual network.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool block, IPv6 parsing, at noise filtering.
- [hio](https://atomgit.com/net3/hio): single-threaded wake primitive na ipinagkaloob ng `sync` feature.

# itun_mock

အခွင့်အာဏာမလို နှစ်ဘက်သွား virtual NIC emulator။

Memory ထဲတွင် virtual link နှစ်ကြောင်းကို ချိတ်ဆက်ပြီး၊ admin ခွင့်အာဏာ၊ kernel driver သို့မဟုတ် actual device မလိုဘဲ packet receiving, filtering, dispatching, backpressure နှင့် control plane ပြီးပြည့်စုံသော pipeline ကို run လုပ်နိုင်သည်။

Unit tests၊ examples နှင့် benchmark suite များအတွက် သင့်တော်ပြီး Miri အောက်တွင်လည်း run လုပ်နိုင်သည်။

## Core capabilities

### Paired endpoints

`MockTunPair::new` သည် `TunCfg` အရ နှစ်ဘက်ကို တည်ဆောက်သည်။ ဘက်တစ်ခုစီတွင် independent control plane နှင့် `queue_cnt` queues များရှိသည်။ နာမည်မသတ်မှတ်လျှင် နှစ်ဘက်ကို `mock0` နှင့် `mock1` ဟု သီးသန့်သတ်မှတ်ပြီး နာမည်သတ်မှတ်ပါက နှစ်ဘက်တူညီသော နာမည်ကို မျှဝေကြသည်၊ virtual link တစ်ကြောင်းတည်းကို ဖော်ပြသောကြောင့်။

Queues များသည် `Rc<RefCell<..>>` ပေါ်တွင် အခြာခံထားပြီး၊ object တစ်ခုလုံးသည် `!Send` ဖြစ်ကာ၊ ၎င်းအစားထိုးထားသော single-thread runtime နှင့် ကိုက်ညီသည့်အတိုင်း၊ ၎င်းကို ဖန်တီးထားသော thread တွင်သာ ကျန်ရှိရမည်။

### Data plane

ဘက်တစ်ဘက်သို့ ပို့သော packets များသည် အဆင်သင့် noise နှင့် MTU filter များကို ဖြတ်ပြီး၊ IPv6 5-tuple hash ဖြင့် အခြားဘက်၏ queue တစ်ခုသို့ dispatch လုပ်ပြီး၊ actual multi-queue NIC ၏ RSS behavior ကို ပုံမိုးသည်။

Pool blocks များကို အခြားဘက်အကြား တိုက်ရိုက် handover လုပ်ပြီး၊ round-trip တွင် pointer တစ်ခုတည်းကို move လုပ်ကာ payload bytes မသွန်ချောင်းပါ။ Block ၏ တနည်းတကျ holder မ free လျှင် original pool သို့ ပြန်သွားသည်။

Queue တစ်ခုလျှင် အများဆုံး `QUEUE_CAP` (64) packets များကို ဝတ်ဆင်နိုင်သည်-

- `send_batch` သည် အစီအစဉ်အရ route လုပ်ပြီး fit မှာဝင်သော prefix များကိုသာ လက်ခံသည်။ ပထမ packet တောင် fit မှာဝင်ရင် 0 ပြန်လှမ်းပြီး ကျန်များကို batch ထဲမှာ ရှိနေအောင် ထားသည်။
- `recv_batch` သည် empty queue တွင် suspend ဖြစ်ပြီး၊ အခြားဘက်မှ write လုပ်ကာ wake မတိုင်မီ အဆင်သင့်မရဘဲ၊ backpressure နှင့် cancellation safety ကို verify လုပ်ရန် အသုံးပြုနိုင်သည်။

Send နှင့် receive ဘက်နှစ်ခုလုံးတွင် noise နှင့် MTU over filter များကို လုပ်သည်။ Actual backend များသည် receive ဘက်တွင်သာ filter လုပ်ပြီး၊ mock သည် ပိုမိုတင်းကျပ်သည်။

Receive သည် sender ၏ `PktMeta` ကို တိုက်ရိုက် ပြန်အသုံးပြုပြီး၊ `net_id` နှင့် GSO descriptor များ ပါဝင်ကာ၊ actual device မှ descriptor များကို ပြန်တည်ဆောက်ခြင်း မမတက်ပါ။ Cross-device metadata ပေါ်တွင် အမှီခံသော tests များသည် mock တွင်သာ valid ဖြစ်သည်။

ဘက်တစ်ခုစီ၏ queue အရေအတွက်သည် `queue_cnt` နှင့် တိတိကျကျ တူညီသည်၊ ထို့ကြောင့် multi-queue dispatching cases များသည် Linux ကိုသာ ကိုယ်စားပြုသည်။ macOS နှင့် Windows ၏ actual backend များသည် queue တစ်ခုတည်းကိုသာ ဖွင့်သည်။

### Control plane

`MockTunCtl` သည် memory ထဲတွင် MTU၊ virtual IPv6 addresses နှင့် routing table များကို maintain လုပ်ပြီး၊ real-time ဖြင့် read-back လုပ်ကာ dynamic control effects များကို verify လုပ်နိုင်သည်။ Semantics သည် actual backend များနှင့် ကိုက်ညီသည်-

- Address တစ်ခုလျှင် prefix တစ်မျိုး၊ destination prefix တစ်ခုလျှင် route တစ်ခု၊ deletion သည် identity အရ effective ဖြစ်သည်။
- Link-local၊ multicast၊ loopback နှင့် unspecified addresses များအတွက် `NotSupported` ပြန်လှမ်းသည်။
- Address များကို delete လျှင် pinned routes ၏ preferred source များကို clear လုပ်သည်။
- `add_route` သည် metric မတူညီသည့်အခါသာ row ကို replace လုပ်သည်၊ Linux နှင့် Windows နှင့် ကိုက်ညီသည်။ macOS သည် old row ကို maintain လုပ်ပြီး metric ပြောင်းရန် `sync_route_li` တွင် delete တစ်ကြိမ်နှင့် add တစ်ကြိမ် လိုသည်။
- `del_route` သည် destination prefix အရ delete လုပ်သည်၊ macOS နှင့် Windows နှင့် ကိုက်ညီသည်။ Linux သည် destination နှင့် metric ပေါင်းဖြင့် နှင့် snapshot row များကိုသာ delete လုပ်သည်။
- Prefix ပြောင်းလဲခြင်းသည် preferred source များကို မclear လုပ်ပါ၊ macOS နှင့် Windows နှင့် ကိုက်ညီသည်။ Linux သည် clear လုပ်သည်။
- `norm_route` သည် Linux အရ metric `0` ကို `1024` ဟု fold လုပ်သည်။

Mock သည် Linux ၏ metric folding rules ကို adopt လုပ်ပြီး၊ declaration တစ်ခုတည်းကို backend သုံးခုတွင် compare လုပ်ရန် consistent ဖြစ်စေသည်။ `del_addr` သည် pinned routes ၏ preferred source များကို clear လုပ်သည်၊ Linux နှင့် macOS နှင့် ကိုက်ညီသည်။ Strict Linux route deletion semantics လိုချင်ပါက mux tests ထဲရှိ device mock ကို အသုံးပြုပါ။

Open လုပ်သောအခါ `vnet_hdr` ၏ 10-byte header reservation နှင့် queue count upper limit 256 ကို validate လုပ်သည်၊ Linux နှင့် ကိုက်ညီသည်။ `set_mtu` သည် IPv6 minimum နှင့် open သောအခါ MTU ထက် ကျသော/လွန်သော values များကို reject လုပ်သည်- receive window သည် open သောအခါ တွက်ချက်ပြီး၊ actual device များအတိုင်း reopen လုပ်ပြီး expand လုပ်နိုင်သည်။

## Usage

အောက်ပါ flow သည် `examples/pair_echo.rs` နှင့် ကိုက်ညီသည်- ဘက်တစ်ဘက်သို့ address များ ထည့်၊ အခြားဘက်မှ IPv6/UDP packet တစ်ခု ပို့၊ အခြားဘက်တွင် receive လုပ်ပြီး control plane ကို read-back လုပ်သည်။

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// IPv6/UDP packet တစ်ခု တည်ဆောက်သည်။ Mock device သည် IPv6 header တွင့် filter နှင့် dispatch လုပ်သည်။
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

    // အခြားဘက်သည် IPv6 5-tuple hash ဖြင့် dispatch လုပ်ပြီး၊ single-queue တွင် ထို queue တွင်သာ သွားတတ်သည်။
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "{sent} packets ပို့သည်၊ {got} packets လက်ခံသည်၊ ပထမ payload {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}၊ address={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interface

### `MockTunPair::new`

Configuration အရ နှစ်ဘက်ကို တည်ဆောက်သည်။ Configuration မမှန်ခြင်း၊ receive geometry မ pool block ထဲဝင်ခြင်း၊ `vnet_hdr` ၏ header reservation မ 10 bytes မပြည့်ခြင်း၊ queue count 0 သို့မဟုတ် 256 ထက် များခြင်း တို့တွင် error ပြန်လှမ်းပြီး half-built object များ မရှိအောင် လုပ်သည်။

### `MockSide`

ဘက်တစ်ဘက်၏ public fields နှစ်ခု- `ctl` သည် control plane ဖြစ်ပြီး၊ `queue_li` သည် `queue_idx` အရ sort လုပ်ထားသော queues များဖြစ်သည်။

### `MockTunQueue::rx_len`

ဤ queue တွင် ယခု waitingနေသော packet အရေအတွက်ကို ပြန်လှမ်းသည်။ Tests များသည် `recv_batch` suspend မတိုင်မီ queue မ empty ဖြစ်ကြောင်း confirm လုပ်နိုင်သည်။

### `QUEUE_CAP`

Single receive queue ၏ capacity၊ 64 fixed ဖြစ်သည်။

### `MockTunCtl`

`TunCtl` ကို implement လုပ်ပြီး၊ `name`၊ `if_idx`၊ `mtu`၊ `set_mtu`၊ addresses နှင့် routes များ၏ add/remove နှင့် read-back၊ နှင့် `norm_route` ကို ပေးသည်။ Add/remove များသည် idempotent ဖြစ်ပြီး၊ `sync_addr_li` နှင့် `sync_route_li` သည် special cases မလိုဘဲ converge လုပ်နိုင်သည်။

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait) - Device၊ queues၊ control plane နှင့် virtual network contracts။
- [itun_pkt](https://crates.io/crates/itun_pkt) - Pool blocks၊ IPv6 parsing နှင့် noise filtering။
- [hio](https://atomgit.com/net3/hio)：`sync` feature မှ ပေးထားသော single-threaded wakeup primitive။

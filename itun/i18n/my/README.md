# itun

[hio](https://atomgit.com/net3/hio) ပေါ်တွင် အခြေခံထားသော cross-platform IPv6 virtual NIC façade library။

လုပ်ငန်း code မှ Linux, macOS နှင့် Windows ၏ kernel interface ကွာခြားချက်များကို ခြားထားပြီး core-bound TX/RX loop၊ single-core packet pool၊ runtime address နှင့် route control၊ virtual NIC တစ်ခုဖြင့် virtual network ယောက်များစွာကို သယ်ဆောင်နိုင်စွမ်းတို့ကို ထောက်ပံ့သည်။

network၊ tunnel နှင့် transport protocol implementation တွေအတွက် crate ဤကိုသာ ကြုံမယ်၊ platform backend ကို တိုက်ရိုက် ရွေးချယ်စရာ မလိုပါ။

## Performance benchmark

${ ./bench.md }

## Module structure

- [itun_trait](https://crates.io/crates/itun_trait) ကို အသုံးပြု၍ IPv6 device control၊ dynamic address/route change၊ `TunQueue` နှင့် `Vnet` async contract။
- [itun_pkt](https://crates.io/crates/itun_pkt) ကို အသုံးပြု၍ zero-init single-core `PktPool` (default 128-byte head reserve နှင့် 32-byte tail reserve)၊ IPv6 parse filter၊ RFC 1071 checksum နှင့် GRO/GSO engine။
- [itun_linux](https://crates.io/crates/itun_linux) ကို အသုံးပြု၍ `IFF_MULTI_QUEUE` per-core independent queues၊ `IFF_VNET_HDR` TCP/UDP GSO/GRO offload၊ `AF_NETLINK` control နှင့် `IFA_F_NODAD`။
- [itun_mac](https://crates.io/crates/itun_mac) ကို အသုံးပြု၍ `utun` နှင့် `recvmsg_x` / `sendmsg_x` bulk vectorized TX/RX၊ BSD `ioctl` / `PF_ROUTE`။
- [itun_win](https://crates.io/crates/itun_win) ကို အသုံးပြု၍ Wintun shared memory ring ကို IOCP wait packet နဲ့ ချိတ်ဆက်၊ IP Helper ကို `DadTransmits = 0` ဖြင့် configure။
- [itun_mock](https://crates.io/crates/itun_mock) ကို အသုံးပြု၍ privilege မရှိသော deterministic bidirectional mock NIC။
- [itun_mux](https://crates.io/crates/itun_mux) ကို အသုံးပြု၍ prefix overlap check table၊ minimum control delta နှင့် single-core flow cache distributor (default `mux` feature ဖြင့် enable)။
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup) ကို အသုံးပြု၍ cross-platform privilege escalation နှင့် system service၊ dynamic library နှင့် executable file hot upgrade supervision နှင့် old version async reclamation (`hot` feature ဖြင့် enable)။

platform backend များကို compile-time alias `PlatCtl`, `PlatQueue`, `open_plat` ဖြင့် ရွေးချယ်ပြီး packet path နှင့် control path တွေထဲမှာ `dyn` dispatch မပါဝင်ပါ။

## hio နဲ့ ဆက်နွယ်မှု

runtime၊ channel နှင့် signal processing ကို [hio](https://atomgit.com/net3/hio) မှာ ပေါင်းစပ်ပြီး၊ block allocation ကို [hio_buf](https://crates.io/crates/hio_buf) မှာ ပေါင်းစပ်ထားသည်။

crate ဤက hio ၏ `chan` နှင့် `signal` feature များကို ဖွင့်သည်-

- `CtlHandle` က `hio::chan` ၏ lock-free MPMC channel နှင့် one-shot reply unit ကို အသုံးပြုပြီး control command များကို core မည်သည့်တစ်ခုမဆိုမှ device core သို့ ပို့သည်။
- `stop::ctrl_c` က `hio::signal` ၏ one-shot shutdown observer ကို အသုံးပြုပြီး process signal backend နှင့် latch တစ်ခုတည်းကို ပါဝင်စေသည်။

platform backend တိုင်းက `watch` feature ကို ဖွင့်ပြီး `hio::watch::wait_raw_fd` ဖြင့် TUN descriptor၊ control socket သို့ Wintun event ready ဖြစ်တဲ့အထိ wait လုပ်ပြီး idle polling မလုပ်ပါ။

business code မှာ `itun` ကိုသာ ကြုံမယ်၊ hio platform driver ကို တိုက်ရိုက် ရွေးချယ် သို့မဟုတ် configure စရာ မလိုပါ။

## Running method

`run_pinned` က `&TunCfg` နှင့် index ဖြင့် virtual network ဖန်တီးတဲ့ closure ကို ခံယူ၊ `serve_local` က ဖွင့်ပြီးသား queue, control plane, packet pool နှင့် virtual network တစ်ခုကို ခံယူသည်။

### `serve_local`

current thread က queue တစ်ခုကို တစ်ရပ်တည်း ကိုင်ပြီး TX/RX တွေကို တစ်လှည့်တည်း မှာ ဖျက်သွင်းအောင် လုပ်သည်၊ single-core forwarding၊ testing သို့မဟုတ် caller က thread ကို ကိုယ်တိုင် manage လုပ်တဲ့ scenario အတွက် သင့်တော်သည်။

control channel က core တစ်ခုပေါ်မှာ concurrent drive လုပ်သဖြင့် local သို့ cross-core ပို့တဲ့ control command များက control core ကို wake လုပ်ပြီး timed polling မမီပါ။

### `run_pinned`

`queue_cnt` ဖြင့် core-binding ဖြင့် run လုပ်သည်။ core တိုင်းရဲ့ virtual network က closure က index ဖြင့် ဖန်တီး၊ closure က နှစ်ကြိမ် call မယ်- device ဖွင့်မီ `Vnet::spec` ကိုသာ ပြီတင်ပြီး geometry မရောက်တဲ့ network ကို reject လုပ်၊ ပြီးရင် core ပေါ်မှာ အမှို run instance ကို ဖန်တီးမယ်။ constructor မှာ exclusive resource မကိုင်ရဘူး၊ probe instance က ချက်ချင်း drop လုပ်မယ်။

queue count နှင့် core count ၏ correspondence-

- backend မှာ queue count က core count နဲ့ တူတဲ့အခါ core တိုင်း queue တစ်ခုကို တစ်ရပ်တည်း ကိုင်ပြီး device ကို တိုက်ရိုက် drive လုပ်သည်။
- backend က queue တစ်ခုတည်း expose လုပ်တဲ့အခါ (`utun`၊ Wintun)၊ core 0 က device ကို ကိုင်ပြီး flow hash ဖြင့် packet များကို core တွေအနည်းငယ်သို့ fan out လုပ်သည်။
- queue count က core count မဟုတ်ဘဲ 1 မဟုတ်တဲ့အခါ (0၊ သို့ queue တစ်ခုထက်ပိုပြီး core count နဲ့ မတူ) backend က unsupported လို့ သတ်မှတ်ပြီး error တင်သွင်း၊ queue များကို core များအနည်းငယ်သို့ စိတ်ကြီးစွာ split လုပ်တာ မဟုတ်ပါ။

fan-out routing key က unidirectional 5-tuple hash ဖြစ်ပြီး connection တစ်ခုရဲ့ direction နှစ်ခုက core မတူတူ သို့ရောက်မယ်၊ ဒါကြောင့် per-flow state က direction ဖြင့် ခွဲရမယ်။

fan-out path channel full ဖြစ်တဲ့အခါ NIC drop ပုံစံနဲ့ drop လုပ်ပြီး control core ကို block မလုပ်။ Upstream reply တစ် batch နဲ့ `64 - 64/(core count + 1)` သာ သုံးပြီး core ကိုယ်တိုင်ရဲ့ outlet အတွက် space ကို ချန်လှန်ထားမယ်။

direct connection, fan-out owner နှင့် worker core ၏ outlet တွေက RX/downstream concurrent polling နဲ့ တွဲနေသလို- `poll_tun_tx` က `Pending` သီလာရင် RX နှင့် shutdown response ဆက်လုပ်နိုင်မယ်၊ cancellable ဖြစ်ရမယ်။ `Ok(0)` ပြန်ရင် RX, reply သို့ downstream event မျိုးရဲ့ event တိုင်းအထိ ဖြစ်မှ ထပ် poll မယ်။

### Geometry check

RX buffer geometry က `TunCfg` ဖြင့် ချွေတာ၊ `Vnet::spec` က နည်းတာတင် ရောင်းနိုင်သည်။ head reserve, tail reserve သို့ MTU က config value ထက် ပိုရင် `run_pinned` က device ဖွင့်မီ network ကို reject လုပ်၊ ပိုဆေးတဲ့ block ကို ပေးမလို့ မဟုတ်ပါ။

`serve_local` မှာ `TunCfg` မရ၊ comparison ဒီလောက် က caller က ထမ်းမယ်။

### Shutdown နှင့် Error

core မည်သည့်တစ်ခုပဲ နုတ်ပြီး (error သို့ stop) ရင် core များအနည်းငယ်ကို stop ဖြန့်သည်၊ direct connection နှင့် fan-out behavior တူသည်။

ဘာသာပဲ နုတ်ပြီး ပြန်တဲ့အခါ index အသွယ်ဆုံး failure core ၏ error ကို ပြန်သည်၊ time အလိုက် ရှေးဆုံး core မဟုတ်ဘူး၊ `Closed` က fallback တင်၊ real error ရှိရင် real error ပြန်မယ်။

`run_pinned` မှာ stop parameter မရှိ၊ stop source က ဘယ်တော့မှ complete မဖြစ်၊ ဒါကြောင့် error ဖြင့်သာ နုတ်မယ်။ clean shutdown လိုရင် `run_pinned_with_stop` ကို သုံး၊ နုတ်ပြီး core တိုင်းက normal `on_detach` ကို ပြီး `Ok(())` ပြန်မယ်။

## Graceful shutdown

`run_pinned_with_stop` က stop factory ကို ခံယူသည်။ factory က core တိုင်းကို တစ်ကြိမ် call မယ်၊ ဒါပေမယ့် **မည်သည့်** future တစ်ခုမဆို complete ဖြစ်ရင် runner က stop event ကို core များအနည်းငယ်သို့ broadcast လုပ်မယ်၊ `Notify::notify_one` ၏ storage permit က "မသေးပဲ poll" နေရာကို cover လုပ်နိုင်ပြီး၊ `notify_waiters` က waiter မရှိတဲ့အခါ event ကို လွတ်စေမယ်။

`itun::stop::ctrl_c` က Ctrl+C ပထမဆုံးမှာ complete ဖြစ်မယ်၊ Unix တွေမှာ `SIGTERM` နှင့် တစ်ပြိုင်နက် လာမယ်။ hio runtime ထဲမှာ ပထမ poll ဖြစ်မှ arm လုပ်၊ signal backend မရှိတဲ့ backend များက future ကို ဘယ်တော့မှ pending ထား၊ device ကို ဆက်လုပ်ပြီး signal infrastructure မရှိတာကို silent shutdown ပြောင်းမလုပ်ပါ။

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // factory က core တိုင်းကို တစ်ကြိမ် call မယ်၊ future တစ်ခုမဆို complete ဖြစ်ရင် core များအနည်းငယ်ကို stop လုပ်မယ်။
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

control plane က control handle ကို ကိုင်တဲ့ core တွေထဲမှာ တင်ရှိမယ်။ core ဒါက command ကို process ဆက်လုပ်၊ core များအနည်းငယ်ရဲ့ `on_detach` ပြီးမှ ရပ်မယ်၊ port close wait က 5 second limit ရှိ၊ ဒါကြောင့် core တိုင်း detach ထဲမှာ address နှင့် route ကို နုတ်နိုင်မယ်။ ဒါပေမယ့် call ပြန်ရမှာက core တိုင်းရဲ့ future ပြီးသားလားလို့ မြှောက်၊ network ကိုယ်တိုင် ဘယ်တော့မှ ပြန်မရင် cancel မလုပ်ပါ။

`serve_local` က `stop` future ကိုလည်း ခံယူမယ်။ complete local mock shutdown example က `examples/ctrl_c.rs` မှာ။

render loop ထဲမှာ poll လုပ်ရမယ်၊ future မ wait သင့်ရင် [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) ၏ `CtrlC` latching ကို သုံး-

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio runtime ထဲမှာ Ctrl+C နှင့် Unix SIGTERM ကို arm လုပ်။
  if !sig.watch_shutdown() {
    // current thread က hio runtime ထဲမဟုတ်၊ signal မarm။
    return;
  }
  loop {
    // render frame တစ်ခု၊ frame တိုင်း atomic read တစ်ကြိမ်တင်၊ future ဖန်တီးမယ် မဟုတ်။
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` နှင့် `hio_ctrl_c` က signal backend တစ်ခုတည်းကို ပါဝင်စေသလို၊ `watch` / `watch_shutdown` မcall ပါရင် latching ကိုယ်တိုင်က process handler install မလုပ်၊ global side effect မဖြစ်မယ်။

## Dynamic control

entry များတိုင်းက clone-able `CtlHandle` ကို virtual network ထဲသို့ ပေးမယ်။ downstream task များက device running အတွင်း virtual IPv6 address နှင့် route ကို ဖြည့်/ချွတ်၊ သို့မဟုတ် MTU ကို tune လုပ်နိုင်မယ်။

handle က command တစ်ခု submit လုပ်ပြီး control core apply လုပ်တဲ့အထိ wait၊ lock-free တစ်လျှောက်၊ command ကိုယ်တင် move လုပ်ပြီး queue က expand ဖြစ်မှ allocate လုပ်မယ်။

- already finished run အတွက် ဖန်တီးထားတဲ့ handle များက `Closed` ကို ပြန်မယ်။
- runner က control service ကို မဆွဲသေးတမ်းမှာ ဖန်တီးထားတဲ့ handle များက run နောက်တစ်ခုအထိ wait လုပ်မယ်၊ control core အလုပ်လုပ်တဲ့အချိန်က ဒါကိုယ်တိုင်ဖြစ်လို့။
- control service က run ပြီးသလို current generation ကို close လုပ်ပြီး empty new generation ကို ဖွင့်၊ race မှာ late submission တွေကလည်း `Closed` ရ၊ response မပေးဘဲ မဟုတ်ပါ။

## Usage demo

### Custom virtual network နှင့် dynamic control

`Vnet` ကို implement လုပ်ပြီး kernel ထဲက IPv6 packet များကို process၊ `CtlSink` ကို သုံးပြီး runtime ထဲမှာ address, route, MTU ဖြည့်/ချွတ်-

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // attach မှာ initial virtual IPv6 address များကို မှတ်သား။
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // reserve tail ထဲမှာ in-place encapsulation marker ထည့်၊ payload data ကို move မလုပ်။
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // first packet မှာ address, route, MTU ကို တစ်ကြိမ်တင် ထည့်၊ batch နောက်တစ်ခုမှာ system call မထပ်မယ်။
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

complete runnable example က `examples/echo_mock.rs` မှာ။

### Local run

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` က `itun::mock` ထဲမှာ၊ crate root မှာ re-export မရှိ၊ `CtlServer`, `serve_local`, `run_pinned_with_stop` များက `itun` root မှာ တိုက်ရိုက် import လုပ်။

### Multiple virtual network များကို single NIC ကို သုံးတဲ့ dispatch

default enable `mux` module က `ClaimTable` ဖြင့် prefix overlap ကို check လုပ်ပြီး minimum control delta ဖြန့်၊ `MuxRouter` ဖြင့် flow cache ဖြင့် virtual network များသို့ dispatch လုပ်-

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // third parameter က device ကိုယ်တိုင်ရဲ့ MTU၊ MTU များသတ်မှတ်တဲ့ network နောက်ဆုံး detach မှာ use လို့ restore လုပ်မယ်။
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

complete example က `examples/mux_demo.rs` မှာ။

## Interface

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

current core ပေါ်မှာ queue တစ်ခုနဲ့ virtual network တစ်ခုကို drive လုပ်။ ပထမဆုံး `Vnet::spec` က pool block ဖြင့် သယ်ဆောင်နိုင်လားကို check၊ network ကို attach၊ TX/RX ခွေ့နိုင်း၊ stop သို့ error ပြီးရင် `on_detach` run လုပ်။ loop failure ကို အလိုက်တင် ပြ၊ သို့မဟုတ် detach failure ပြမယ်။

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

`queue_cnt` ဖြင့် core-binding run၊ core တိုင်း virtual network တစ်ခု။ `Placement` က CPU ကို ရွေး၊ default physical performance core တွေကို အသေးတင်။ stop source မရှိရင် device error သို့ fan-out worker core ပြီးမှ ပြန်မယ်။

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

`run_pinned` နဲ့ တူ၊ ဒါပေမယ့် core တိုင်း stop future တစ်ခုရ၊ မည်သည့်တစ်ခုမဆို complete ဖြစ်ရင် stop broadcast၊ `Ok(())` ဖြင့် ပြီး။ core count, topology နှင့် geometry ကို device ဖွင့်မီ check လုပ်မယ်။

### `CtlServer::new`

open ဖြစ်နေတဲ့ sync device control handle ကို wrap လုပ်။ device core တိုင်းမှာ service instance တစ်ခုတင်ရှိသင့်။

### `CtlServer::handle`

current control generation ကို ချိန်ညှိထားတဲ့ `CtlHandle` ကို ဖန်တီး။ run ပြီးရင် handle က submit လုပ်တဲ့အခါ `Closed` ပြန်၊ run မစမီ ဖန်တီးထားတဲ့ handle များက run နောက်တစ်ခုအထိ wait လုပ်မယ်။

### `CtlServer::ctl`

service ကိုယ်တိုင်ရဲ့ sync device handle ကို borrow၊ run မီ configure သို့ run ပြီးနောက် read back အတွက် သုံးနိုင်။

### `CtlHandle`

`CtlSink` ကို implement၊ `'static + Send + Sync + Clone`။ `submit` က `CtlCmd` ကို lock-free queue ထဲသို့ submit လုပ်ပြီး control core apply ပြီးမှ complete၊ address, route နှင့် MTU shortcut methods က `CtlSink` က ပေးမယ်။

### `stop::ctrl_c`

Ctrl+C ပထမကြိမ်ကို wait၊ Unix တွေမှာ `SIGTERM` နှင့် တစ်ပြိုင်နက် wait။ `run_pinned_with_stop` ၏ factory သို့ `serve_local` ၏ stop future အဖြစ် သုံး။ signal backend မရှိရင် ဘယ်တော့မှ pending။

### `open_plat`

target platform နဲ့ device ကို ဖွင့်ပြီး `(PlatCtl, Vec<PlatQueue>)` ပြန်။ Linux က interface ကို up လုပ်၊ macOS က queue ဖွင့်ပြီး name ဖြင့် control plane ဖန်တီး၊ Windows က Wintun adapter နှင့် session ကို ဖွင့်/ဖန်တီး။

### `PlatCtl` / `PlatQueue`

compile-time ရွေးထားတဲ့ platform control handle နှင့် queue type- Linux က `LinuxTunCtl` / `LinuxTunQueue`၊ macOS က `MacTunCtl` / `MacTunQueue`၊ Windows က `WinTunCtl` / `WinTunQueue`။ နှစ်ခုလုံးက `TunCtl` နှင့် `TunQueue<Batch = PktBatch>` ကို implement လုပ်သည်။

### `Error`

facade layer error- `Tun(TunError)` က contract failure ကို forward၊ `Io(std::io::Error)` က runtime သို့ device OS failure ကို forward။

### `Result`

`Result<T>` က `std::result::Result<T, Error>` ၏ alias၊ `serve_local`, `run_pinned` နှင့် `run_pinned_with_stop` များက ဒါကို သုံးသည်။

## Optional features

- `mux` (default)- `itun_mux` ကို `itun::mux` အဖြစ် re-export၊ NIC တစ်ခုဖြင့် virtual network ယောက်များစွာကို သယ်ဆောင်။
- `mock`- `itun_mock` ကို `itun::mock` အဖြစ် re-export၊ privilege မရှိတဲ့ test device ကို ပေး။ `MockTunPair` က ဒီနေရာမှသာ import လုပ်နိုင်။
- `hot`- `elev` ကို အတူတကွ re-export၊ `hotup` ကို `itun::hot` အဖြစ်၊ `hotup::abi` ကို `itun::abi` အဖြစ် re-export၊ privilege escalation, system service, dynamic library နှင့် executable file hot upgrade အတွက်။
- `full`- `mux`, `hot` နှင့် `mock` ကို တစ်ပြိုင်နက် enable။

## စွမ်းဆောင်ရည် စမ်းသပ်မှု အသေးစိတ်

${ ./bench/detail.md }

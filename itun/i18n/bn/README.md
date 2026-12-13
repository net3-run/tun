# itun

[hio](https://atomgit.com/net3/hio)-এর উপর ভিত্তি করে একটি cross-platform IPv6 ভার্চুয়াল নেটকার্ড ফ্যাসেড লাইব্রেরি।

Linux, macOS ও Windows-এর kernel interface পার্থক্য ব্যবসায়িক কোড থেকে লুকিয়ে রাখে; core-এ বন্ধ rx/tx loop, single-core packet pool, runtime address ও route নিয়ন্ত্রণ, এবং একটি ভার্চুয়াল নেটকার্ড থেকে একাধিক ভার্চুয়াল নেটওয়ার্ক সহন করার ক্ষমতা প্রদান করে।

network, tunnel ও transport protocol implementation-এর জন্য কেবল এই crate-এর উপর নির্ভর করলেই হয়, platform backend সরাসরি নির্বাচন করার প্রয়োজন নেই।

## পারফরম্যান্স মূল্যায়ন

${ ./bench.md }

## মডিউল গঠন

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 ডিভাইস নিয়ন্ত্রণ, গতিশীল address/route পরিবর্তন, `TunQueue` ও `Vnet` অ-সংকলনীয় চুক্তি।
- [itun_pkt](https://crates.io/crates/itun_pkt): zero-clear single-core `PktPool` (ডিফল্ট 128 বাইট header reserve ও 32 বাইট trailer reserve), IPv6 parse ও filter, RFC 1071 checksum ও GRO/GSO engine।
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` প্রতি core-এ স্বাধীন queue, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, `AF_NETLINK` নিয়ন্ত্রণ ও `IFA_F_NODAD`।
- [itun_mac](https://crates.io/crates/itun_mac): `utun` সহ `recvmsg_x` / `sendmsg_x` batch vectorized rx/tx এবং BSD `ioctl` / `PF_ROUTE`।
- [itun_win](https://crates.io/crates/itun_win): Wintun shared memory ring দিয়ে IOCP-এ প্যাকেট অপেক্ষা, IP Helper-এ `DadTransmits = 0` কনফিগার।
- [itun_mock](https://crates.io/crates/itun_mock): привилегияবিহীন নির্ধারিত দ্বিমুখী সিমুলেটেড নেটকার্ড।
- [itun_mux](https://crates.io/crates/itun_mux): prefix overlap validation table, ন্যূনতম control increment ও single-core flow cache distributor (ডিফল্টভাবে `mux` feature-এর সাথে সক্রিয়)।
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): cross-platform privilege escalation ও system service, dynamic library ও executable file hot upgrade supervision এবং পুরনো সংস্করণের async reclaim (`hot` feature-এর সাথে সক্রিয়)।

Platform backend compile-time alias `PlatCtl`, `PlatQueue`, `open_plat` দ্বারা নির্বাচিত; packet path ও control path-এ `dyn` dispatch নেই।

## hio-এর সাথে সম্পর্ক

runtime, channel ও signal processing ইতিমধ্যে [hio](https://atomgit.com/net3/hio)-তে একীভূত, packet block allocation [hio_buf](https://crates.io/crates/hio_buf)-এ একীভূত।

এই crate-এ hio-এর `chan` ও `signal` feature সক্রিয় করা হয়েছে:

- `CtlHandle` `hio::chan`-এর lock-free MPMC channel ও one-shot reply unit ব্যবহার করে যেকোনো core থেকে device core-এ control command পাঠায়।
- `stop::ctrl_c` `hio::signal`-এর one-shot shutdown observer ব্যবহার করে, process signal backend-এর সাথে একই latch শেয়ার করে।

প্রতিটি platform backend নিজস্বভাবে `watch` feature সক্রিয় করে, `hio::watch::wait_raw_fd` দিয়ে TUN descriptor, control socket বা Wintun event ready হওয়া পর্যন্ত অপেক্ষা করে, idle polling করে না।

ব্যবসায়িক কোড কেবল `itun`-এর উপর নির্ভর করে, hio-এর platform driver সরাসরি নির্বাচন বা কনফিগার করার প্রয়োজন নেই।

## runtime ব্যবহার

`run_pinned` `&TunCfg` এবং একটি "index অনুসারে ভার্চুয়াল নেটওয়ার্ক তৈরি" closure গ্রহণ করে; `serve_local` ইতিমধ্যে খোলা queue, control plane, packet pool এবং একটি ভার্চুয়াল নেটওয়ার্ক গ্রহণ করে।

### `serve_local`

বর্তমান thread একটি queue-এর একান্তিক; rx/tx একই round-এ ইন্টারলিভ হয়, single-core forwarding, testing বা caller নিজে thread ম্যানেজ করার ক্ষেত্রে উপযোগী।

control channel একই core-এ concurrentভাবে drive হয়, তাই local বা cross-core submitted control command control core-কে wake করে, scheduled polling-এর ওপর নির্ভর করে না।

### `run_pinned`

`queue_cnt` অনুযায়ী core-bind করে runtime। প্রতিটি core-এর ভার্চুয়াল নেটওয়ার্ক closure দ্বারা index অনুসারে তৈরি হয়; closure দুইবার কল হয়: device খোলার আগে শুধু `Vnet::spec` পড়ে geometry ফিট না হলে reject করে, তারপর সেই core-এ প্রকৃত running instance তৈরি করা হয়। constructor exclusive resource claim করতে পারবে না, কারণ probe instance সাথে সাথে ত্যাগ করা হয়।

queue সংখ্যা ও core সংখ্যার সম্পর্ক:

- backend-এর ফেরত queue সংখ্যা core সংখ্যার সমান হলে, প্রতিটি core একটি queue-এর একান্তিক থাকে, device সরাসরি drive করে।
- backend কেবল একটি queue expose করলে (`utun`, Wintun), 0 নম্বর core device ধরে রাখে, এবং flow-এর hash অনুসারে packet বাকি core-এ fan-out করে।
- queue সংখ্যা core সংখ্যার সমান নাও হতে পারে এবং 1ও না (0, বা একের বেশি কিন্তু core সংখ্যার সমান নয়) — backend unsupported মনে করা হয়, সরাসরি error দেওয়া হয়, বাকি queue-গুলো multiple core-এ hard-split করা হয় না।

fan-out-এর routing key one-directional five-tuple hash; একই connection-এর দুই direction ভিন্ন core-এ পৌঁছায়, তাই per-flow state direction অনুসারে আলাদা রাখতে হয়।

fan-out path-এ channel full হলে NIC drop হিসেবে handle করা হয়, control core block হয় না। uplink reply প্রতি batch-এ সর্বোচ্চ প্রায় `64 - 64/(core_sankhya+1)` নিয়ে, নিজ core-এর নিজ outlet-এর জন্য জায়গা রাখা হয়।

direct, fan-out owner ও worker core-এর outlet rx/downlink-এর সাথে concurrent polling করে: `poll_tun_tx` দীর্ঘ সময় `Pending` থাকা অবস্থায়ও packet receive ও shutdown respond করা যায়; এটি cancelable হতে হবে। `Ok(0)` ফেরত দেওয়ার পর, পরবর্তী rx, reply বা downlink event পর্যন্ত অপেক্ষা করে নতুন করে poll হয়।

### geometry validation

rx buffer-এর geometry `TunCfg` দ্বারা নির্ধারিত, `Vnet::spec` কম চাইতে পারে। header reserve, trailer reserve বা MTU config মানের বেশি হলে, `run_pinned` device খোলার আগেই network reject করে, প্রতিশ্রুতির চেয়ে কম block দেবে না।

`serve_local` `TunCfg` পায় না, এই comparison caller-এর দায়িত্বে।

### shutdown ও error

যেকোনো core শেষ হলে (error বা stop) বাকি core-কে stop broadcast করা হয়, direct ও fan-out আচরণ একই।

সব শেষ হলে index-এ সর্বনিম্ন failed core-এর error ফেরত দেওয়া হয়, সময়-এ সবচেয়ে পুরনোটি নয়; `Closed` শুধু fallback হিসেবে, প্রকৃত error থাকলে প্রকৃত error ফেরত দেওয়া হয়।

`run_pinned` নিজে stop parameter নেয় না, stop source কখনো complete হয় না, তাই শুধু error-এ শেষ হয়। clean shutdown দরকার হলে `run_pinned_with_stop` ব্যবহার করুন, শেষ হলে প্রতিটি core স্বাভাবিক `on_detach` করে এবং `Ok(())` ফেরত দেয়।

## graceful shutdown

`run_pinned_with_stop` একটি shutdown factory গ্রহণ করে। factory প্রতি core-এ একবার কল হয়, কিন্তু **যেকোনো** future complete হলে runner বাকি core-কে stop event broadcast করে; `Notify::notify_one`-এর stored permit "এখনো poll হয়নি" window কভার করার যথেষ্ট, কিন্তু `notify_waiters`-এ waiter না থাকলে event হারিয়ে যায়।

`itun::stop::ctrl_c` প্রথম Ctrl+C-এ complete হয়, Unix-এ `SIGTERM`-এও প্রতিক্রিয়া দেখায়। এটি hio runtime-এ প্রথম poll-এ armed হয়; signal arm করার capability নেই এমন backend future-কে চিরকাল pending রাখে, ফলে device চালু থাকে, signal infrastructure-এর অভাবকে silent shutdown-এ পরিণত করে না।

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
  // factory প্রতি core-এ একবার কল হয়; যেকোনো future complete হলে সব core stop হয়।
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

control plane শুধু control handle-ধারী core-তে থাকে। এই core বাকি core-এর `on_detach` শেষ না হওয়া পর্যন্ত command process করে; port close-র জন্য 5 সেকেন্ড limit আছে, তাই প্রতিটি core detach-এ address ও route পরিষ্কার করতে পারে। কিন্তু function return এখনো প্রতিটি core-এর future-এর শেষ হওয়া-তে নির্ভর করে, network নিজে কখনো return না করলে তা force-cancel করা হয় না।

`serve_local`-ও `stop` future গ্রহণ করে। সম্পূর্ণ local simulation shutdown example `examples/ctrl_c.rs`-এ দেখুন।

render loop-এ poll করতে হবে কিন্তু future-তে অপেক্ষা করতে হবে না, তাহলে [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)-এর `CtrlC` latch ব্যবহার করুন:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio runtime-এ Ctrl+C ও Unix SIGTERM arm করা।
  if !sig.watch_shutdown() {
    // বর্তমান thread hio runtime-এর ভিতরে নেই, signal arm হয়নি।
    return;
  }
  loop {
    // একটি frame render করা; প্রতি frame-তে একবার atomic read, future তৈরি হয় না।
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ও `hio_ctrl_c` একই signal backend শেয়ার করে। `watch` / `watch_shutdown` কল না করা পর্যন্ত, latch ধারণ নিজে process handler install করে না, global side-effectও উৎপন্ন করে না।

## dynamic control

প্রতিটি entry point ক্লোনযোগ্য `CtlHandle` ভার্চুয়াল নেটওয়ার্ককে দেয়। downstream task device চলমান থাকাকালীন ভার্চুয়াল IPv6 address ও route যোগ/মোছা বা MTU পরিবর্তন করতে পারে।

handle একটি command submit করে এবং control core-এ apply হওয়া পর্যন্ত অপেক্ষা করে: সম্পূর্ণ lock-free, command নিজে move হয় copy নয়, queue শুধু expand-এর সময় allocate হয়।

- ইতিমধ্যে শেষ হওয়া execution-এর জন্য তৈরি handle সাথে সাথে `Closed` ফেরত দেয়।
- runner control service ধরে রাখার আগে তৈরি handle পরের execution পর্যন্ত অপেক্ষা করে, কারণ সেই সময়ই control core থাকে এবং command handle করে।
- control service execution শেষে বর্তমান generation close করে এবং নতুন খালি generation open করে, তাই race-এ দেরিতে আসা submitও `Closed` পাবে, চিরকাল reply না দেওয়ার পরিবর্তে।

## ব্যবহারের উদাহরণ

### কাস্টমাইজড ভার্চুয়াল নেটওয়ার্ক ও dynamic control

`Vnet` implement করে kernel থেকে আসা IPv6 packet handle করুন, এবং `CtlSink`-এর মাধ্যমে runtime-এ address/route যোগ-মোছা বা MTU পরিবর্তন করুন:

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
    // mount-এর সময় প্রাথমিক ভার্চুয়াল IPv6 address লেখা।
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // রিজার্ভ করা শেষ অংশে ইন-প্লেসভাবে এনক্যাপসুলেশন ট্যাগ যোগ করুন, পেমলোড ডেটা স্থানান্তর করার প্রয়োজন নেই।
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // প্রথম batch-এ address/route যোগ ও MTU পরিবর্তন একবারে করা, পরবর্তী batch-এ duplicate system call হয় না।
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

সম্পূর্ণ runnable example `examples/echo_mock.rs`-এ দেখুন।

### local execution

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

`MockTunPair` `itun::mock`-এ থাকে, crate root থেকে re-export করা হয় না; `CtlServer`, `serve_local`, `run_pinned_with_stop` সরাসরি `itun` root থেকে import হয়।

### এক NIC-এ একাধিক ভার্চুয়াল নেটওয়ার্ক sharing ও distribution

ডিফল্টভাবে enabled `mux` module `ClaimTable` ব্যবহার করে prefix overlap verify করে এবং ন্যূনতম control increment distribute করে, `MuxRouter`-এর মাধ্যমে flow cache অনুসারে সংশ্লিষ্ট ভার্চুয়াল নেটওয়ার্কে distribute করে:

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
  // তৃতীয় parameter device-এর নিজের MTU: শেষ যে network MTU declare করে সে leave করলে এই MTU দিয়ে restore হয়।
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

সম্পূর্ণ example `examples/mux_demo.rs`-এ দেখুন।

## interface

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

বর্তমান core-এ একটি queue ও একটি ভার্চুয়াল নেটওয়ার্ক drive করা। প্রথমে `Vnet::spec` pool block-এ fit করে কিনা verify করা, তারপর network mount, ইন্টারলিভড rx/tx, stop বা error-এর পর `on_detach` চালা। loop failure প্রথমে report, নয়তো unload failure report।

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

`queue_cnt` অনুযায়ী core-bind runtime, প্রতি core-এ একটি ভার্চুয়াল নেটওয়ার্ক। `Placement` CPU নির্বাচন করে, ডিফল্টে physical performance core prioritized। stop source না থাকলে শুধু device error বা fan-out worker core শেষ হলেই return।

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

`run_pinned`-এর মতো, কিন্তু প্রতি core-এ একটি stop future পায়; যেকোনো complete হলে stop broadcast, `Ok(())`-এ শেষ। core সংখ্যা, topology ও geometry device খোলার আগে check করা হয়।

### `CtlServer::new`

একটি খোলা synchronous device control handle wrap করা। প্রতিটি device core-এ শুধু একটি service instance থাকা উচিত।

### `CtlServer::handle`

বর্তমান control generation-এর দিকে `CtlHandle` তৈরি করা। execution শেষে এই handle-এ command submit করলে `Closed` ফেরত আসে; execution শুরুর আগে তৈরি handle পরের execution পর্যন্ত অপেক্ষা করে।

### `CtlServer::ctl`

service-এর ধারণ করা synchronous device handle borrow করা, execution-এর আগে configure বা পরে read-back-এ ব্যবহারযোগ্য।

### `CtlHandle`

`CtlSink` implement, `'static + Send + Sync + Clone`। `submit` `CtlCmd`-কে lock-free queue-এ পাঠায় এবং control core-এ apply হওয়ার পর complete করে; address, route ও MTU-এর shortcut method `CtlSink` প্রদান করে।

### `stop::ctrl_c`

প্রথম Ctrl+C অপেক্ষা, Unix-এ `SIGTERM`-এও অপেক্ষা। `run_pinned_with_stop`-এর factory বা `serve_local`-এর stop future হিসেবে ব্যবহার। উপলব্ধ signal backend না থাকলে চিরকাল pending।

### `open_plat`

target platform অনুসারে device খোলে এবং `(PlatCtl, Vec<PlatQueue>)` ফেরত দেয়। Linux interface up করে; macOS প্রথমে queue খোলে তারপর নাম দ্বারা control plane তৈরি করে; Windows Wintun adapter ও session খোলে বা তৈরি করে।

### `PlatCtl` / `PlatQueue`

compile-time-এ নির্বাচিত platform control handle ও queue type: Linux-এ `LinuxTunCtl` / `LinuxTunQueue`, macOS-এ `MacTunCtl` / `MacTunQueue`, Windows-এ `WinTunCtl` / `WinTunQueue`। দুটি যথারথ্র `TunCtl` ও `TunQueue<Batch = PktBatch>` implement করে।

### `Error`

facade layer error: `Tun(TunError)` contract failure forward করে, `Io(std::io::Error)` runtime বা device-এর OS failure forward করে।

### `Result`

`Result<T>` হলো `std::result::Result<T, Error>`-এর alias, `serve_local`, `run_pinned` ও `run_pinned_with_stop` এটি ব্যবহার করে।

## optional feature

- `mux` (ডিফল্ট): `itun_mux` কে `itun::mux` হিসেবে re-export করে, একটি NIC-এ একাধিক ভার্চুয়াল নেটওয়ার্ক সহন করে।
- `mock`: `itun_mock` কে `itun::mock` হিসেবে re-export করে, privilege-free test device প্রদান করে। `MockTunPair` শুধু এখান থেকে import হয়।
- `hot`: `elev` as-is re-export করে; `hotup` কে `itun::hot` হিসেবে re-export, `hotup::abi` কে `itun::abi` হিসেবে re-export করে, privilege escalation, system service, dynamic library ও executable file hot upgrade-এর জন্য।
- `full`: `mux`, `hot` ও `mock` একসাথে সক্রিয় করে।

## পারফরম্যান্স মূল্যায়নের বিস্তারিত

${ ./bench/detail.md }

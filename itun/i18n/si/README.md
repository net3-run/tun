# itun

[hio](https://atomgit.com/net3/hio) මත පදනම් වූ ප්‍රවේශ-ප්‍රතිකාර-ආරක්ෂක (facade) IPv6 චතුර්‍යාලිකා ආයතනික නොවන ඉන්ටර්ෆේස් පිටුපිට පුස්තකාලය.

Linux, macOS සහ Windows kernel interface වෙනස්කම් ව්‍යාපාරික කේතයෙන් සඟවයි; cores වලට බැඳ තිබෙන send/receive loops, single-core packet pools, runtime address සහ routing control, සහ එක virtual NIC එකකින් virtual networks කීයක් දරාගෙන යා හැකි හැකියාව සපයයි.

Network, tunnel සහ transport protocol implementations ඉලක්ක කිරීමට මෙම crate එකට පමණක් විශ්වාස කළ යුතුය; platform backend එකක් සෘජුව තෝරාගත යුතු නැත.

## භාවිතය මැනීම

${ ./bench.md }

## මොඩියුල ව්‍යුහය

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 device management, dynamic address/route modifications, `TunQueue` සහ `Vnet` async contracts.
- [itun_pkt](https://crates.io/crates/itun_pkt): Zero-clear single-core `PktPool` (default 128-byte head room සහ 32-byte tail room), IPv6 parsing filtering, RFC 1071 checksum සහ GRO/GSO engine.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` per-core independent queues, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, `AF_NETLINK` control සහ `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` `recvmsg_x` / `sendmsg_x` batch vectorized I/O සමඟ BSD `ioctl` / `PF_ROUTE` වාහන.
- [itun_win](https://crates.io/crates/itun_win): Wintun shared-memory ring IOCP wait packets වෙත සම්බන්ධිත, IP Helper setup `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Privileges විනාශ නොවන deterministic bidirectional mock NIC.
- [itun_mux](https://crates.io/crates/itun_mux): Prefix overlap validation table, minimal control deltas සහ single-core flow-cache distributor (`mux` feature එකෙන් default enable).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Cross-platform privilege escalation සහ system services, dynamic library සහ executable hot-update supervision, පැරණි version async reclamation (`hot` feature එකෙන් enable).

Platform backends compile-time aliases `PlatCtl`, `PlatQueue`, `open_plat` මගින් තෝරාගනු ලැබේ; packet path සහ control path දෙකේම `dyn` dispatch නැත.

## hio සමඟ සම්බන්ධය

Runtime, channels සහ signal handling [hio](https://atomgit.com/net3/hio) තුළ ඒකාබද්ධ වී ඇත; packet block allocation [hio_buf](https://crates.io/crates/hio_buf) තුළ ඒකාබද්ධ වී ඇත.

මෙම crate hio හි `chan` සහ `signal` features enable කරයි:

- `CtlHandle` `hio::chan` හි lock-free MPMC channel සහ one-shot reply units භාවිතා කර, control commands ඕනෑම core එකකින් device core එකට යවයි.
- `stop::ctrl_c` `hio::signal` හි one-shot shutdown observer භාවිතා කර, process signal backend එක සමඟ එකම latch එක බෙදා ගනී.

Platform backend foreach එකම `watch` feature enable කර, `hio::watch::wait_raw_fd` භාවිතා කර TUN descriptor, control socket, හෝ Wintun event ready වන තුරු රැඳී සිටී, busy-polling නොකරයි.

Business code `itun` එකට පමණක් විශ්වාස කරයි; hio platform drivers සෘජුව තෝරා ගැනීම හෝ configure කිරීම අවශ්‍ය නොවේ.

## ධාවන ආකාර

`run_pinned` `&TunCfg` සහ "index අනුව virtual network එකක් සාදන" closure එකක් ගනී; `serve_local` already-open queues, control plane, packet pool සහ virtual network එකක් ගනී.

### `serve_local`

දෙයුරුම thread එක queues එකක් අභ්‍යන්තරයට පුරයි; send සහ receive එකම round එකේ interleave වේ; single-core forwarding, testing, හෝ caller තමන් thread management කරන අවස්ථා සඳහා සුදුසුය.

Control channel එක එකම core එකේ concurrency drive වේ; එබැවින් local හෝ cross-core submit කළ control commands දෙකම control core එක ඇති කිරීමට සමත් වේ, periodic polling එකට විශ්වාස නොකරයි.

### `run_pinned`

`queue_cnt` අනුව core-ට pin කර ධාවනය. Core foreach virtual network closure index අනුව සාදයි; closure එක twice උරා ගනී: device open කිරීමට පෙර `Vnet::spec` පමණක් read කර fits නොවන geometry reject කරයි, ඉන්පසු එම core එකේ truly running instance එකක් සාදයි. Constructor exclusive resources ඔබ විය නොහැක, probe instance එක immediately drop වන බැවින්.

Queue count සහ core count අනුචලය:

- Backend returns කරන queue count core count එකට සමාන විට, core foreach queue එකක් exclusive පුරයි, device එක සෘජුව drive කරයි.
- Backend queues එකක් පමණක් expose කරන විට (`utun`, Wintun), core 0 device එක රඳවා ගනී, flow hash අනුව packets පාසි කරන අතරතුර remaining cores වෙත fan-out කරයි.
- Queue count core count එකටත් 1 එකටත් සමාන නොවේ නම් (0, හෝ එකකට වඩා ඇතත් core count එකට සමාන නොවේ), backend supported නොවන බව සැලකයි, error එකක් සෘජුව ආපසු කරයි, remaining queues multiple cores වෙත force-split නොකරයි.

Fan-out routing key එක unidirectional 5-tuple hash එකකි; එකම connection එකේ දෙපැත්ත එකම cores වෙත fall වේ, එබැවින් per-flow state direction අනුව වෙන් කර තැබිය යුතුය.

Fan-out link channel full විට NIC-level packet drop ලෙස handle කරයි, control core එක block නොකරයි. Upstream replies batch foreach උපරිම `64 - 64/(core_count+1)` පමණ භාවිතා කරයි, දෙයුරුම core එකේ egress එකට කෑලිය තබාගනී.

Direct, fan-out owner සහ worker core egress දෙපමණ receive/downstream concurrency poll කරයි: `poll_tun_tx` දිගු කාලයක් `Pending` තබා ගතත් packets receive කර shutdown respond කළ හැක; එය cancellable විය යුතුය. `Ok(0)` return වීමෙන් පසු, ඊළඟ receive, reply, හෝ downstream event තෙක් re-poll නොකරයි.

### Geometry වලංගු කිරීම

Receive buffer geometry `TunCfg` මගින් තීරණය වේ; `Vnet::spec` fewer පමණක් request කළ හැක. Head room, tail room, හෝ MTU configured values ඉක්මවා යන විට, `run_pinned` device open කිරීමට පෙර ඒ network එක reject කරයි, pledge කළවුට සංක්‍ෂ්ඨ block එකක් hand over නොකරයි.

`serve_local` `TunCfg` access කරන්න නොහැක; comparison මෙම caller responsibility ය.

### Shutdown සහ Errors

Core එකක් terminate වූ විට (error හෝ stop), remaining cores වෙත stop broadcast කරයි; direct සහ fan-out behavior identical.

දේපුම් core terminate වූ පසු, lowest index failed core එකේ error එක ආපසු කරයි, chronologically පළමු එක නොවේ; `Closed` fallback ලෙස පමණක්; real error එකක් තිබේ නම් real error එක ආපසු කරයි.

`run_pinned` stop parameter එකක් නොමැත; stop source ever complete නොවේ, එබැවින් error වලින් පමණක් terminate විය හැක. Clean shutdown අවශ්‍ය විට `run_pinned_with_stop` භාවිතා කරයි; terminate වීමෙන් පසු core foreach normal `on_detach` යන අතර `Ok(())` ආපසු කරයි.

## Graceful Shutdown

`run_pinned_with_stop` stop factory එකක් ගනී. Factory core foreach once උරා ගනී, නමුත් **ඕනෑම** future එකක් complete වූ විට, runner stop event broadcast කරයි; `Notify::notify_one` stored permit "poll නොවූ" window එක cover කිරීමට ප්‍රමාණවත්; `notify_waiters` waiters නොමැති විට event drop කරයි.

`itun::stop::ctrl_c` පළමු Ctrl+C විට complete වේ, Unix එකේ `SIGTERM` ටත් respond කරයි. hio runtime තුළ initial poll විය යුතුය arm කිරීමට; signals arm නොහැකි backends future ever pending තබා, device ධාවනය තහවුරු කරයි, signal facility නොමැති වීම silent shutdown එකකට නොවරයි.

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
  // Factory core foreach once උරා ගනී; ඕනෑම future එකක් complete වූ විට core සියල්ල stop කරයි.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Control plane control handle එක රඳවා ගන්නා core එකේ පමණක් පවතී. ඒ core එක remaining cores `on_detach` complete වන තුරු commands process කරයි; port close wait එකට seconds 5 cap එකක් ඇති බැවින්, core foreach detach එකේ addresses සහ routes clean up කළ හැක. නමුත් call return එක core foreach futures terminate වන්නේ ද යන්න මත රඳා පවතී; network එක එවිටෙකටත් return නොකරන විට force-cancel නොකරයි.

`serve_local` ද `stop` future එකක් accept කරයි. Complete local mock shutdown example `examples/ctrl_c.rs` තුළ ඇත.

Render loop එකක poll කරන අතර future එකක් await නොකරන අවශ්‍ය විට, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) හි `CtrlC` latch භාවිතා කරයි:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio runtime තුළ Ctrl+C සහ Unix SIGTERM arm කරයි.
  if !sig.watch_shutdown() {
    // දෙයුරුම thread hio runtime තුළ නොමැත; signals armed නොවේ.
    return;
  }
  loop {
    // Frame එකක් render කරයි; frame foreach atomic read එකක් පමණි, future එකක් create නොකරයි.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` සහ `hio_ctrl_c` එකම signal backend එකක් බෙදා ගනී. `watch` / `watch_shutdown` නොකැඳවන තුරු, latch එක රඳවා තබා ගැනීමෙන්ම process handler එකක් install නොවන අතර global side effects ද ඇති නොකරයි.

## Dynamic Control

Entry point foreach clonable `CtlHandle` එකක් virtual network වෙත hand over කරයි. Downstream tasks device ධාවනය වන විට virtual IPv6 addresses සහ routes add/remove කරන්න, හෝ MTU adjust කරන්න සිදු කළ හැක.

Handle එක command එකක් submit කර control core එක apply කරන තුරු රැඳේ: lock-free throughout, command එක move වන අතර copy නොවේ, queue expansion විට පමණක් allocate වේ.

- Already-finished run එකකට create කළ handle එක immediately `Closed` ආපසු කරයි.
- Runner control service රඳවා නොමැති විට create කළ handle එක next run එකට පරක්කුවෙන් රැඳේ, control core එක පවතී සහ commands process කරන දේය එය.
- Control service run terminate වන විට current generation close කර empty new generation එකක් open කරයි, race condition එකක late-arriving submissions ද `Closed` ලබා ගනී, ever- unanswered ලෙස නොවේ.

## භාවිතය පෙරදර්ශන

### Custom Virtual Networks සහ Dynamic Control

`Vnet` implement කර kernel වෙතින් IPv6 packets handle කරන්න, සහ runtime එකේ addresses, routes add/remove කර MTU adjust කිරීමට `CtlSink` භාවිතා කරන්න:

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
    // Mount වන විට initial virtual IPv6 addresses ලියයි.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Reserved tail එකේ in-place encapsulation tags add කරයි, payload data move කිරීම අවශ්‍ය නොවේ.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Initial packet එකේ addresses, routes add කර MTU adjust කරයි, ඉන්පසු batches syscall නැවත නොකරයි.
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

Complete runnable example `examples/echo_mock.rs` තුළ ඇත.

### Local ධාවනය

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

`MockTunPair` `itun::mock` තුළ පවතී, crate root එකෙන් re-export නොවේ; `CtlServer`, `serve_local`, `run_pinned_with_stop` `itun` root එකෙන් සෘජුව import කරයි.

### එක් නෙට්වර්ක් කාඩ්පතක් හරහා බහු වර්ථුල් නෙට්වර්ක් බෙදාගැනීමේ පාර හැරවීම

පෙරනිමියෙන් සක්‍රීය වූ `mux` module එක `ClaimTable` භාවිතා කර prefix overlaps validate කර අවම control deltas නිකුත් කරයි, `MuxRouter` මගින් flow cache එක අනුව අදාළ virtual network වෙත බෙදා හරියි:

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
  // Third argument device එකේ තම MTU වේ: MTU declare කළ final network එක exit වන විට ඒවායින් restore කරයි.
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

Complete example `examples/mux_demo.rs` තුළ ඇත.

## Interfaces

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

දෙයුරුම core එකේ queue එකක් සහ virtual network එකක් drive කරයි. මුලින්ම `Vnet::spec` pool blocks වලින් carry වන්නේ ද validate කරයි, ඉන්පසු network mount කරයි, send/receive interleave කරයි, stop හෝ error විට `on_detach` execute කරයි. Loop failure priority වලින් report කරයි, නොමැති නම් unmount failure report කරයි.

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

`queue_cnt` අනුව cores වලට බැඳ ධාවනය වේ, core එකකට virtual network එකක් බැගින්. `Placement` CPU එක තෝරයි, පෙරනිමියෙන් physical performance cores වලට ප්‍රමුඛත්වය දෙයි. Stop source එකක් නොමැති විට device error එකකින් හෝ fan-out worker core එකක් අවසන් වීමෙන් පමණක් return විය හැක.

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

`run_pinned` හා සමානය, නමුත් core එකකට stop future එකක් ලැබේ; ඒවයින් ඕනෑම එකක් complete වූ විට stop එක broadcast කර `Ok(())` සමඟ අවසන් වේ. Core count, topology සහ geometry device එක open කිරීමට පෙර පරීක්ෂා කරයි.

### `CtlServer::new`

Already-open synchronous device control handle එකක් wrap කරයි. Device core foreach service instance එකක් පමණක් තිබිය යුතුය.

### `CtlServer::handle`

වත්මන් control generation එකට යොමු වන `CtlHandle` එකක් සාදයි. Run එක අවසන් වූ පසු එම handle එකෙන් commands submit කළ විට `Closed` ආපසු ලැබේ; run එක ආරම්භ වීමට පෙර සාදන ලද handle එකක් ඊළඟ run එක සඳහා රැඳී සිටී.

### `CtlServer::ctl`

Service රඳවා ගන්නා synchronous device handle එකක් borrow කරයි, run පෙර configuration හෝ run පසු readback සඳහා භාවිතා කළ හැක.

### `CtlHandle`

`CtlSink` implement කරයි, `'static + Send + Sync + Clone`. `submit` `CtlCmd` lock-free queue එකට යවා control core එකේ apply වූ පසු complete වේ; addresses, routes සහ MTU සඳහා convenience methods `CtlSink` මගින් සපයයි.

### `stop::ctrl_c`

පළමු Ctrl+C එක සඳහා රැඳී සිටී, Unix මත `SIGTERM` සඳහා ද එකවර රැඳේ. `run_pinned_with_stop` සඳහා factory එකක් ලෙස හෝ `serve_local` සඳහා stop future ලෙස භාවිතා කරයි. භාවිතා කළ හැකි signal backend එකක් නොමැති විට සදාකාලිකවම pending වේ.

### `open_plat`

ඉලක්ක platform එක අනුව device එක open කර `(PlatCtl, Vec<PlatQueue>)` ආපසු දෙයි. Linux interface එක up කරයි; macOS මුලින් queues open කර ඒවායේ නමින් control plane එක establish කරයි; Windows Wintun adapter එකක් සහ session එකක් open හෝ create කරයි.

### `PlatCtl` / `PlatQueue`

Compile-time තෝරාගත් platform control handle සහ queue types: Linux සඳහා `LinuxTunCtl` / `LinuxTunQueue`, macOS සඳහා `MacTunCtl` / `MacTunQueue`, Windows සඳහා `WinTunCtl` / `WinTunQueue`. ඒ දෙක පිළිවෙළින් `TunCtl` සහ `TunQueue<Batch = PktBatch>` implement කරයි.

### `Error`

Facade-layer errors: `Tun(TunError)` contract failures forward කරයි, `Io(std::io::Error)` runtime හෝ device OS failures forward කරයි.

### `Result`

`Result<T>` යනු `std::result::Result<T, Error>` හි alias එකකි; `serve_local`, `run_pinned` සහ `run_pinned_with_stop` එය භාවිතා කරයි.

## Optional Features

- `mux` (පෙරනිමි): `itun_mux` `itun::mux` ලෙස re-export කරයි, NIC එකකින් virtual networks කීයක් දරාගෙන යයි.
- `mock`: `itun_mock` `itun::mock` ලෙස re-export කරයි, privileges නොමැතිව භාවිතා කළ හැකි test device එකක් සපයයි. `MockTunPair` import කළ හැක්කේ මෙතැනින් පමණි.
- `hot`: `elev` එලෙසම re-export කරයි; `hotup` `itun::hot` ලෙසත් `hotup::abi` `itun::abi` ලෙසත් re-export කරයි, privilege escalation, system services, dynamic libraries සහ executables hot upgrade කිරීම සඳහා භාවිතා වේ.
- `full`: `mux`, `hot` සහ `mock` එකවර සක්‍රීය කරයි.

## භාවිතය මැනීම විස්තර

${ ./bench/detail.md }

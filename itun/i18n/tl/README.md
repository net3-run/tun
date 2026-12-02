# itun

Cross-platform na IPv6 virtual NIC facade library na nakabatay sa [hio](https://atomgit.com/net3/hio).

Pinapawal sa business code ang kernel interface differences ng Linux, macOS, at Windows; nag-aalok ng core-bound na TX/RX loop, single-core packet pool, runtime address at routing control, at kakayahang magdala ang isang virtual NIC ng maraming virtual network.

Para sa network, tunnel, at transport protocol implementation, sapat na ang pagdepende sa crate na ito; hindi kailangan ng direct na pagsasayad ng platform backend.

## Pagsusuri ng Performance

${ ./bench.md }

## Istraktura ng Module

- [itun_trait](https://crates.io/crates/itun_trait): Kontrol ng IPv6 device, dynamic na address/routing na pagbabago, at `TunQueue` at `Vnet` na async contract.
- [itun_pkt](https://crates.io/crates/itun_pkt): Zero-clear single-core `PktPool` (default 128-byte header reservation at 32-byte tail reservation), IPv6 parsing at filtering, RFC 1071 checksum, at GRO/GSO engine.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` independent queue per core, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, `AF_NETLINK` control at `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` na may `recvmsg_x` / `sendmsg_x` na batch vectorized TX/RX at BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun shared memory ring na konektado sa IOCP para sa paghihintay ng packet, IP Helper na naka-set ng `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Privilege-free deterministic bidirectional simulated NIC.
- [itun_mux](https://crates.io/crates/itun_mux): Prefix overlap validation table, minimum control increment, at single-core flow cache dispatcher (naka-enable sa default na `mux` feature).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Cross-platform elevation at system service, hot upgrade monitoring ng dynamic library at executable, at asynchronous na pag-recycle ng lumang bersyon (naka-enable sa `hot` feature).

Pinipili ang platform backend gamit ang compile-time na alias `PlatCtl`, `PlatQueue`, at `open_plat`; walang `dyn` dispatch sa packet path at control path.

## Relasyon sa hio

Ang runtime, channel, at signal handling ay naka-unify na sa [hio](https://atomgit.com/net3/hio); ang packet block allocation ay naka-unify sa [hio_buf](https://crates.io/crates/hio_buf).

Binubukas ng crate na ito ang `chan` at `signal` feature ng hio:

- Gumagamit ang `CtlHandle` ng lock-free na MPMC channel at one-shot acknowledgment unit ng `hio::chan` upang magpadala ng control instruction mula sa alinmang core papunta sa device core.
- Gumagamit ang `stop::ctrl_c` ng one-shot shutdown observation ng `hio::signal`, at nagbabahagi ng iisang signal backend na lathod.

Binubukas ng bawat platform backend ang `watch` feature at gumagamit ng `hio::watch::wait_raw_fd` upang maghintay ng TUN descriptor, control socket, o Wintun event na handa; walang busy-wait polling.

Ang business code ay nagdedepende lamang sa `itun`; hindi kailangan ng direct na pagsasayad o pagsasama ng platform driver ng hio.

## Paraan ng Pagpaganap

Tatanggapin ng `run_pinned` ang `&TunCfg` at isang closure na "lumilikha ng virtual network ayon sa index"; tanggapin ng `serve_local` ang bukas na queue, control plane, packet pool, at isang virtual network.

### `serve_local`

Exclusively ginagamit ng kasalukuyang thread ang isang queue; magka-interleave ang TX/RX sa iisang cycle. Angkop para sa single-core forwarding, testing, o kapag self-managed ang thread ng caller.

Concurrently pinapanatili ng control channel sa iisang core, kaya ang local o cross-core na control instruction ay mapapagising ang control core; walang dependency sa periodic polling.

### `run_pinned`

Nag-operate ayon sa `queue_cnt` na core binding. Lumilikha ang closure ng virtual network ng bawat core ayon sa index; dalawang beses ito ang tawagin: bago buksan ang device, binabasa lamang ang `Vnet::spec` upang tumanggi ng geometry na hindi kaapektuhan, pagkatapos ay lulikha ng totoong running instance sa core na iyon. Hindi dapat i-occupy ng constructor ang exclusive resources, dahil ang probe instance ay agad ding ibubura.

Relasyon ng bilang ng queue at bilang ng core:

- Kapag ang queue count na ibinalik ng backend ay pantay sa core count, bawat core ay exclusive ang isang queue at direktang pinapatakbo ang device.
- Kapag isang queue lamang ang ibinahagi ng backend (`utun`, Wintun), ang core 0 ang may hawak ng device at fans out ang packet sa ibang core base sa flow hash.
- Kapag ang queue count ay hindi core count at hindi rin 1 (0, o higit sa isang ngunit hindi pantay sa core count), itinuturing na hindi suportado ng backend; diretso ang error, hindi na pipinay ang natitirang queue sa maraming core.

Ang fan-out routing key ay unidirectional na five-tuple hash; ang dalawang direksyon ng iisang connection ay magkakaiba sa core, kaya ang per-flow state ay dapat hiwalay bawat direksyon.

Kapag puno ang channel ng fan-out path, i-handle ito bilang NIC packet drop; hindi mag-block ang control core. Ang upstream reply ay bawat batch ay maximum na tumatanggap ng humigit-kumulang `64 - 64/(core count+1)`, upang may space para sa sariling outbound ng core na ito.

Ang outbound ng direct, fan-out owner, at worker core ay lahat concurrently pinapoll sa packet receive at downstream: kapag matagal `Pending` ang `poll_tun_tx`, kaya pa ring tanggapin ang packet at tumugon sa shutdown; dapat ito ay cancelable. Pagkatapos ng `Ok(0)`, hintayin ang susunang packet receive, reply, o downstream event bago mag-poll ulit.

### Pag-verify ng Geometry

Ang geometry ng receive buffer ay itinataguyod ng `TunCfg`; ang `Vnet::spec` ay maaari lamang humingi ng mas kaunti. Kapag ang header reservation, tail reservation, o MTU ay lumampa sa configured value, tumatanggi agad ang `run_pinned` ng network na iyon bago buksan ang device; hindi bibigyan ang mas maliliit na block kaysa sa ginawang pangako.

Hindi makukuha ng `serve_local` ang `TunCfg`; ang paghahambing na ito ay responsibilidad ng caller.

### Shutdown at Error

Kapag tapos ang alinmang core (error o stop), ibibigay ang stop sa lahat ng natitirang core; pareho ang pag-uugali ng direct at fan-out.

Pagkatapos ng lahat, ibinabalik ang error ng pinakamaliit na index na failed core, hindi ang pinaka-umaang na sa oras; ang `Closed` ay fallback lamang; kapag may totoong error, ibinabalik ang totoong error.

Ang `run_pinned` ay walang shutdown parameter; ang stop source ay hindi kailanman mag-complete, kaya error ang tanging pagtatapos. Gamitin ang `run_pinned_with_stop` kung kailangan ng clean shutdown; pagkatapos, bawat core ay gagawin ang normal na `on_detach` at ibabalik ang `Ok(())`.

## Graceful Shutdown

Tatanggapin ng `run_pinned_with_stop` ang isang shutdown factory. Ang factory ay tawagin bawat core, ngunit kapag **anumang** future ay mag-complete, ang runner ay mag-broadcast ng stop event sa natitirang core; ang stored permit ng `Notify::notify_one` ay sapat upang sakopin ang "hindi pa poll" na window, samantalang ang `notify_waiters` ay mawawala ang event kapag walang naghuhintay.

Kumpleto ang `itun::stop::ctrl_c` sa unang Ctrl+C; sa Unix ay tumutugon din sa `SIGTERM`. Dapat ito ay unang poll nasa loob ng hio runtime bago ma-arm; ang backend na hindi ma-arm ang signal ay papatayin ang future nang walang katapusan upang manatiling um-operate ang device, hindi ipagkita ang missing na signal facility bilang silent shutdown.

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
  // Ang factory ay tawagin bawat core; kapag isinong future ay mag-complete, tatapusin ng stop ang lahat ng core.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Ang control plane ay nasa core lamang na may control handle. Ang core na iyon ay magpapatuloy sa pag-proses ng command hanggang sa matapos ang `on_detach` ng natitirang core; may 5-segundong upper limit ang paghihintay ng port close, kaya bawat core ay makakalinis ng address at routing sa detach. Ngunit ang pag-uwi ng tawagan ay nakadepende pa rin sa kung tapos na ba ang future ng bawat core; kung hindi kailanman mag-uwi ang sariling network, hindi pipilitin na i-cancel.

Tatanggapin din ng `serve_local` ang `stop` future. Kumpletong local simulated shutdown example ay naririhim sa `examples/ctrl_c.rs`.

Kapag kailangang ipoll sa render loop nang walang paghintay ng future, gamitin ang `CtrlC` latch ng [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arman ang Ctrl+C at Unix SIGTERM sa loob ng hio runtime.
  if !sig.watch_shutdown() {
    // Ang kasalukuyang thread ay nasa labas ng hio runtime; hindi na-arm ang signal.
    return;
  }
  loop {
    // I-render ng isang frame; bawat frame ay isang atomic read lamang, walang future na lilikha.
    if sig.hit() {
      break;
    }
  }
}
```

Ang `itun::stop::ctrl_c` at `hio_ctrl_c` ay magbabahagi ng iisang signal backend. Hangga't hindi tawagin ang `watch` / `watch_shutdown`, ang pagkakaroon ng latch ay hindi nag-i-install ng process handler at walang global na side effect.

## Dynamic Control

Bawat entry point ay nagbibigay ng clonable na `CtlHandle` sa virtual network. Ang downstream task ay maaaring magdagdag o magbawas ng virtual IPv6 address at routing habang um-operate ang device, o i-adjust ang MTU.

Ang handle ay nagpapa-submit ng isang instruction at naghihintay ng control core na i-apply: walang lock sa buong proseso; ang instruction ay moved, hindi copied; at ang queue ay in-allocate lamang sa pag-expand.

- Ang handle na likha para sa naitapos na run ay agad na bumabalik ng `Closed`.
- Ang handle na likha bago may runner na may control service ay naghihintay ng susunang run, dahil doon lang ang control core ay um-eksiste at nagproseso ng instruction.
- Ang control service ay pagsasara ng kasalukuyang generation at bumubukas ng bagong empty generation pagtapos ng run; kaya ang late arrival sa race condition ay makakatanggap din ng `Closed`, hindi walang sagot nang walang katapusan.

## Demo ng Paggamit

### Custom Virtual Network at Dynamic Control

Implement ang `Vnet` upang mag-handle ng IPv6 packet mula sa kernel, at gamitin ang `CtlSink` upang magdagdag o magbawas ng address, routing, o i-adjust ang MTU sa runtime:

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
    // Isulat ang initial na virtual IPv6 address sa pag-mount.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Idagdag ang encapsulation marker sa reserved tail nang in-place; walang paglipat ng payload data.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Sa unang packet, isang beses lang ang pagdagdag ng address, routing, at pag-adjust ng MTU; ang susunang batch ay hindi na uulitin ang system call.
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

Kumpletong executable example ay naririhim sa `examples/echo_mock.rs`.

### Local na Pagpaganap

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

Ang `MockTunPair` ay nasa `itun::mock`; hindi re-export sa crate root. Ang `CtlServer`, `serve_local`, at `run_pinned_with_stop` ay direktang import mula sa `itun` root.

### Maraming Virtual Network na Nagbabahagi ng Isang NIC na Fan-out

Ang default-enabled na `mux` module ay gumagamit ng `ClaimTable` upang i-verify ang prefix overlap at mag-apply ng minimum control increment, at gamit ang `MuxRouter` ay nagdadala ng packet sa corresponding virtual network base sa flow cache:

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
  // Ang ikatlong parameter ay ang sariling MTU ng device; ginagamit ito upang ibalik ang MTU kapag lumabas ang huling network na may declared MTU.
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

Kumpletong example ay naririhim sa `examples/mux_demo.rs`.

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

Pinapatakbo sa kasalukuyang core ang isang queue at isang virtual network. Una ay i-verify kung maari ng pool block na i-carry ang `Vnet::spec`, pagkatapos i-mount ang network; magka-interleave ang TX/RX; pagkatapos ng stop o error, gagawin ang `on_detach`. Prioridad ang loop failure na ireport; kung wala, ang detach failure ang ireport.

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

Nag-operate ayon sa `queue_cnt` na core binding; bawat core ay may isang virtual network. Ang `Placement` ay pumili ng CPU; default ay prioridad ang physical performance core. Walang shutdown source, maaari lang bumalik sa device error o fan-out worker core completion.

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

Pareho sa `run_pinned`, ngunit bawat core ay may shutdown future; kapag isinong future ay mag-complete, ibibigay ang stop at `Ok(())` ang pagtatapos. Ang core count, topology, at geometry ay titingin bago buksan ang device.

### `CtlServer::new`

Inu-wrap ang bukas na synchronous device control handle. Bawat device core ay dapat may isang service instance lamang.

### `CtlServer::handle`

Lumilikha ng `CtlHandle` na tumuturo sa kasalukuyang control generation. Pagkatapos ng run, ang handle na iyon ay bumabalik ng `Closed` sa instruction submission; ang handle na gawa bago ang run ay naghihintay ng susunang run.

### `CtlServer::ctl`

Bumaborrow ng synchronous device handle na hawak ng service; maaari itong gamitin para sa pre-run configuration o post-run readback.

### `CtlHandle`

Implement ang `CtlSink`, `'static + Send + Sync + Clone`. Ang `submit` ay nagpapadala ng `CtlCmd` sa lock-free queue at mag-complete pagkatapos i-apply ng control core; ang address, routing, at MTU shortcut methods ay nasa `CtlSink`.

### `stop::ctrl_c`

Nanghihintay ng unang Ctrl+C; sa Unix ay naghihintay din ng `SIGTERM`. Ginagamit bilang factory ng `run_pinned_with_stop` o stop future ng `serve_local`. Kapag walang available na signal backend, permanenteng naka-suspend.

### `open_plat`

Binubukas ang device ayon sa target platform at bumabalik ng `(PlatCtl, Vec<PlatQueue>)`. Ang Linux ay mummy ang interface; ang macOS ay unang bubuksan ang queue at gagawa ng control plane base sa pangalan nito; ang Windows ay bubuksan o lilikha ng Wintun adapter at session.

### `PlatCtl` / `PlatQueue`

Ang compile-time na napipiling platform control handle at queue type: Linux ay `LinuxTunCtl` / `LinuxTunQueue`, macOS ay `MacTunCtl` / `MacTunQueue`, Windows ay `WinTunCtl` / `WinTunQueue`. Bawat isa ay implement ang `TunCtl` at `TunQueue<Batch = PktBatch>` na hiwalay-hiwalay.

### `Error`

Facade layer error: `Tun(TunError)` ay contract forwarding failure; `Io(std::io::Error)` ay runtime o device OS failure.

### `Result`

Ang `Result<T>` ay alias ng `std::result::Result<T, Error>`; ginagamit ng `serve_local`, `run_pinned`, at `run_pinned_with_stop`.

## Mga Optional Feature

- `mux` (default): Re-export ang `itun_mux` bilang `itun::mux` upang i-carry ng isang NIC ang maraming virtual network.
- `mock`: Re-export ang `itun_mock` bilang `itun::mock`; nag-aalok ng privilege-free na test device. Ang `MockTunPair` ay import lang dito.
- `hot`: Direct re-export ang `elev`; re-export ang `hotup` bilang `itun::hot` at `hotup::abi` bilang `itun::abi`, para sa elevation, system service, at hot upgrade ng dynamic library at executable.
- `full`: Bukas ang `mux`, `hot`, at `mock` nang sabay-sabay.

## Detalye ng Performance Benchmark

${ ./bench/detail.md }

# itun

A cross-platform IPv6 virtual NIC facade library built on [hio](https://atomgit.com/net3/hio).

Shields application code from Linux, macOS, and Windows kernel interface differences, providing core-bound I/O loops, single-core packet pools, runtime address and route control, and the ability to host multiple virtual networks on a single virtual NIC.

Implementations of network, tunnel, and transport protocols only need to depend on this crate; no direct selection of platform backends is required.

## Performance Evaluation

${ ./bench.md }

## Module Structure

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 device control, dynamic address/route changes, and the async contracts for `TunQueue` and `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): Zero-clear single-core `PktPool` (default 128-byte head and 32-byte tail reservations), IPv6 parse filtering, RFC 1071 checksum, and GRO/GSO engines.
- [itun_linux](https://crates.io/crates/itun_linux): Per-core independent queues via `IFF_MULTI_QUEUE`, TCP/UDP GSO/GRO offload via `IFF_VNET_HDR`, `AF_NETLINK` control, and `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` with batched vectorized I/O via `recvmsg_x` / `sendmsg_x` and BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun shared-memory ring connected to IOCP for packet waiting, with IP Helper configured to `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Privilege-free, deterministic bidirectional mock NIC.
- [itun_mux](https://crates.io/crates/itun_mux): Prefix-overlap validation table, minimal control deltas, and single-core flow-cache splitter (enabled by default with the `mux` feature).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Cross-platform privilege escalation and system services, hot-upgrade supervision for dynamic libraries and executables, and async reclamation of old versions (enabled with the `hot` feature).

Platform backends are selected via compile-time aliases `PlatCtl`, `PlatQueue`, and `open_plat`; neither the packet path nor the control path uses `dyn` dispatch.

## Relationship with hio

The runtime, channels, and signal processing have been consolidated into [hio](https://atomgit.com/net3/hio), while packet block allocation has been consolidated into [hio_buf](https://crates.io/crates/hio_buf).

This crate enables hio's `chan` and `signal` features:

- `CtlHandle` uses the lock-free MPMC channel and one-shot acknowledgment unit from `hio::chan` to deliver control commands from any core to the device core.
- `stop::ctrl_c` uses a one-shot shutdown observer from `hio::signal`, sharing the same latch with the process signal backend.

Each platform backend enables the `watch` feature and uses `hio::watch::wait_raw_fd` to wait for TUN descriptors, control sockets, or Wintun events to become ready, without busy-polling.

Application code only depends on `itun` and does not need to select or configure hio's platform driver directly.

## Running

`run_pinned` takes a `&TunCfg` and a closure that creates virtual networks by index; `serve_local` takes already-opened queues, a control plane, a packet pool, and a virtual network.

### `serve_local`

The current thread exclusively owns one queue; sends and receives are interleaved within the same poll round. Suitable for single-core forwarding, testing, or scenarios where the caller manages threads itself.

The control channel is driven concurrently on the same core, so control commands submitted locally or from another core can wake the control core without relying on periodic polling.

### `run_pinned`

Runs pinned to cores according to `queue_cnt`. Each core's virtual network is created by the closure by index; the closure is called twice: before opening the device it only reads `Vnet::spec` to reject geometries that do not fit, then creates the actual running instance on that core. The constructor must not acquire exclusive resources, because the probe instance is immediately dropped.

Correspondence between queue count and core count:

- When the backend returns a queue count equal to the core count, each core exclusively owns one queue and drives the device directly.
- When the backend exposes only one queue (`utun`, Wintun), core 0 holds the device and fans packets out to the remaining cores by flow hash.
- A queue count that is neither the core count nor 1 (i.e. 0, or more than one but not equal to the core count) is treated as unsupported by the backend and results in an error, rather than forcibly splitting the remaining queues across multiple cores.

The fan-out routing key is a unidirectional five-tuple hash; the two directions of the same connection land on different cores, so per-flow state must be kept separate by direction.

When a fan-out channel is full, packets are dropped as NIC drops without blocking the control core. Upstream replies occupy at most about `64 - 64/(num_cores+1)` per batch, leaving headroom for the local core's own egress.

The egress of direct, fan-out owner, and worker cores is polled concurrently with receive/downstream: when `poll_tun_tx` stays `Pending` for a long time, packets are still received and shutdown is still handled; it must be cancel-safe. After returning `Ok(0)`, polling resumes on the next receive, reply, or downstream event.

### Geometry Validation

Receive-buffer geometry is determined by `TunCfg`; `Vnet::spec` may only request less. If head reservation, tail reservation, or MTU exceeds the configured values, `run_pinned` rejects the network before opening the device and never hands it a narrower block than promised.

`serve_local` has no access to `TunCfg`; this comparison is the caller's responsibility.

### Shutdown and Errors

When any core terminates (by error or stop), the remaining cores are broadcast a stop; behavior is consistent between direct and fan-out modes.

After all cores finish, the error of the lowest-index failed core is returned, not the chronologically first one; `Closed` is only a fallback—if a real error exists, the real error is returned.

`run_pinned` itself has no stop parameter; its stop source never completes, so it can only terminate with an error. For clean shutdown, use `run_pinned_with_stop`; upon completion, each core runs its normal `on_detach` and returns `Ok(())`.

## Graceful Shutdown

`run_pinned_with_stop` takes a stop factory. The factory is called once per core, but as soon as **any** future completes, the runner broadcasts the stop event to the remaining cores; the stored permit in `Notify::notify_one` is sufficient to cover the "not yet polled" window, whereas `notify_waiters` loses the event when there are no waiters.

`itun::stop::ctrl_c` completes on the first Ctrl+C and also responds to `SIGTERM` on Unix. It is armed on the first poll within the hio runtime; backends that cannot arm signals leave the future permanently pending, keeping the device running rather than turning the absence of signal facilities into a silent shutdown.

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
  // The factory is called once per core; any future completing stops all cores.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

The control plane exists only on the core holding the control handle. That core keeps processing commands until the remaining cores' `on_detach` completes; waiting for the port to close has a 5-second cap, so each core can clean up addresses and routes in its detach. However, the call's return still depends on whether each core's future completes—if a network's future never returns, it is not forcibly cancelled.

`serve_local` also accepts a `stop` future. See `examples/ctrl_c.rs` for a complete local mock shutdown example.

When you need to poll in a render loop without waiting on a future, use the `CtrlC` latch from [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arms Ctrl+C and Unix SIGTERM within the hio runtime.
  if !sig.watch_shutdown() {
    // The current thread is not inside the hio runtime; the signal is not armed.
    return;
  }
  loop {
    // Render one frame; each frame performs a single atomic read without creating a future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` and `hio_ctrl_c` share the same signal backend. As long as `watch` / `watch_shutdown` are not called, holding the latch alone does not install a process handler and produces no global side effects.

## Dynamic Control

Every entry point hands a clonable `CtlHandle` to the virtual network. Downstream tasks can add or remove virtual IPv6 addresses and routes, or adjust MTU, while the device is running.

The handle submits a command and waits for the control core to apply it: lock-free throughout, the command itself is moved rather than copied, and the queue only allocates on growth.

- Handles created for an already-terminated run return `Closed` immediately.
- Handles created before any runner holds the control service will wait for the next run, since that is when the control core exists and processes commands.
- The control service closes the current generation and opens a new empty one at run end, so late-arriving submissions in a race also receive `Closed` instead of never being answered.

## Usage Demo

### Custom Virtual Networks and Dynamic Control

Implement `Vnet` to handle IPv6 packets from the kernel, and use `CtlSink` to add or remove addresses or routes, or adjust MTU, at runtime:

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
    // Write initial virtual IPv6 addresses on attach.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Append encapsulation markers in the reserved tail in place; no payload data movement needed.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // On the first packet, add addresses, routes, and adjust MTU in one shot; subsequent batches do not repeat syscalls.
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

See `examples/echo_mock.rs` for a complete runnable example.

### Local Running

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

`MockTunPair` lives in `itun::mock` and is not re-exported at the crate root; `CtlServer`, `serve_local`, and `run_pinned_with_stop` are imported directly from the `itun` root.

### Multiplexing Multiple Virtual Networks on a Single NIC

The `mux` module (enabled by default) uses `ClaimTable` to validate prefix overlap and issue minimal control deltas, and `MuxRouter` to dispatch to the corresponding virtual network via flow-cache:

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
  // The third parameter is the device's own MTU: used to restore when the last network that declared an MTU detaches.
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

See `examples/mux_demo.rs` for a complete example.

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

Drives one queue and one virtual network on the current core. First validates that `Vnet::spec` can be carried by pool blocks, then mounts the network, interleaves sends and receives, and runs `on_detach` after stop or error. Loop failures are reported preferentially; otherwise, detach failures are reported.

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

Runs pinned to cores according to `queue_cnt`, with one virtual network per core. `Placement` selects CPUs, defaulting to physical performance cores. Without a stop source, it can only return on device error or when a fan-out worker core terminates.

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

Same as `run_pinned`, but each core receives a stop future; any completing one broadcasts stop and ends with `Ok(())`. Core count, topology, and geometry are all checked before opening the device.

### `CtlServer::new`

Wraps an already-opened synchronous device control handle. Only one service instance per device core is allowed.

### `CtlServer::handle`

Creates a `CtlHandle` pointing to the current control generation. After the run ends, submitting a command on this handle returns `Closed`; handles created before the run starts wait for the next run.

### `CtlServer::ctl`

Borrows the synchronous device handle held by the service; usable for pre-run configuration or post-run readback.

### `CtlHandle`

Implements `CtlSink` with `'static + Send + Sync + Clone`. `submit` enqueues a `CtlCmd` into the lock-free queue and completes after the control core applies it; convenience methods for addresses, routes, and MTU are provided by `CtlSink`.

### `stop::ctrl_c`

Waits for the first Ctrl+C and, on Unix, also for `SIGTERM`. Used as a factory for `run_pinned_with_stop` or a stop future for `serve_local`. Permanently pending when no signal backend is available.

### `open_plat`

Opens the device for the target platform and returns `(PlatCtl, Vec<PlatQueue>)`. Linux brings the interface up; macOS opens the queue first and then establishes the control plane by its name; Windows opens or creates a Wintun adapter and session.

### `PlatCtl` / `PlatQueue`

Compile-time selected platform control handle and queue types: Linux uses `LinuxTunCtl` / `LinuxTunQueue`, macOS uses `MacTunCtl` / `MacTunQueue`, Windows uses `WinTunCtl` / `WinTunQueue`. The two respectively implement `TunCtl` and `TunQueue<Batch = PktBatch>`.

### `Error`

Facade-layer errors: `Tun(TunError)` forwards contract failures; `Io(std::io::Error)` forwards runtime or device OS failures.

### `Result`

`Result<T>` is an alias for `std::result::Result<T, Error>` and is used by `serve_local`, `run_pinned`, and `run_pinned_with_stop`.

## Optional Features

- `mux` (default): Re-exports `itun_mux` as `itun::mux`, enabling multiple virtual networks on a single NIC.
- `mock`: Re-exports `itun_mock` as `itun::mock`, providing a privilege-free test device. `MockTunPair` can only be imported from here.
- `hot`: Re-exports `elev` as-is; re-exports `hotup` as `itun::hot` and `hotup::abi` as `itun::abi` for privilege escalation, system services, and hot upgrades of dynamic libraries and executables.
- `full`: Enables `mux`, `hot`, and `mock` simultaneously.

## Performance Evaluation Details

${ ./bench/detail.md }

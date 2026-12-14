//! Opening the platform device and running one network per CPU-pinned core.

use core::{
  future::{Future, pending},
  ptr::replace,
};
use std::io::Error as IoError;

use hio::{
  chan::{AsyncRx, AsyncTx, WaitGroup, WaitGuard, mpsc, spsc},
  topo::{Placement, Topology, probe as topo_probe},
};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunError, Vnet};

use crate::{
  CtlHandle, CtlServer, Error, Result,
  ctl_mesh::CtlPort,
  plat::{PlatCtl, PlatQueue, open_plat},
  runner::{
    ExitGuard, StopRx, StopTx, TurnLoop, check_spec,
    ctl::{CoreCtl, serve_ctl_core},
    direct::DirectCore,
    fan::{FAN_RING_CAP, FanLane, FanOwnerCore, FanPkt, FanWorkerCore},
    serve_core,
  },
};

/// Failure reported when a requested core never started.
const CORE_START_FAIL: &str = "a requested core did not start";

/// Broadcast stop bus: the first resolved stop source ends every core.
///
/// Each core owns one receiver and a clone of every sender, so a single
/// notification cannot leave another core running; a stop source that is only
/// observed by one core still stops the device.
pub(super) struct StopBus {
  /// This core's end-of-stop signal.
  pub(super) rx: StopRx,
  /// Every core's signal sender.
  pub(super) tx_li: Vec<StopTx>,
}

impl StopBus {
  /// Builds this core's bus from its receiver and the shared sender list.
  fn new(rx: StopRx, tx_li: &[StopTx]) -> Self {
    Self {
      rx,
      tx_li: tx_li.to_vec(),
    }
  }

  /// Resolves when `user` resolves or another core stopped, after telling every
  /// other core to stop as well.
  pub(super) async fn wait<St: Future<Output = ()>>(mut self, user: St) {
    let _ = hio::select(user, self.rx.recv()).await;
    for tx in &self.tx_li {
      let _ = tx.try_send(());
    }
  }

  /// Creates one receiver per core and the shared sender list.
  fn pair_li(core_cnt: usize) -> (Vec<StopRx>, Vec<StopTx>) {
    let mut rx_li = Vec::with_capacity(core_cnt);
    let mut tx_li = Vec::with_capacity(core_cnt);
    for _ in 0..core_cnt {
      let (tx, rx) = mpsc::one_async::<()>();
      tx_li.push(tx);
      rx_li.push(rx);
    }
    (rx_li, tx_li)
  }
}

/// One-shot hand-off of a per-core startup bundle into `hio::run_each`.
///
/// Device queues own non-atomic pool handles (`!Send`), and core 0 owns the
/// control server. Each core extracts its own slot exactly once before
/// entering its event loop.
struct SlotHandoff<T> {
  /// Base pointer of a boxed slot slice kept alive by the caller.
  base: *mut Option<T>,
  /// Number of slots, matching `core_cnt`.
  len: usize,
}

// SAFETY: each slot `idx` is taken by at most one core (`ctx.core_idx`), and
// the backing slice neither moves nor is reallocated during `hio::run_each`.
unsafe impl<T> Send for SlotHandoff<T> {}
// SAFETY: as above; shared references only take disjoint indices.
unsafe impl<T> Sync for SlotHandoff<T> {}

impl<T> Clone for SlotHandoff<T> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<T> Copy for SlotHandoff<T> {}

impl<T> SlotHandoff<T> {
  /// Wraps a boxed slot slice that outlives [`Self`].
  fn new(slot_li: &mut Box<[Option<T>]>) -> Self {
    Self {
      base: slot_li.as_mut_ptr(),
      len: slot_li.len(),
    }
  }

  /// Extracts slot `idx`, leaving `None` behind.
  fn take(self, idx: usize) -> Option<T> {
    if idx >= self.len {
      return None;
    }
    // SAFETY: `idx < self.len`, the boxed slice outlives `hio::run_each`, and
    // each core index is unique so no two threads ever access the same slot;
    // `replace` leaves `None` behind, so a repeated take would just report a
    // missing slot instead of aliasing one.
    unsafe { replace(self.base.add(idx), None) }
  }
}

/// One core's startup slot paired with its completion guard.
struct CoreEntry {
  /// Core-role payload.
  slot: CoreSlot,
  /// Guard dropped once this core finishes (including panic unwind).
  done_guard: WaitGuard,
}

/// Control-plane ownership of the core that serves the device handle.
struct CtlSlot {
  /// Device control handle.
  ctl: PlatCtl,
  /// Control inbox.
  port: CtlPort,
  /// Peer completion wait group.
  done_wg: WaitGroup,
}

/// Run-scoped handles the control core needs besides its own slot.
struct CoreRun<'a, V> {
  /// Panic-safe exit token broadcast to the other cores.
  exit: ExitGuard<'a>,
  /// Virtual network of this core.
  vnet: &'a mut V,
  /// Cloneable control handle.
  handle: &'a CtlHandle,
}

impl CtlSlot {
  /// Serves the core that owns the control plane and waits for every peer to
  /// report completion before it returns.
  async fn serve<V, D, S>(self, run: CoreRun<'_, V>, driver: Result<D>, stop: S) -> Result<()>
  where
    V: Vnet<PktBatch, CtlHandle>,
    D: TurnLoop<V, CtlHandle>,
    S: Future<Output = ()>,
  {
    let Self {
      mut ctl,
      mut port,
      done_wg,
    } = self;
    let CoreRun { exit, vnet, handle } = run;
    serve_ctl_core(
      &mut ctl, &mut port, done_wg, exit, vnet, handle, driver, stop,
    )
    .await
  }
}

/// Startup bundle for a direct multi-queue worker.
struct DirectSlot {
  /// Queue bound to this core.
  queue: PlatQueue,
  /// This core's stop receiver.
  stop_rx: StopRx,
  /// Device control handle and inbox, present on the control core only.
  ctl: Option<CtlSlot>,
}

/// Control-core ownership bundle for a fan-out device.
struct FanOwnerSlot {
  /// Device control handle and inbox.
  ctl: CtlSlot,
  /// Native device queue.
  queue: PlatQueue,
  /// Worker lanes.
  lane: FanLane,
  /// This core's stop receiver.
  stop_rx: StopRx,
}

/// Startup bundle for a fan-out worker.
struct FanWorkerSlot {
  /// Downlink SPSC receiver from core 0.
  down_rx: AsyncRx<spsc::Ring<FanPkt>>,
  /// Uplink SPSC sender back to core 0.
  up_tx: AsyncTx<spsc::Ring<FanPkt>>,
  /// This core's stop receiver.
  stop_rx: StopRx,
}

/// Per-core startup payload; the variant selects the driver.
enum CoreSlot {
  /// One native queue per core, straight on the device.
  Direct(Box<DirectSlot>),
  /// Control core owning the single native queue and all worker lanes.
  Owner(Box<FanOwnerSlot>),
  /// Worker core processing flows routed by hash.
  Worker(FanWorkerSlot),
}

/// Opens the platform device and runs one virtual network per configured queue
/// on a core of its own.
///
/// The core count is [`TunCfg::queue_cnt`]. When the backend returns exactly
/// that many queues, every core drives one queue directly. When it returns a
/// single native queue, the first core owns it and packets are fanned out by
/// [`PktMeta::flow_hash`](itun_trait::PktMeta) through lock-free SPSC channels;
/// a backend that returns more than one queue but fewer than the core count is
/// refused, because that split has no owner.
///
/// The virtual networks reach the control plane through a cloneable
/// [`CtlHandle`], so a network can add or remove addresses, routes and the MTU
/// while the device runs.
///
/// `mk_vnet` is called twice per core: once before the device opens, only to
/// read [`Vnet::spec`] and reject a network the configuration cannot carry, and
/// once on the core that runs it. A constructor therefore must not claim an
/// exclusive resource, because the probe instance is dropped immediately.
///
/// The call returns when every core finished. This entry point passes a stop
/// source that never resolves, so it only returns an error; use
/// [`run_pinned_with_stop`] for a clean `Ok(())` exit and for what bounds the
/// shutdown path.
///
/// # Errors
///
/// Returns the configuration rejection, the platform open failure, the runtime
/// failure that prevented binding a core, or the first error a core reported.
///
/// A core whose runtime cannot be built never runs its closure, so it cannot
/// broadcast a stop. The call still returns once every other core ends, which
/// means a network that only ends on the stop source can keep it alive; a
/// failed core binding is therefore reported only after the remaining cores
/// finish. A successful bind is the normal case on an unrestricted host.
pub fn run_pinned<V, F>(cfg: &TunCfg, place: Placement, mk_vnet: F) -> Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
{
  run_pinned_with_stop(cfg, place, pending::<()>, mk_vnet)
}

/// Same as [`run_pinned`], with a stop source every core observes.
///
/// `stop` is called once per core, and one resolved future stops the whole
/// run: the runner broadcasts the event to every other core, so a single
/// `Notify::notify_one` is enough (its stored permit covers a notification that
/// arrives before a core polls). A source that drops events with no waiter,
/// such as `notify_waiters` called early, can still be missed.
///
/// The future is created and polled on the core that runs it, so it may borrow
/// that core's runtime and does not have to be `Send`.
///
/// A core ends through the normal `on_detach` path, which makes a clean shutdown
/// reachable on an idle device. Without a stop source the call only returns on a
/// device error (or a fan worker ending), because a parked queue is not polled
/// for network output.
///
/// The control port lives on the core that owns the control handle (core 0 for
/// a direct device, the owner for fan-out). That core keeps it open, and keeps
/// applying commands, until every other core finished `on_detach`; the wait is
/// bounded so a core that never reports cannot keep shutdown alive.
///
/// # Errors
///
/// Same as [`run_pinned`]; a stop that resolves first yields `Ok(())`.
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: Placement,
  stop: S,
  mk_vnet: F,
) -> Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()>,
{
  cfg.validate()?;
  let core_cnt = usize::from(cfg.queue_cnt);
  // `run_each` silently starts fewer cores when the topology cannot supply
  // them, which would leave a queue or worker lane with no owner and hang the
  // join; refuse the device up front instead.
  let cpu_cnt = topo_probe()
    .map_err(IoError::from)?
    .select_core_li(core_cnt, place.clone())
    .len();
  if cpu_cnt != core_cnt {
    return Err(Error::Io(IoError::other(CORE_START_FAIL)));
  }
  // Every core builds its own network, so probe each index to settle the
  // geometry before the device exists; an unattached network holds no
  // resources, and each probe is dropped right away.
  for idx in 0..core_cnt {
    check_spec(&mk_vnet(idx).spec(), cfg)?;
  }
  let (ctl, mut queue_li) = open_plat(cfg)?;
  let server = CtlServer::new(ctl);
  // One queue per core drives the device directly; a single native queue is
  // fanned out from the control core. Any other count has no owner for a
  // queue or a lane, so it is refused here rather than in each topology.
  if queue_li.len() == core_cnt {
    return run_direct(place, &mk_vnet, queue_li, server, stop);
  }
  let queue = match queue_li.len() {
    1 => queue_li.pop().ok_or(Error::Tun(TunError::NotFound))?,
    0 => return Err(Error::Tun(TunError::NotFound)),
    _ => return Err(Error::Tun(TunError::NotSupported)),
  };
  run_fanout(core_cnt, place, &mk_vnet, queue, server, stop)
}

/// Runs one queue per core straight on the device.
fn run_direct<V, F, S, St>(
  place: Placement,
  mk_vnet: &F,
  queue_li: Vec<PlatQueue>,
  server: CtlServer<PlatCtl>,
  stop: S,
) -> Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()>,
{
  let core_cnt = queue_li.len();
  let (ctl, port, handle) = server.into_parts();
  let (stop_rx_li, stop_tx_li) = StopBus::pair_li(core_cnt);
  let done_wg = WaitGroup::new();
  let mut ctl = Some(CtlSlot {
    ctl,
    port,
    done_wg: done_wg.clone(),
  });
  let mut stop_rx_li = stop_rx_li.into_iter();
  let slot_li: Box<[Option<CoreEntry>]> = queue_li
    .into_iter()
    .map(|queue| {
      let ctl = ctl.take();
      let stop_rx = stop_rx_li.next()?;
      Some(CoreEntry {
        slot: CoreSlot::Direct(Box::new(DirectSlot {
          queue,
          stop_rx,
          ctl,
        })),
        done_guard: done_wg.guard(),
      })
    })
    .collect();
  run_cores(core_cnt, place, mk_vnet, stop, handle, stop_tx_li, slot_li)
}

/// Runs the single native queue on the control core and fans packets out.
fn run_fanout<V, F, S, St>(
  core_cnt: usize,
  place: Placement,
  mk_vnet: &F,
  queue: PlatQueue,
  server: CtlServer<PlatCtl>,
  stop: S,
) -> Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()>,
{
  let (ctl, port, handle) = server.into_parts();
  let worker_cnt = core_cnt.saturating_sub(1);
  let mut down_tx_li = Vec::with_capacity(worker_cnt);
  let mut up_rx_li = Vec::with_capacity(worker_cnt);
  let mut worker_slot_li = Vec::with_capacity(worker_cnt);
  let (stop_rx_li, stop_tx_li) = StopBus::pair_li(core_cnt);
  let mut stop_rx_li = stop_rx_li.into_iter();
  let owner_stop_rx = stop_rx_li.next().ok_or(Error::Tun(TunError::Closed))?;
  let done_wg = WaitGroup::new();
  for _ in 0..worker_cnt {
    let (down_tx, down_rx) = spsc::bounded_async::<FanPkt>(FAN_RING_CAP);
    let (up_tx, up_rx) = spsc::bounded_async::<FanPkt>(FAN_RING_CAP);
    down_tx_li.push(down_tx);
    up_rx_li.push(up_rx);
    let stop_rx = stop_rx_li.next().ok_or(Error::Tun(TunError::Closed))?;
    worker_slot_li.push(Some(CoreEntry {
      slot: CoreSlot::Worker(FanWorkerSlot {
        down_rx,
        up_tx,
        stop_rx,
      }),
      done_guard: done_wg.guard(),
    }));
  }
  let mut slot_vec = Vec::with_capacity(core_cnt);
  slot_vec.push(Some(CoreEntry {
    slot: CoreSlot::Owner(Box::new(FanOwnerSlot {
      ctl: CtlSlot {
        ctl,
        port,
        done_wg: done_wg.clone(),
      },
      queue,
      lane: FanLane {
        down_tx_li,
        up_rx_li,
      },
      stop_rx: owner_stop_rx,
    })),
    done_guard: done_wg.guard(),
  }));
  slot_vec.extend(worker_slot_li);
  let slot_li = slot_vec.into_boxed_slice();
  run_cores(core_cnt, place, mk_vnet, stop, handle, stop_tx_li, slot_li)
}

/// Serves a core that owns no control port.
async fn serve_plain<V, D, S>(
  vnet: &mut V,
  handle: &CtlHandle,
  driver: Result<D>,
  stop: S,
) -> Result<()>
where
  V: Vnet<PktBatch, CtlHandle>,
  D: TurnLoop<V, CtlHandle>,
  S: Future<Output = ()>,
{
  serve_core(vnet, handle, driver?, stop, None::<CoreCtl<'_, PlatCtl>>).await
}

/// Starts every core, dispatches its slot to a driver, and joins the results.
///
/// This is the startup/stop/control skeleton both topologies share: the stop
/// broadcast, the panic-safe exit token, the completion guard and the error
/// policy are identical, and only the slot a core receives differs.
#[expect(
  clippy::too_many_arguments,
  reason = "the topology, stop broadcast, control handle and startup slots form one run"
)]
fn run_cores<V, F, S, St>(
  core_cnt: usize,
  place: Placement,
  mk_vnet: &F,
  stop: S,
  handle: CtlHandle,
  stop_tx_li: Vec<StopTx>,
  mut slot_li: Box<[Option<CoreEntry>]>,
) -> Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()>,
{
  // A clean stop must not turn into `Closed` just because a core's `on_detach`
  // outlived the port drain limit; remember that the caller asked to stop.
  // The token channel is thread-safe without an atomic, like the stop bus.
  let (fired_tx, fired_rx) = mpsc::one_async::<()>();
  let stop = {
    let fired_tx = fired_tx.clone();
    move || {
      let fut = stop();
      let fired_tx = fired_tx.clone();
      async move {
        fut.await;
        let _ = fired_tx.try_send(());
      }
    }
  };
  let handoff = SlotHandoff::new(&mut slot_li);
  let stop_tx_ref = &stop_tx_li;
  let out = hio::run_each(core_cnt, place, move |ctx| {
    let idx = ctx.core_idx;
    let entry_opt = handoff.take(idx);
    let handle = handle.clone();
    let stop = stop();
    let stop_tx_li = stop_tx_ref.clone();
    async move {
      let CoreEntry { slot, done_guard } = entry_opt.ok_or(Error::Tun(TunError::Closed))?;
      // Covers a slot failure after handoff too: peer cores still stop and
      // release the wait group when unwinding or returning early.
      let exit = ExitGuard {
        tx_li: &stop_tx_li,
        _done_guard: done_guard,
      };
      let mut vnet = mk_vnet(idx);
      let pool = PktPool::new();
      match slot {
        CoreSlot::Direct(slot) => {
          let DirectSlot {
            mut queue,
            stop_rx,
            ctl,
          } = *slot;
          let driver = DirectCore::new(&mut queue, pool, vnet.spec());
          let bus = StopBus::new(stop_rx, &stop_tx_li);
          match ctl {
            Some(ctl) => {
              let run = CoreRun {
                exit,
                vnet: &mut vnet,
                handle: &handle,
              };
              ctl.serve(run, driver, bus.wait(stop)).await
            }
            None => serve_plain(&mut vnet, &handle, driver, bus.wait(stop)).await,
          }
        }
        CoreSlot::Owner(owner) => {
          let FanOwnerSlot {
            ctl,
            mut queue,
            lane,
            stop_rx,
          } = *owner;
          let FanLane {
            down_tx_li,
            up_rx_li,
          } = lane;
          let driver = FanOwnerCore::new(&mut queue, pool, vnet.spec(), down_tx_li, &up_rx_li);
          let run = CoreRun {
            exit,
            vnet: &mut vnet,
            handle: &handle,
          };
          ctl
            .serve(run, driver, StopBus::new(stop_rx, &stop_tx_li).wait(stop))
            .await
        }
        CoreSlot::Worker(FanWorkerSlot {
          down_rx,
          up_tx,
          stop_rx,
        }) => {
          let driver = FanWorkerCore::new(pool, vnet.spec(), down_rx, up_tx);
          let bus = StopBus::new(stop_rx, &stop_tx_li);
          serve_plain(&mut vnet, &handle, driver, bus.wait(stop)).await
        }
      }
    }
  })
  .map_err(Error::Io)?;
  if out.len() != core_cnt {
    // Defence in depth: `run_pinned` already refused a topology that cannot
    // supply every core, so this only catches a core that failed to spawn.
    return Err(Error::Io(IoError::other(CORE_START_FAIL)));
  }
  join_err(out, fired_rx.try_recv().is_ok())
}

/// Returns the error of the lowest-numbered core that failed, if any.
///
/// Cores are inspected in index order, so "first" means lowest index rather
/// than earliest in time. `stopped` says whether the caller's stop source
/// resolved: a core whose detach then found the control port already closed
/// reports `Closed`, which is the expected end of a clean stop and not a
/// failure. Any other error still wins.
pub(super) fn join_err(out: Vec<Result<()>>, stopped: bool) -> Result<()> {
  // A core that stopped because its peers vanished reports `Closed`; that is
  // the least informative outcome, so a real failure from any core wins over
  // it and the caller sees why the device ended.
  let mut closed = false;
  for res in out {
    match res {
      Ok(()) => {}
      Err(Error::Tun(TunError::Closed)) => closed = true,
      Err(err) => return Err(err),
    }
  }
  if closed && !stopped {
    return Err(Error::Tun(TunError::Closed));
  }
  Ok(())
}

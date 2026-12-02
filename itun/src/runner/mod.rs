//! Device lifecycle driver and CPU-pinned multi-core orchestration.
//!
//! [`serve_local`] drives one queue and one virtual network on the calling
//! core: it checks the buffer geometry, attaches the network, interleaves
//! the receive and transmit halves, and detaches the network before returning.
//! The control channel is awaited concurrently on the same core, so local or
//! cross-core control commands wake the control core without polling timers.
//!
//! [`run_pinned`] opens the platform device and runs one network per configured
//! core. On Linux every core owns one TUN queue; a backend that exposes a
//! single native queue hands it to the control core, which fans packets out by
//! [`PktMeta::flow_hash`] through [`hio::chan::spsc`] channels and merges
//! worker replies through [`hio::chan::Select`].
//!
//! Every path shares one skeleton: [`serve_core`] attaches the network, races a
//! per-turn [`TurnLoop`] against the stop source, and detaches the network. A
//! driver only decides how one turn moves packets: [`direct::DirectCore`] owns
//! one native queue, [`fan::FanOwnerCore`] owns the queue and every worker lane,
//! and [`fan::FanWorkerCore`] owns only its lane.

mod ctl;
mod direct;
mod fan;
mod pinned;
#[cfg(test)]
mod test;

use core::{
  future::{Future, pending},
  pin::pin,
};
use std::time::Duration;

use ctl::{CoreCtl, drive};
pub use direct::serve_local;
use hio::{
  Either,
  chan::{MAsyncRx, MAsyncTx, mpmc},
  select,
  time::sleep,
  try_current_driver, yield_now,
};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunCtl, TunError, TunQueue, Vnet, VnetSpec,
};
pub use pinned::{run_pinned, run_pinned_with_stop};

use crate::{Error, Result};

/// How long a fan owner waits for a device turn before retrying a batch the
/// device refused. A backend with a bounded ring reports fullness without an
/// edge to wait on, so a short retry is the only way to notice the ring drained
/// while no uplink packet arrives.
pub(super) const SEND_RETRY: Duration = Duration::from_millis(1);

/// Device turns one core serves before it yields to its other tasks.
///
/// A saturated queue keeps `recv_batch` and `send_batch` ready on every turn,
/// so the loop would otherwise run without a single suspension point and the
/// control watcher, stop future and timers on the same core would never be
/// polled again. One yield per slice costs nothing next to a batch of packets.
pub(super) const TURN_SLICE: u32 = 64;

/// One core's stop receiver.
pub(super) type StopRx = MAsyncRx<mpmc::Seg<()>>;

/// One core's stop sender.
pub(super) type StopTx = MAsyncTx<mpmc::Seg<()>>;

/// Completion receiver held by the control core.
pub(super) type DoneRx = MAsyncRx<mpmc::Seg<()>>;

/// Completion sender signalled once per finished core.
pub(super) type DoneTx = MAsyncTx<mpmc::Seg<()>>;

/// Broadcasts a core exit and reports completion when it ends, panics included.
///
/// A core that unwinds must still stop its peers and resolve the drain wait;
/// otherwise `run_each`'s scope waits forever on a core that will never wake.
pub(super) struct ExitGuard<'a> {
  /// Every core's stop sender.
  pub(super) tx_li: &'a [StopTx],
  /// Completion sender of the control core.
  pub(super) done_tx: &'a StopTx,
}

impl Drop for ExitGuard<'_> {
  fn drop(&mut self) {
    for tx in self.tx_li {
      let _ = tx.try_send(());
    }
    let _ = self.done_tx.try_send(());
  }
}

/// Whether a driver wants another turn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Turn {
  /// The loop continues with the next turn.
  Again,
  /// The core can no longer serve its share and ends gracefully.
  Done,
}

/// Outcome of draining the egress batch into the device.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SendStop {
  /// The device accepted every queued packet.
  Drained,
  /// One device turn accepted nothing; the batch stays queued for the next turn.
  Refused,
  /// A lane or core the caller watches ended before the batch drained.
  Cancelled,
}

/// One turn of a core's packet loop.
///
/// A turn owns every suspension point of that core: the skeleton only races it
/// against the stop source and counts slices, so all three orchestration paths
/// share startup, stop, control and teardown.
pub(super) trait TurnLoop<V: Vnet<PktBatch, H>, H: CtlSink> {
  /// The batch the last turn received, handed to [`Self::dispatch`].
  fn rx(&mut self) -> &mut PktBatch;

  /// Moves at most one batch in each direction.
  ///
  /// `turn` starts at zero and advances once per completed turn, so a driver can
  /// alternate the bias of its internal races.
  async fn turn(&mut self, turn: u32, vnet: &mut V, handle: &H) -> Result<Turn>;

  /// Hands the batch a completed turn received to the network.
  ///
  /// Runs outside the stop race because [`Vnet::on_tun_rx`] is not cancellation
  /// safe: only the packet wait of a turn may be dropped on stop.
  async fn dispatch(&mut self, vnet: &mut V, handle: &H) -> Result<()> {
    let rx = self.rx();
    if rx.is_empty() {
      return Ok(());
    }
    vnet.on_tun_rx(rx, handle).await?;
    Ok(())
  }

  /// Releases cross-core lanes before `on_detach` runs.
  fn close(&mut self) {}
}

/// Races the two halves of a turn, polling `left` first when `left_first` is
/// set.
///
/// `select` is left-biased and both halves are ready under saturation, so a
/// driver alternates the flag per turn to keep either direction from starving.
pub(super) async fn select_biased<L, R>(
  left_first: bool,
  left: L,
  right: R,
) -> Either<L::Output, R::Output>
where
  L: Future,
  R: Future,
{
  if left_first {
    select(left, right).await
  } else {
    match select(right, left).await {
      Either::Left(right) => Either::Right(right),
      Either::Right(left) => Either::Left(left),
    }
  }
}

/// Sends every packet of `tx` until the device refuses one turn or `cancel`
/// resolves.
///
/// `cancel_ready` is evaluated before each send because a saturated device keeps
/// the send future ready, which would starve a cancel future that is only polled
/// beside it. `cancel` covers a send that is already parked: it resolves only
/// when the lane or core it watches is gone, so ordinary backpressure keeps the
/// batch instead of dropping it.
pub(super) async fn drain_send<Q, P, C>(
  queue: &mut Q,
  tx: &mut PktBatch,
  cancel_ready: P,
  cancel: C,
) -> Result<SendStop>
where
  Q: TunQueue<Batch = PktBatch>,
  P: Fn() -> bool,
  C: Future<Output = ()>,
{
  let mut cancel = pin!(cancel);
  while !tx.is_empty() {
    if cancel_ready() {
      return Ok(SendStop::Cancelled);
    }
    match select(queue.send_batch(tx), cancel.as_mut()).await {
      Either::Left(res) => {
        if res? == 0 && !tx.is_empty() {
          return Ok(SendStop::Refused);
        }
      }
      Either::Right(()) => return Ok(SendStop::Cancelled),
    }
  }
  Ok(SendStop::Drained)
}

/// Receives one batch, or reports `None` when the retry deadline fires.
///
/// A device that refused a send reports fullness without an edge to wait on, so
/// `retry` bounds its receive by [`SEND_RETRY`]; otherwise the receive edge alone
/// decides. A queue driven outside an `hio` runtime waits on the edge even with
/// `retry`, because a timer needs the executor.
pub(super) async fn recv_wait<Q>(
  queue: &mut Q,
  rx: &mut PktBatch,
  retry: bool,
) -> TunResult<Option<usize>>
where
  Q: TunQueue<Batch = PktBatch>,
{
  if !retry || try_current_driver().is_none() {
    return Ok(Some(queue.recv_batch(rx).await?));
  }
  match select(queue.recv_batch(rx), sleep(SEND_RETRY)).await {
    Either::Left(res) => Ok(Some(res?)),
    Either::Right(()) => Ok(None),
  }
}

/// Polls the network for egress unless it already reported an empty turn or its
/// output batch still holds packets, so a turn never spins on a producer that
/// can only append to an emptied batch.
pub(super) async fn poll_egress<V, H>(
  vnet: &mut V,
  idle: bool,
  out: &mut PktBatch,
  handle: &H,
) -> TunResult<usize>
where
  V: Vnet<PktBatch, H>,
  H: CtlSink,
{
  if idle || !out.is_empty() {
    pending::<TunResult<usize>>().await
  } else {
    vnet.poll_tun_tx(out, handle).await
  }
}

/// Records an egress result, parking the next turn when it produced nothing.
pub(super) fn note_egress(idle: &mut bool, cnt: usize) {
  if cnt == 0 {
    *idle = true;
  }
}

/// Runs one core: attach, turns, detach, with optional control draining.
async fn serve_core<V, H, C, D, S>(
  vnet: &mut V,
  handle: &H,
  driver: D,
  stop: S,
  core: Option<CoreCtl<'_, C>>,
) -> Result<()>
where
  V: Vnet<PktBatch, H>,
  H: CtlSink,
  C: TunCtl,
  D: TurnLoop<V, H>,
  S: Future<Output = ()>,
{
  let body = async {
    let mut driver = driver;
    let loop_res = async {
      vnet.on_attach(handle).await?;
      let mut stop = pin!(stop);
      let mut turn = 0_u32;
      loop {
        let next = match select(stop.as_mut(), driver.turn(turn, vnet, handle)).await {
          Either::Left(()) => Turn::Done,
          Either::Right(res) => res?,
        };
        if next == Turn::Done {
          break;
        }
        // `on_tun_rx` is not cancellation safe, so it runs only once the stop
        // race settled: a stop that wins a turn drops the packet wait, as the
        // split drivers did, but never interrupts a network already consuming
        // the batch.
        driver.dispatch(vnet, handle).await?;
        turn = turn.wrapping_add(1);
        if turn.is_multiple_of(TURN_SLICE) {
          yield_now().await;
        }
      }
      Ok(())
    }
    .await;
    // A fan owner closes its downlink here so the workers finish while this core
    // still detaches; the driver itself lives through `on_detach`.
    driver.close();
    let detach = vnet.on_detach(handle).await;
    drop(driver);
    merge(loop_res, detach)
  };
  match core {
    Some(core) => drive(body, core).await,
    None => body.await,
  }
}

/// Reports the loop failure first, otherwise the detach failure.
fn merge(loop_res: Result<()>, detach: TunResult<()>) -> Result<()> {
  match loop_res {
    Err(err) => Err(err),
    Ok(()) => detach.map_err(Error::Tun),
  }
}

/// Fails when a network asks for more geometry than the device reserves.
///
/// [`TunCfg`] owns the receive buffers, so a network may use less than the
/// configured reservation but never more: the direct path would hand it a
/// block narrower than [`VnetSpec`] promised, and the fan-out path rebuilds
/// replies from `spec`, which the device could not carry.
pub(super) fn check_spec(spec: &VnetSpec, cfg: &TunCfg) -> Result<()> {
  if spec.headroom > cfg.headroom || spec.tailroom > cfg.tailroom || spec.mtu > cfg.mtu {
    return Err(Error::Tun(TunError::NoSpace));
  }
  Ok(())
}

/// Fails before the first packet when the requested geometry cannot fit any
/// pool block, the one check every driver repeats before entering its loop.
pub(super) fn preflight(pool: &PktPool, headroom: u16, tailroom: u16, mtu: u32) -> Result<()> {
  drop(
    pool
      .alloc_one(usize::from(headroom), usize::from(tailroom), mtu as usize)
      .map_err(Error::Tun)?,
  );
  Ok(())
}

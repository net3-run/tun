//! Control-plane driving on the core that owns the device handle.
//!
//! One [`drive`] loop covers both cases: a local watcher spawned on the `hio`
//! runtime stages the first cross-core command, and a hand-driven core
//! with no runtime polls the channel inline instead.

use core::{
  cell::Cell,
  future::{Future, poll_fn},
  pin::pin,
  task::Poll,
};
use std::{rc::Rc, time::Duration};

use hio::{
  Either, JoinHandle, chan::WaitGroup, select, slab::WakerSlot, sync::Notify, time::sleep,
  try_spawn_local,
};
use itun_pkt::PktBatch;
use itun_trait::{TunCtl, Vnet};

use crate::{
  CtlHandle, Result,
  ctl_mesh::{CtlJob, CtlPort, DRAIN_MAX},
  runner::{ExitGuard, TURN_SLICE, TurnLoop, serve_core},
};

/// How long the control core keeps its port open after this core finished.
///
/// The bound covers the port, not the call: the scope still waits for every
/// core's future, so a network that never returns keeps the caller waiting.
/// Once the limit expires, later control submits observe `Closed` instead of
/// queueing into a port nothing will drain.
const CTL_DRAIN_LIMIT: Duration = Duration::from_secs(5);

/// Control state present only on the core that owns the device handle.
pub(super) struct CoreCtl<'a, C> {
  /// Synchronous device handle.
  pub(super) ctl: &'a mut C,
  /// Consumer port of the control inbox.
  pub(super) port: &'a mut CtlPort,
}

/// One command is enough to wake the packet loop. The remaining commands
/// stay in the cross-core FIFO until the device can apply them.
#[derive(Default)]
struct Stage {
  job: Cell<Option<CtlJob>>,
  wake: WakerSlot,
  consumed: Notify,
}

/// Stops the local watcher before the control port enters its shutdown drain.
struct CtlWatchGuard {
  stage: Rc<Stage>,
  handle: JoinHandle<()>,
}

impl Drop for CtlWatchGuard {
  fn drop(&mut self) {
    drop(self.stage.wake.take());
    self.handle.cancel();
    // Release any waiting submitter even if abort only schedules cancellation.
    drop(self.stage.job.take());
  }
}

/// Closes a control port when the driven body ends, including when the caller
/// drops the future instead of awaiting it to completion.
pub(super) struct CloseOnDrop<'a>(pub(super) &'a mut CtlPort);

impl Drop for CloseOnDrop<'_> {
  fn drop(&mut self) {
    // Nothing will drain the port again, so the channel is closed and every
    // waiting submitter observes `Closed` instead of queueing into a dead port.
    self.0.close();
  }
}

/// Applies control commands until all peer cores report completion via `done_wg`.
///
/// The control port lives on this core, so the other cores' `on_detach` reaches
/// the control plane while they finish; the wait is bounded so a core that never
/// reports cannot keep shutdown alive.
pub(super) async fn drain_until<C: TunCtl>(ctl: &mut C, port: &mut CtlPort, done_wg: &WaitGroup) {
  let rx = port.rx_clone();
  // One deadline for the whole wait, not one per wake-up: a busy command stream
  // must not keep renewing it.
  let deadline = sleep(CTL_DRAIN_LIMIT);
  let mut deadline = pin!(deadline);
  let mut wait = pin!(done_wg.wait_async());
  loop {
    let _ = port.apply_pending(ctl, DRAIN_MAX);
    // The deadline is the left arm so a command stream that is always ready
    // cannot hide it; the inner select polls completion before commands.
    match select(deadline.as_mut(), select(wait.as_mut(), rx.recv())).await {
      Either::Left(()) => return,
      Either::Right(Either::Left(())) => return,
      Either::Right(Either::Right(Ok(job))) => CtlPort::apply_one(ctl, job),
      Either::Right(Either::Right(Err(_))) => return,
    }
  }
}

/// Runs one controlled core: the body, then the drain wait, with the port open
/// across both.
///
/// `exit` is dropped once the body ends and before the drain wait, so the other
/// cores learn that this one finished while the control core still applies
/// their `on_detach` commands.
#[expect(
  clippy::too_many_arguments,
  reason = "the control bundle, completion wait group and body form one owned core"
)]
pub(super) async fn serve_ctl_core<C, V, D, S>(
  ctl: &mut C,
  port: &mut CtlPort,
  done_wg: WaitGroup,
  exit: ExitGuard<'_>,
  vnet: &mut V,
  handle: &CtlHandle,
  driver: Result<D>,
  stop: S,
) -> Result<()>
where
  C: TunCtl,
  V: Vnet<PktBatch, CtlHandle>,
  D: TurnLoop<V, CtlHandle>,
  S: Future<Output = ()>,
{
  let guard = CloseOnDrop(port);
  // A rejected packet geometry still drains the control port, so the peers'
  // `on_detach` commands are applied while they finish instead of seeing a
  // closed port at once.
  let res = async {
    let driver = driver?;
    serve_core(
      vnet,
      handle,
      driver,
      stop,
      Some(CoreCtl {
        ctl: &mut *ctl,
        port: &mut *guard.0,
      }),
    )
    .await
  }
  .await;
  drop(exit);
  drain_until(ctl, guard.0, &done_wg).await;
  res
}

/// Applies queued control commands whenever they arrive alongside `body`.
///
/// Spawns one local watcher on the current `hio` runtime so packet wake-ups
/// never re-poll the cross-core `AsyncRx` wait queue. Without a runtime `drive`
/// polls the receiver inline instead, so there is a single entry point rather
/// than a separate pinned fallback.
pub(super) async fn drive<C, F>(body: F, core: CoreCtl<'_, C>) -> Result<()>
where
  C: TunCtl,
  F: Future<Output = Result<()>>,
{
  let CoreCtl { ctl, port } = core;
  let stage = Rc::new(Stage::default());
  let watcher = Rc::clone(&stage);
  let rx = port.rx_clone();
  let handle = try_spawn_local(async move {
    while let Ok(job) = rx.recv().await {
      watcher.job.set(Some(job));
      if let Some(waker) = watcher.wake.take() {
        waker.wake();
      }
      // Never drain an unbounded producer stream on the packet core.
      watcher.consumed.notified().await;
    }
  });

  let mut body = pin!(body);
  let Ok(handle) = handle else {
    let rx = port.rx_clone();
    port.apply_pending(ctl, DRAIN_MAX);
    let mut recv = pin!(rx.recv());
    return poll_fn(|cx| {
      for _ in 0..TURN_SLICE {
        if let Poll::Ready(res) = body.as_mut().poll(cx) {
          return Poll::Ready(res);
        }
        // The port owns a sender for the entire drive.
        let Poll::Ready(Ok(job)) = recv.as_mut().poll(cx) else {
          return Poll::Pending;
        };
        CtlPort::apply_one(ctl, job);
        port.apply_pending(ctl, DRAIN_MAX - 1);
        recv.set(rx.recv());
      }
      // hio's yield_now is a no-op without an executor.
      cx.waker().wake_by_ref();
      Poll::Pending
    })
    .await;
  };

  let guard = CtlWatchGuard { stage, handle };
  poll_fn(|cx| {
    // Apply the oldest command before reading any later ones from the FIFO.
    if let Some(job) = guard.stage.job.take() {
      CtlPort::apply_one(ctl, job);
      guard.stage.consumed.notify_one();
      port.apply_pending(ctl, DRAIN_MAX - 1);
    } else {
      port.apply_pending(ctl, DRAIN_MAX);
    }
    for _ in 0..TURN_SLICE {
      if let Poll::Ready(res) = body.as_mut().poll(cx) {
        return Poll::Ready(res);
      }
      // The body itself can submit a command and await its reply.
      if port.apply_pending(ctl, DRAIN_MAX) == 0 {
        drop(guard.stage.wake.refresh(cx.waker()));
        return Poll::Pending;
      }
    }
    // Yield to sibling tasks even if producers continuously refill the queue.
    cx.waker().wake_by_ref();
    Poll::Pending
  })
  .await
}

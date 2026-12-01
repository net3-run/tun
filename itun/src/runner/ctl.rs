//! Control-plane driving on the core that owns the device handle.
//!
//! One [`drive`] loop covers both cases: a local watcher spawned on the `hio`
//! runtime moves cross-core commands into a local queue, and a hand-driven core
//! with no runtime polls the channel inline instead.

use core::{
  cell::RefCell,
  future::{Future, poll_fn},
  pin::{Pin, pin},
  task::{Context, Poll, Waker},
};
use std::{collections::VecDeque, rc::Rc, time::Duration};

use hio::{Either, JoinHandle, select, time::sleep, try_spawn_local};
use itun_pkt::PktBatch;
use itun_trait::{TunCtl, Vnet};

use crate::{
  CtlHandle, Result,
  ctl_mesh::{CtlJob, CtlPort, DRAIN_MAX},
  runner::{DoneRx, ExitGuard, TURN_SLICE, TurnLoop, serve_core},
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

/// Aborts the detached control watcher on exit or drop and discards the jobs it
/// staged, so waiting submitters observe `Closed`.
struct CtlWatchGuard<'a> {
  port: &'a mut CtlPort,
  pending: Rc<RefCell<VecDeque<CtlJob>>>,
  wake: Rc<RefCell<Option<Waker>>>,
  handle: Option<JoinHandle<()>>,
}

impl Drop for CtlWatchGuard<'_> {
  fn drop(&mut self) {
    self.wake.borrow_mut().take();
    if let Some(handle) = self.handle.take() {
      handle.abort();
    }
    // Nothing will apply the staged jobs again; dropping them hands their
    // `Closed` to the waiting submitters. The port itself stays open until the
    // outermost scope closes it, because the control core keeps draining while
    // the other cores run `on_detach`.
    self.pending.borrow_mut().clear();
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

/// Applies control commands until `want` cores reported completion.
///
/// The control port lives on this core, so the other cores' `on_detach` reaches
/// the control plane while they finish; the wait is bounded so a core that never
/// reports cannot keep shutdown alive.
pub(super) async fn drain_until<C: TunCtl>(
  ctl: &mut C,
  port: &mut CtlPort,
  done_rx: &mut DoneRx,
  want: usize,
) {
  let rx = port.rx_clone();
  // One deadline for the whole wait, not one per wake-up: a busy command stream
  // must not keep renewing it.
  let deadline = sleep(CTL_DRAIN_LIMIT);
  let mut deadline = pin!(deadline);
  let mut got = 0usize;
  while got < want {
    let _ = port.apply_pending(ctl, DRAIN_MAX);
    // The deadline is the left arm so a command stream that is always ready
    // cannot hide it; the inner select polls completion before commands.
    match select(deadline.as_mut(), select(done_rx.recv(), rx.recv())).await {
      Either::Left(()) => return,
      Either::Right(Either::Left(Ok(()))) => got += 1,
      Either::Right(Either::Left(Err(_))) => return,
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
  reason = "the control bundle, completion channel and body form one owned core"
)]
pub(super) async fn serve_ctl_core<C, V, D, S>(
  ctl: &mut C,
  port: &mut CtlPort,
  done_rx: DoneRx,
  core_cnt: usize,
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
  let mut done = done_rx;
  drain_until(ctl, guard.0, &mut done, core_cnt).await;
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
  let pending = Rc::new(RefCell::new(VecDeque::new()));
  let wake = Rc::new(RefCell::new(None::<Waker>));
  let rx_w = port.rx_clone();
  let pending_w = Rc::clone(&pending);
  let wake_w = Rc::clone(&wake);

  // The watcher only moves commands into `pending`; the guard below aborts it
  // before dropping the port, and closing the channel ends the loop on its own.
  let handle = try_spawn_local(async move {
    while let Ok(job) = rx_w.recv().await {
      {
        let mut q = pending_w.borrow_mut();
        q.push_back(job);
        while let Ok(more) = rx_w.try_recv() {
          q.push_back(more);
        }
      }
      if let Some(waker) = wake_w.borrow_mut().take() {
        waker.wake();
      }
    }
  })
  .ok();

  let mut body = pin!(body);
  match handle {
    // A watcher keeps the cross-core receiver off this core's poll queue.
    Some(handle) => {
      let guard = CtlWatchGuard {
        port,
        pending,
        wake,
        handle: Some(handle),
      };
      let mut turns = 0_u32;
      poll_fn(|cx| {
        loop {
          if let Poll::Ready(res) = pump(
            cx,
            body.as_mut(),
            &mut *ctl,
            &mut *guard.port,
            &mut guard.pending.borrow_mut(),
          ) {
            return Poll::Ready(res);
          }
          let drained =
            guard
              .port
              .apply_pending_with(&mut *ctl, &mut guard.pending.borrow_mut(), DRAIN_MAX);
          if drained > 0 {
            // A command flood must not monopolize the executor: return to it
            // every `TURN_SLICE` batches and wake ourselves to keep applying.
            turns += 1;
            if turns >= TURN_SLICE {
              turns = 0;
              cx.waker().wake_by_ref();
              return Poll::Pending;
            }
            continue;
          }
          turns = 0;
          let mut slot = guard.wake.borrow_mut();
          if slot.as_ref().is_none_or(|prev| !prev.will_wake(cx.waker())) {
            *slot = Some(cx.waker().clone());
          }
          return Poll::Pending;
        }
      })
      .await
    }
    // Without a runtime the loop polls the receiver inline, so a command still
    // wakes the body.
    None => {
      let guard = CtlWatchGuard {
        port,
        pending,
        wake,
        handle: None,
      };
      let rx = guard.port.rx_clone();
      let mut ctl_fut = pin!(rx.recv());
      let mut ctl_open = true;
      poll_fn(|cx| {
        loop {
          if let Poll::Ready(res) = pump(
            cx,
            body.as_mut(),
            &mut *ctl,
            &mut *guard.port,
            &mut guard.pending.borrow_mut(),
          ) {
            return Poll::Ready(res);
          }
          if !ctl_open {
            return Poll::Pending;
          }
          match ctl_fut.as_mut().poll(cx) {
            Poll::Pending => return Poll::Pending,
            Poll::Ready(Ok(job)) => {
              CtlPort::apply_one(&mut *ctl, job);
              let _ = guard.port.apply_pending_with(
                &mut *ctl,
                &mut guard.pending.borrow_mut(),
                DRAIN_MAX.saturating_sub(1),
              );
              ctl_fut.set(rx.recv());
            }
            Poll::Ready(Err(_)) => {
              ctl_open = false;
              return Poll::Pending;
            }
          }
        }
      })
      .await
    }
  }
}

/// Applies staged commands and polls the driven body once.
fn pump<C: TunCtl, F: Future<Output = Result<()>>>(
  cx: &mut Context<'_>,
  mut body: Pin<&mut F>,
  ctl: &mut C,
  port: &mut CtlPort,
  pending: &mut VecDeque<CtlJob>,
) -> Poll<Result<()>> {
  let _ = port.apply_pending_with(ctl, pending, DRAIN_MAX);
  body.as_mut().poll(cx)
}

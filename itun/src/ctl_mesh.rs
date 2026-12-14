//! Lock-free control handle and its single consumer.
//!
//! A [`CtlServer`] owns the device control handle and an unbounded lock-free
//! [`hio::chan::mpmc`] channel. Producers hold a cheap [`CtlHandle`], which is
//! `'static + Send + Sync + Clone` and queues a command paired with a one-shot
//! reply cell; the control core awaits or drains commands without polling.

use std::{collections::VecDeque, mem::replace};

use hio::{
  Either,
  chan::{
    CloseHandle, MAsyncRx, MAsyncTx,
    mpmc::{Null, Seg, null_async, unbounded_async},
    oneshot,
  },
  select,
};
use itun_trait::{CtlCmd, CtlSink, Result as TunResult, TunCtl, TunError};

/// Commands one drain turn applies before the runner returns to packets.
pub(crate) const DRAIN_MAX: usize = 64;

/// One queued command with its reply slot.
pub(crate) struct CtlJob {
  /// Requested change.
  cmd: CtlCmd,
  /// Reply cell answered once the control core applies `cmd`.
  reply: oneshot::OneshotTx<TunResult<()>>,
}

/// Consumer half of the control channel.
pub(crate) struct CtlPort {
  /// Sender cloned into [`CtlHandle`]s.
  tx: MAsyncTx<Seg<CtlJob>>,
  /// Receiver drained on the control core.
  rx: MAsyncRx<Seg<CtlJob>>,
  /// Closing handle of the shutdown gate.
  ///
  /// Dropping it resolves the gate future every handle waits on, which is the
  /// only shutdown signal that does not depend on the queue being drained: a job
  /// that a racing submit enqueued after the last drain still leaves its caller
  /// with `Closed` instead of a reply that never comes.
  gate: CloseHandle<Null>,
  /// Receiver half cloned into handles.
  gate_rx: MAsyncRx<Null>,
}

impl CtlPort {
  /// Builds an empty control port.
  fn new() -> Self {
    let (tx, rx) = unbounded_async();
    let (gate, gate_rx) = null_async();
    Self {
      tx,
      rx,
      gate,
      gate_rx,
    }
  }

  /// Cloneable handle usable from the same core or any worker core.
  pub(crate) fn handle(&self) -> CtlHandle {
    CtlHandle {
      tx: self.tx.clone(),
      gate: self.gate_rx.clone(),
    }
  }

  /// Clones the underlying receiver handle for a local watcher task.
  pub(crate) fn rx_clone(&self) -> MAsyncRx<Seg<CtlJob>> {
    self.rx.clone()
  }

  /// Closes this generation and opens a fresh empty one.
  ///
  /// The runner calls this on shutdown. Every waiting submitter then observes
  /// `Closed`, which needs both halves of the contract:
  ///
  /// - dropping the gate releases a submit that is parked on a reply, even one
  ///   whose job reached the queue after the last drain and will never be
  ///   applied;
  /// - dropping this generation's receiver and draining what is already queued
  ///   releases the submitters that never got as far as waiting.
  ///
  /// The fresh pair keeps the server usable by a later run on the same device.
  pub(crate) fn close(&mut self) {
    let (tx, rx) = unbounded_async();
    let (gate, gate_rx) = null_async();
    let old = replace(
      self,
      Self {
        tx,
        rx,
        gate,
        gate_rx,
      },
    );
    // Dropping the gate first wakes every submitter that is already waiting,
    // before anything else has a chance to enqueue another job.
    drop(old.gate);
    drop(old.tx);
    while old.rx.try_recv().is_ok() {}
  }

  /// Applies one queued command and replies to its caller.
  pub(crate) fn apply_one<C: TunCtl>(ctl: &mut C, job: CtlJob) {
    let res = ctl.apply_cmd(job.cmd);
    let _ = job.reply.send(res);
  }

  /// Applies up to `max` buffered commands in FIFO order (`local` -> `rx`).
  pub(crate) fn apply_pending_with<C: TunCtl>(
    &mut self,
    ctl: &mut C,
    local: &mut VecDeque<CtlJob>,
    max: usize,
  ) -> usize {
    let mut applied = 0;
    while applied < max {
      let job = if let Some(job) = local.pop_front() {
        job
      } else if let Ok(job) = self.rx.try_recv() {
        job
      } else {
        break;
      };
      Self::apply_one(ctl, job);
      applied += 1;
    }
    applied
  }

  /// Applies up to `max` buffered commands without awaiting and answers callers.
  ///
  /// Returns how many commands were applied. A failed command is reported to
  /// its caller; the server keeps running so one rejected change cannot take
  /// the whole device down.
  pub(crate) fn apply_pending<C: TunCtl>(&mut self, ctl: &mut C, max: usize) -> usize {
    self.apply_pending_with(ctl, &mut VecDeque::new(), max)
  }
}

/// Cloneable control handle handed to downstream tasks.
///
/// Any clone may submit a command from any core at any time; the returned
/// future resolves once the control core applied it and immediately wakes the
/// control core without polling timers.
#[derive(Clone)]
pub struct CtlHandle {
  /// Lock-free MPMC sender into the control port.
  tx: MAsyncTx<Seg<CtlJob>>,
  /// Resolves once the run that owns the port has closed.
  gate: MAsyncRx<Null>,
}

impl CtlSink for CtlHandle {
  /// Submits one command and waits for the control core to apply it.
  ///
  /// A handle minted for a finished run gets `Closed` at once; one minted while
  /// no runner owns the server waits for the next run, because that is when a
  /// control core exists to apply the command.
  async fn submit(&self, cmd: CtlCmd) -> TunResult<()> {
    if self.gate.is_closed() {
      return Err(TunError::Closed);
    }
    let (tx, rx) = oneshot::channel();
    if self.tx.try_send(CtlJob { cmd, reply: tx }).is_err() {
      return Err(TunError::Closed);
    }
    match select(rx, self.gate.recv()).await {
      Either::Left(Ok(res)) => res,
      // The server dropped before applying the command.
      Either::Left(Err(_)) => Err(TunError::Closed),
      // The run ended; this job will never be applied.
      Either::Right(_) => Err(TunError::Closed),
    }
  }
}

/// Device control server that drains commands on the control core.
///
/// It owns the synchronous [`TunCtl`] so producers never touch the device
/// directly: one command costs an MPSC enqueue on the caller and one system
/// call on the control core.
pub struct CtlServer<C> {
  /// Synchronous device handle.
  ctl: C,
  /// Lock-free control port.
  port: CtlPort,
}

impl<C: TunCtl> CtlServer<C> {
  /// Builds a server around an open device control handle.
  pub fn new(ctl: C) -> Self {
    Self {
      ctl,
      port: CtlPort::new(),
    }
  }

  /// Device control handle owned by the server.
  pub fn ctl(&self) -> &C {
    &self.ctl
  }

  /// Creates a cloneable producer handle usable from any core.
  ///
  /// The handle belongs to the current generation: once the run that owns this
  /// server ends, every command it carries answers `Closed`. A handle created
  /// while no run owns the server waits for the next run, because that is when a
  /// control core exists to apply its commands.
  pub fn handle(&self) -> CtlHandle {
    self.port.handle()
  }

  /// Splits the server into the device handle and the consumer port.
  pub(crate) fn split(&mut self) -> (&mut C, &mut CtlPort) {
    (&mut self.ctl, &mut self.port)
  }

  /// Consumes the server into its device handle, consumer port, and a handle.
  pub(crate) fn into_parts(self) -> (C, CtlPort, CtlHandle) {
    let handle = self.port.handle();
    (self.ctl, self.port, handle)
  }
}

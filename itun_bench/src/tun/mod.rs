//! End-to-end pipeline benchmarks.
//!
//! The rootless case drives `serve_local` over a `MockTunPair`: the peer
//! endpoint injects a request, the virtual network echoes it, and the peer
//! consumes the reply, so one round trip covers device receive, filter, pool
//! allocation, virtual-network dispatch and device transmit.
//!
//! With `--real-tun` the same echo runs over a real device: `/dev/net/tun` on
//! Linux (`itun+vnet_hdr` and `itun`), `utun` on macOS and Wintun on Windows
//! (`itun`), and optionally over `tun-rs` as the competitor. Both row kinds
//! report the payload the caller handed the device, so the two sides stay
//! comparable across platforms.
//!
//! Every backend implements [`Backend`] and is wrapped in the single
//! [`EchoCase`] measurement shell, so timing, stall detection, fingerprinting
//! and failure reporting live in one place while the cases keep only their
//! device setup and round-trip driver.

use core::{cell::Cell, future::Future, pin::pin};
use std::{net::Ipv6Addr, rc::Rc};

use hio::{join, sync::Notify};
use ihash::hash64;
use itun::{CtlServer, serve_local};
use itun_pkt::{BATCH_CAP, PktBatch, PktBuf, PktPool, echo_swap};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCtl, TunPkt, TunQueue, Vnet, VnetSpec,
};

use crate::base::{Amt, Opt, Row, SyncCase};

mod mock;
#[cfg(any(unix, target_os = "windows"))]
mod real;
#[cfg(any(unix, target_os = "windows"))]
mod sock;
#[cfg(any(unix, target_os = "windows"))]
mod udp;

/// Scene of the rootless `serve_local` pipeline.
const SCENE_PIPE: &str = "serve_local";

/// Scene of the privileged real TUN comparison.
const SCENE_REAL: &str = "real_tun";

/// Implementation name of the itun cases.
const IMP_ITUN: &str = "itun";

/// Interface MTU of the mock and real devices.
const MTU: u16 = 1500;

/// Bytes reserved before every pipeline payload.
const HEADROOM: usize = 128;

/// Bytes reserved after every pipeline payload.
const TAILROOM: usize = 32;

/// Payload bytes of one pipeline packet.
const PKT_BYTE: usize = 1200;

/// Round trips kept in flight at once.
const IN_FLIGHT: usize = 64;

/// Hard bound of loop turns, so a broken echo path cannot spin forever even
/// when the progress flags never settle.
const TURN_MAX: u32 = 1 << 21;

/// Source address used by the mock pair.
const MOCK_SRC: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0xbe, 0, 0, 0, 0, 2);

/// Destination address used by the mock pair.
const MOCK_DST: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0xbe, 0, 0, 0, 0, 1);

/// Cross-half flags of one pipeline run.
#[derive(Clone, Default)]
struct Gate {
  /// Producer finished.
  done: Rc<Cell<bool>>,
  /// Producer hit a traffic error.
  failed: Rc<Cell<bool>>,
  /// Serving half finished.
  served: Rc<Cell<bool>>,
  /// Notifies `stop_when` once `done` is set.
  stop: Rc<Notify>,
  /// Notifies the traffic driver when the serving half exits.
  served_wake: Rc<Notify>,
}

impl Gate {
  /// Clears every flag before a new run.
  fn reset(&self) {
    self.done.set(false);
    self.failed.set(false);
    self.served.set(false);
    // A notification stored between runs leaves one permit; `enable` consumes
    // it without registering a waker, so the next run starts from idle.
    let _ = pin!(self.stop.notified()).enable();
    let _ = pin!(self.served_wake.notified()).enable();
  }
}

/// Virtual network that swaps addresses and ports, then sends the packet back.
struct EchoVnet {
  /// Shared run flags.
  gate: Gate,
  /// Packets waiting on the transmit half.
  tx_li: Vec<PktBuf>,
}

impl EchoVnet {
  /// Builds an idle echo network.
  fn new() -> Self {
    Self {
      gate: Gate::default(),
      tx_li: Vec::with_capacity(BATCH_CAP),
    }
  }

  /// Clears flags and pending echoes before a new run.
  fn reset(&mut self) {
    self.gate.reset();
    self.tx_li.clear();
  }

  /// Shared run flags.
  fn gate(&self) -> Gate {
    self.gate.clone()
  }
}

impl<H: CtlSink> Vnet<PktBatch, H> for EchoVnet {
  fn spec(&self) -> VnetSpec {
    VnetSpec {
      headroom: HEADROOM as u16,
      tailroom: TAILROOM as u16,
      mtu: u32::from(MTU),
    }
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &H) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      if echo_swap(pkt.payload_mut()) {
        self.tx_li.push(pkt);
      }
    }
    Ok(())
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &H) -> TunResult<usize> {
    let room = BATCH_CAP.saturating_sub(batch.len());
    let take = self.tx_li.len().min(room);
    for pkt in self.tx_li.drain(..take) {
      batch.push(pkt);
    }
    Ok(take)
  }
}

/// Resolves once the producer finished.
async fn stop_when(gate: Gate) {
  while !gate.done.get() {
    gate.stop.notified().await;
  }
}

/// Marks the shared flag when the serving half finishes, however it finishes.
async fn mark_done<F: Future>(fut: F, gate: Gate) -> F::Output {
  let out = fut.await;
  gate.served.set(true);
  gate.served_wake.notify_one();
  out
}

/// Serves one device queue beside one traffic driver until both finish.
///
/// The backend only supplies the queue and its driver; starting the serving
/// half, arming the stop gate and joining both halves lives here.
async fn serve_drive<Q, C, P>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: &PktPool,
  vnet: &mut EchoVnet,
  gate: &Gate,
  prod: P,
) -> (Result<(), itun::Error>, P::Output)
where
  Q: TunQueue<Batch = PktBatch>,
  C: TunCtl,
  P: Future,
{
  let serve = mark_done(
    serve_local(queue, server, pool.clone(), vnet, stop_when(gate.clone())),
    gate.clone(),
  );
  join(serve, prod).await
}

/// One backend's round-trip driver.
///
/// A backend owns its device, socket and runtime and only has to move one batch
/// of round trips; the shared [`EchoCase`] shell turns that into a row.
trait Backend {
  /// Runs `target` round trips and returns how many echoes came back.
  ///
  /// `capture`, when set, keeps the first echo for the fingerprint.
  fn round_trip(&mut self, target: usize, capture: Option<&mut Vec<u8>>) -> Result<usize, String>;
}

/// Measurement shell shared by every pipeline backend.
///
/// The timed path never copies an echo: `capture` is only passed by `digest`,
/// so a timed sample pays no per-packet memcpy. A round trip that falls short
/// is published as a skipped row rather than a diluted sample, matching the
/// packet-path cases.
struct EchoCase<B> {
  /// Backend-specific device and driver state.
  backend: B,
  /// Implementation name of this configuration.
  imp: &'static str,
  /// Wire bytes of one request.
  msg_byte: usize,
  /// First echo of the digest round trip.
  capture: Vec<u8>,
  /// Failure observed on the last run.
  err: Option<String>,
}

impl<B: Backend> EchoCase<B> {
  /// Wraps one backend in the shared measurement shell.
  fn new(backend: B, imp: &'static str, msg_byte: usize) -> Self {
    Self {
      backend,
      imp,
      msg_byte,
      capture: Vec::new(),
      err: None,
    }
  }
}

impl<B: Backend> SyncCase for EchoCase<B> {
  const NAME: &'static str = IMP_ITUN;

  fn imp(&self) -> &'static str {
    self.imp
  }

  fn run(&mut self, iter: u64) -> Amt {
    let target = usize::try_from(iter).unwrap_or(usize::MAX);
    let res = self.backend.round_trip(target, None);
    let done = res.as_ref().copied().unwrap_or(0).min(target);
    self.err = match res {
      Ok(_) if done < target => Some(format!("round trip stalled at {done} of {target}")),
      Ok(_) => None,
      Err(err) => Some(err),
    };
    Amt::new(done as u64 * 2, done as u64 * 2 * self.msg_byte as u64)
  }

  fn digest(&mut self) -> u64 {
    // The fingerprint covers the bytes the device actually echoed, not just the
    // template the case generates. An empty capture is reported as a failure so
    // the row becomes a skip instead of publishing a zero fingerprint that would
    // read as a cross-host mismatch.
    self.capture.clear();
    if self.backend.round_trip(1, Some(&mut self.capture)).is_err() || self.capture.is_empty() {
      self
        .err
        .get_or_insert_with(|| String::from("digest round trip carried no echo"));
      return 0;
    }
    hash64(&self.capture)
  }

  fn failure(&self) -> Option<String> {
    self.err.clone()
  }
}

/// Runs the end-to-end suite.
pub(crate) fn suite(opt: &Opt) -> Vec<Row> {
  let mut row_li = Vec::new();
  if opt.keep(SCENE_PIPE, IMP_ITUN) {
    row_li.push(mock::suite(opt));
  }
  if opt.real_tun() {
    #[cfg(any(unix, target_os = "windows"))]
    row_li.extend(real::suite(opt));
    #[cfg(not(any(unix, target_os = "windows")))]
    if opt.keep(SCENE_REAL, IMP_ITUN) {
      row_li.push(skip_row(
        SCENE_REAL,
        IMP_ITUN,
        "rt",
        String::from("real TUN is Unix/Windows-only"),
      ));
    }
  }
  row_li
}

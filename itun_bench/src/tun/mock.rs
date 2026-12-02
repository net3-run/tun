//! Rootless `serve_local` pipeline over an in-memory `MockTunPair`.

use std::time::Duration;

use hio::{Either, Runtime, RuntimeBuilder, select, time::sleep};
use itun::{
  CtlServer,
  mock::{MockSide, MockTunCtl, MockTunPair, MockTunQueue},
};
use itun_pkt::{BATCH_CAP, PktBatch, PktPool, udp6};
use itun_trait::{Result as TunResult, TunBatch, TunCfg, TunError, TunPkt, TunQueue};

use super::{
  Backend, EchoCase, EchoVnet, HEADROOM, IMP_ITUN, IN_FLIGHT, MOCK_DST, MOCK_SRC, MTU, PKT_BYTE,
  SCENE_PIPE, TAILROOM, TURN_MAX, serve_drive,
};
use crate::base::{CAL_MAX, Opt, Row, measure, skip_row};

/// One empty receive window of the mock pipeline, and how many in a row mean
/// the echo path is dead.
///
/// The receive half waits on a timer instead of polling a yield: a yield that
/// wins the race against a ready packet skips one drain opportunity, and under
/// load that is enough to overflow the bounded ring and lose the tail of the
/// run.
const STALL_WAIT: Duration = Duration::from_millis(5);

/// Empty receive windows tolerated before a row is reported as stalled.
const STALL_MAX: u32 = 40;

/// Mock device, peer endpoint and runtime of the rootless pipeline.
struct MockBackend {
  /// Device-side queue handed to `serve_local`.
  queue: MockTunQueue,
  /// Peer queue used to inject requests and consume echoes.
  peer: MockTunQueue,
  /// Control server of the device side.
  server: CtlServer<MockTunCtl>,
  /// Packet pool of the serving half.
  pool: PktPool,
  /// Echo network.
  vnet: EchoVnet,
  /// Runtime that drives the pipeline.
  rt: Runtime,
  /// Wire bytes of one request.
  msg: Vec<u8>,
}

impl MockBackend {
  /// Builds one rootless pair and its runtime.
  fn new() -> crate::Result<EchoCase<Self>> {
    let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(u32::from(MTU));
    let MockTunPair { side_a, side_b } = MockTunPair::new(&cfg)?;
    let MockSide { ctl, queue_li } = side_a;
    let queue = queue_li.into_iter().next().ok_or(TunError::NotFound)?;
    let peer = side_b
      .queue_li
      .into_iter()
      .next()
      .ok_or(TunError::NotFound)?;
    let msg = udp6(MOCK_SRC, MOCK_DST, 5001, 5002, &[0x5a_u8; PKT_BYTE]);
    let byte = msg.len();
    let case = Self {
      queue,
      peer,
      server: CtlServer::new(ctl),
      pool: PktPool::new(),
      vnet: EchoVnet::new(),
      rt: RuntimeBuilder::new().build()?,
      msg,
    };
    Ok(EchoCase::new(case, IMP_ITUN, byte))
  }
}

impl Backend for MockBackend {
  fn round_trip(&mut self, target: usize, capture: Option<&mut Vec<u8>>) -> Result<usize, String> {
    self.vnet.reset();
    let gate = self.vnet.gate();
    let Self {
      queue,
      peer,
      server,
      pool,
      vnet,
      rt,
      msg,
    } = self;
    let prod = drive_mock(peer, pool, msg, gate.clone(), target, capture);
    let (serve_res, prod_res) = rt.block_on(serve_drive(queue, server, pool, vnet, &gate, prod));
    if let Err(err) = serve_res {
      return Err(format!("{err}"));
    }
    prod_res.map_err(|err| format!("mock traffic path failed: {err}"))
  }
}

/// Runs the rootless case.
pub(super) fn suite(opt: &Opt) -> Row {
  match MockBackend::new() {
    Ok(mut case) => measure(SCENE_PIPE, &mut case, opt, CAL_MAX, "rt"),
    Err(err) => skip_row(SCENE_PIPE, IMP_ITUN, "rt", format!("{err}")),
  }
}

/// Injects requests and consumes echoes until both halves reach the target.
///
/// `capture` receives the payload of the first echo, for the fingerprint; the
/// timed path passes `None` and pays no copy per packet.
async fn drive_mock_inner(
  queue: &mut MockTunQueue,
  pool: &PktPool,
  msg: &[u8],
  target: usize,
  mut capture: Option<&mut Vec<u8>>,
) -> TunResult<usize> {
  let mut sent = 0_usize;
  let mut recv = 0_usize;
  let mut idle = 0_u32;
  let mut turn = 0_u32;
  let mut tx = PktBatch::with_capacity(pool.clone(), IN_FLIGHT);
  let mut rx = PktBatch::with_capacity(pool.clone(), BATCH_CAP);
  while sent < target || recv < target {
    // The idle counter alone cannot bound this loop: when the echo path drops
    // every packet, `served` never turns true and the counter would only grow.
    // A hard turn limit turns a broken echo path into a failed row instead of
    // a spinning core.
    if idle > STALL_MAX || turn >= TURN_MAX {
      break;
    }
    let mut progress = false;
    if sent < target {
      if tx.is_empty() {
        let want = (target - sent).min(IN_FLIGHT);
        for _ in 0..want {
          let Ok(mut pkt) = pool.alloc_one(HEADROOM, TAILROOM, msg.len()) else {
            break;
          };
          if !pkt.put_payload(msg) {
            break;
          }
          tx.push(pkt);
        }
      }
      if !tx.is_empty() {
        let got = queue.send_batch(&mut tx).await?;
        if got > 0 {
          sent += got;
          progress = true;
        }
      }
    }
    if recv < target {
      rx.clear();
      let got = match select(queue.recv_batch(&mut rx), sleep(STALL_WAIT)).await {
        Either::Left(res) => res?,
        Either::Right(()) => 0,
      };
      if got > 0 {
        recv += got;
        progress = true;
        // Only the fingerprint round trip keeps the bytes; the timed path passes
        // no capture, so it pays no copy per echoed packet.
        if let Some(capture) = capture.as_deref_mut()
          && capture.is_empty()
          && let Some(pkt) = rx.slice().first()
        {
          capture.extend_from_slice(pkt.payload());
        }
      }
    }
    turn += 1;
    if progress {
      idle = 0;
    } else {
      idle += 1;
    }
  }
  Ok(recv)
}

/// Runs the injecting half and records its completion flags.
async fn drive_mock(
  queue: &mut MockTunQueue,
  pool: &PktPool,
  msg: &[u8],
  gate: super::Gate,
  target: usize,
  capture: Option<&mut Vec<u8>>,
) -> TunResult<usize> {
  let res = drive_mock_inner(queue, pool, msg, target, capture).await;
  gate.done.set(true);
  gate.stop.notify_one();
  res
}

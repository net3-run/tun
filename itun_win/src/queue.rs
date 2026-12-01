//! Packet path over the Wintun shared rings.
//!
//! Receive copies each ring packet straight into a pooled buffer and releases
//! the ring slot before touching the next one, so a batch costs one copy per
//! packet and no system call. When the ring runs dry the queue hands the
//! session's read-wait event to the IOCP wait-packet bridge, which parks the
//! task without a polling thread. Transmit reserves a ring slot, copies the
//! payload in and commits it, splitting offloaded super-packets first because
//! Wintun has no segmentation offload of its own.

use core::{ptr, slice};
use std::{io::Error as IoError, rc::Rc, time::Duration};

use hio::{
  Either, select,
  time::sleep,
  try_current_driver,
  watch::{RawPollKind, wait_raw_fd},
  yield_now,
};
use itun_pkt::{BATCH_CAP, FilterCfg, Ipv6View, PktBatch, PktBuf, wire_ready};
use itun_trait::{Result as TunResult, TunBatch, TunError, TunPkt, TunQueue};

use crate::wintun::Session;

/// Receive turns one call may spend, bounding the loop even when every ring
/// packet is filtered away as noise; the task returns to `stop` and its other
/// futures between batches instead of starving a whole core.
const TURN_MAX: usize = 64;

/// Retries one send turn spends on a full ring before reporting back.
///
/// Wintun has no send-waitable event, and the caller only retries after a
/// device turn, so a full ring with no incoming traffic would otherwise stall
/// the egress until the next receive. Yielding lets the adapter drain the ring
/// on its own thread; a ring still full after the budget keeps its packets for
/// the next turn as the contract allows.
const SEND_BUSY_SPIN: u32 = 4;

/// Deadline of one read-wait park.
///
/// A synchronous event handle never reports `hup` or `err`, so an adapter that
/// disappears would leave the task parked forever; the park is bounded and the
/// next receive turns the missing adapter into `ERROR_HANDLE_EOF`. The bound is
/// far above packet inter-arrival time, so it costs one wake-up per period only
/// while the queue is idle.
const PARK_POLL: Duration = Duration::from_secs(1);

/// Receive and transmit queue of one Wintun session.
///
/// Wintun exposes a single shared ring pair per adapter, so the device opens one
/// queue and the facade fans packets out by flow hash when it needs more cores.
pub struct WinTunQueue {
  session: Rc<Session>,
  filter: FilterCfg,
  headroom: usize,
  tailroom: usize,
}

impl WinTunQueue {
  /// Builds a queue on `session` with the reservations and filter of `cfg`.
  pub(crate) fn new(session: Rc<Session>, headroom: u16, tailroom: u16, filter: FilterCfg) -> Self {
    Self {
      session,
      filter,
      headroom: usize::from(headroom),
      tailroom: usize::from(tailroom),
    }
  }

  /// Parks until the session's read-wait event turns signalled, or the park
  /// deadline expires.
  ///
  /// A synchronous event handle never reports `hup` or `err` from the watcher,
  /// so the deadline is what lets the next receive notice a vanished adapter
  /// (`ERROR_HANDLE_EOF`) instead of parking forever.
  async fn wait_readable(&self) -> TunResult<()> {
    // The watcher needs a runtime; a caller driving the queue by hand gets a
    // refusal instead of the panic `current_driver` raises, matching the macOS
    // backend.
    if try_current_driver().is_none() {
      return Err(TunError::NotSupported);
    }
    match select(
      wait_raw_fd(self.session.read_event, RawPollKind::Read),
      sleep(PARK_POLL),
    )
    .await
    {
      Either::Left(ready) => ready
        .map(|_| ())
        .map_err(|err| TunError::Io(IoError::from(err))),
      // The deadline fired: the caller drains the ring again, which is where a
      // missing adapter surfaces.
      Either::Right(()) => Ok(()),
    }
  }
}

impl TunQueue for WinTunQueue {
  type Batch = PktBatch;

  fn queue_idx(&self) -> u16 {
    0
  }

  async fn recv_batch(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    let mut got = 0usize;
    let mut waited = false;
    let mut turn = 0usize;
    // The turn bound is checked before the ring is drained: checking after
    // would discard a packet the kernel already handed over, losing one in
    // every `TURN_MAX` under a burst.
    while got < BATCH_CAP && turn < TURN_MAX {
      let Some((pkt, size)) = self.session.receive()? else {
        // Only the first packet of a turn parks the task; a ring that ran dry
        // after delivering packets returns them immediately so the caller can
        // process the batch before waiting again.
        if got == 0 && !waited {
          waited = true;
          self.wait_readable().await?;
          continue;
        }
        break;
      };
      turn += 1;
      let stored = {
        // SAFETY: `pkt` points to `size` bytes of the live ring; the slot is
        // released below, after the packet has been copied out.
        let raw = unsafe { slice::from_raw_parts(pkt, size) };
        match Ipv6View::parse(raw) {
          Some(view) if view.should_keep(self.filter) => {
            let flow_hash = view.flow_hash();
            let mut buf = match batch.alloc_one(self.headroom, self.tailroom, size) {
              Ok(buf) => buf,
              Err(err) => {
                self.session.release(pkt);
                return Err(err);
              }
            };
            if !buf.put_payload(raw) {
              self.session.release(pkt);
              return Err(TunError::NoSpace);
            }
            let mut meta = buf.meta();
            meta.flow_hash = flow_hash;
            buf.set_meta(meta);
            Some(buf)
          }
          _ => None,
        }
      };
      self.session.release(pkt);
      if let Some(buf) = stored {
        batch.push(buf);
        got += 1;
      }
    }
    Ok(got)
  }

  async fn send_batch(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    // Wintun has no segmentation or checksum offload, so an offloaded packet is
    // split into wire-ready segments before the ring sees it; the split lands in
    // the caller's batch, which keeps a retried turn free of duplicates and a
    // full ring free of lost segments.
    wire_ready(batch, self.headroom, self.tailroom);
    let len = batch.len();
    let mut sent = 0usize;
    let mut failed = None;
    let mut spin = 0;
    'send: loop {
      while sent < len {
        match send_one(&self.session, &batch.slice()[sent]) {
          // Packets already in the ring stay sent, so a failure drops the
          // accepted prefix exactly like the other backends to keep a retried
          // batch free of duplicates.
          Ok(true) => sent += 1,
          Ok(false) => break,
          Err(err) => {
            failed = Some(err);
            break 'send;
          }
        }
      }
      if sent == len || spin == SEND_BUSY_SPIN {
        break;
      }
      spin += 1;
      yield_now().await;
    }
    batch.drop_front(sent);
    if let Some(err) = failed {
      return Err(err);
    }
    Ok(sent)
  }
}

/// Copies one wire-ready packet into a reserved ring slot.
///
/// The packet must already be wire-ready: [`wire_ready`] split any offload
/// super-packet and completed any partial checksum for the whole batch before
/// the first copy. Returns `false` when the ring is full.
fn send_one(session: &Session, pkt: &PktBuf) -> TunResult<bool> {
  let payload = pkt.payload();
  if payload.is_empty() {
    return Ok(true);
  }
  // `WINTUN_MAX_IP_PACKET_SIZE` is a 16-bit length, so one conversion bounds the
  // packet.
  let Ok(len) = u16::try_from(payload.len()) else {
    return Err(TunError::NoSpace);
  };
  let len = u32::from(len);
  let Some(dst) = session.alloc_send(len)? else {
    return Ok(false);
  };
  // SAFETY: `dst` reserves exactly `len` writable bytes in the send ring and
  // `payload` belongs to a different allocation, so the ranges cannot overlap.
  unsafe { ptr::copy_nonoverlapping(payload.as_ptr(), dst, payload.len()) };
  session.send(dst);
  Ok(true)
}

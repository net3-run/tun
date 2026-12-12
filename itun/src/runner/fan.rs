//! Fan-out over one native queue: the control core routes by flow hash and the
//! workers reach the device only through lock-free SPSC lanes.

use core::{future::poll_fn, pin::pin, task::Poll};

use hio::{
  Either,
  chan::{AsyncRx, AsyncTx, Select, SelectMode, SelectToken, spsc},
  select,
  time::sleep,
};
use itun_pkt::{BATCH_CAP, PktBatch, PktBuf, PktPool};
use itun_trait::{
  CtlSink, PktMeta, Result as TunResult, TunBatch, TunError, TunPkt, TunQueue, Vnet, VnetSpec,
};

use crate::{
  Error, Result,
  runner::{
    SEND_RETRY, SendStop, Turn, TurnLoop, drain_send, note_egress, poll_egress, preflight,
    recv_wait, select_biased,
  },
};

/// Logical capacity of one directed fan-out channel.
pub(super) const FAN_RING_CAP: usize = 256;

/// Worker lanes owned by the fan owner.
pub(super) struct FanLane {
  /// One downlink ring per worker.
  pub(super) down_tx_li: Vec<AsyncTx<spsc::Ring<FanPkt>>>,
  /// One uplink ring per worker.
  pub(super) up_rx_li: Vec<AsyncRx<spsc::Ring<FanPkt>>>,
}

/// Packet staged for cross-core fan-out.
///
/// A [`PktBuf`] belongs to the pool of the core that allocated
/// it, so a packet that changes core is staged as owned bytes and rebuilt in
/// the destination pool. The descriptor metadata travels unchanged.
///
/// The lanes are lossy by design: both directions use `try_send` into a bounded
/// ring and drop every packet the ring refuses, because a blocking send could
/// deadlock the owner and the worker against each other. A burst past
/// [`FAN_RING_CAP`] therefore loses its overflow instead of stalling the device,
/// which matches how a real NIC drops on a full hardware ring.
pub(super) struct FanPkt {
  /// Descriptor of the original packet.
  meta: PktMeta,
  /// IPv6 payload bytes.
  payload: Vec<u8>,
}

impl FanPkt {
  /// Copies the payload and metadata of one packet.
  fn of(pkt: &PktBuf) -> Self {
    Self {
      meta: pkt.meta(),
      payload: pkt.payload().to_vec(),
    }
  }

  /// Rebuilds the packet in the pool of `batch`.
  fn into_buf(self, batch: &mut PktBatch, headroom: usize, tailroom: usize) -> Result<()> {
    let mut pkt = batch
      .alloc_one(headroom, tailroom, self.payload.len())
      .map_err(Error::Tun)?;
    if !pkt.put_payload(&self.payload) {
      return Err(Error::Tun(TunError::NoSpace));
    }
    pkt.set_meta(self.meta);
    batch.push(pkt);
    Ok(())
  }
}

/// Outcome of one fan-owner wait.
enum FanWait<'a> {
  /// A worker lane closed, so this core can no longer serve its flows.
  Lane,
  /// The device produced a batch, or the retry deadline fired.
  Turn,
  /// One worker reply is ready to merge.
  Reply(SelectToken<'a>),
  /// Egress from the virtual network produced this many packets.
  Egress(usize),
}

/// Which half of a worker wait woke the loop.
enum WorkerWake {
  /// A downlink packet, or `None` when the lane closed.
  Down(Option<FanPkt>),
  /// Egress result from `poll_tun_tx`.
  Egress(TunResult<usize>),
}

/// Receives one selected worker reply and pushes it onto `tx`.
///
/// A reply the control core's pool cannot hold is a geometry failure, not a
/// full ring: the same size would fail on every later packet, so it is
/// reported instead of dropped silently.
fn push_fan_reply(
  tok: SelectToken<'_>,
  up_rx_li: &[AsyncRx<spsc::Ring<FanPkt>>],
  tx: &mut PktBatch,
  headroom: usize,
  tailroom: usize,
) -> Result<()> {
  let slot_idx = tok.slot_idx();
  tok
    .recv(&up_rx_li[slot_idx])
    .into_buf(tx, headroom, tailroom)
}

/// Control core of a fan-out device: owns the queue and routes both directions.
///
/// Uplink replies from every worker merge into one send batch; downlink
/// packets are hashed to the worker that owns their flow. The core ends when
/// the device closes or when any worker lane dies, because the flows that lane
/// owned have no other server.
pub(super) struct FanOwnerCore<'a, Q> {
  /// Native device queue.
  queue: &'a mut Q,
  /// Downlink SPSC senders into workers `1..core_cnt`.
  down_tx_li: Vec<AsyncTx<spsc::Ring<FanPkt>>>,
  /// Uplink SPSC receivers from workers `1..core_cnt`.
  up_rx_li: &'a [AsyncRx<spsc::Ring<FanPkt>>],
  /// Selector over `up_rx_li`.
  up_sel: Select<'a>,
  /// Receive batch reused every turn.
  rx: PktBatch,
  /// Send batch reused every turn.
  tx: PktBatch,
  /// Egress staging batch, because the network receives an empty batch.
  vnet_tx: PktBatch,
  /// Headroom reserved when rebuilding a worker reply.
  headroom: usize,
  /// Tailroom reserved when rebuilding a worker reply.
  tailroom: usize,
  /// Replies may take at most this much of a batch.
  reply_share: usize,
  /// Total core count, including this owner.
  core_cnt: usize,
  /// Set when egress reported no packets.
  egress_idle: bool,
}

impl<'a, Q> FanOwnerCore<'a, Q> {
  /// Validates the geometry and registers every uplink ring with the selector.
  pub(super) fn new(
    queue: &'a mut Q,
    pool: PktPool,
    spec: VnetSpec,
    down_tx_li: Vec<AsyncTx<spsc::Ring<FanPkt>>>,
    up_rx_li: &'a [AsyncRx<spsc::Ring<FanPkt>>],
  ) -> Result<Self> {
    preflight(&pool, spec.headroom, spec.tailroom, spec.mtu)?;
    let core_cnt = down_tx_li.len() + 1;
    // The `max(1)` keeps a slot for egress even when the core count exceeds the
    // batch size, where the plain division would hand the whole batch away.
    let reply_share = BATCH_CAP - (BATCH_CAP / (core_cnt + 1)).max(1);
    let mut up_sel = Select::new(SelectMode::Rr);
    for up_rx in up_rx_li {
      up_sel.add(up_rx)?;
    }
    Ok(Self {
      queue,
      down_tx_li,
      up_rx_li,
      up_sel,
      rx: PktBatch::new(pool.clone()),
      tx: PktBatch::new(pool.clone()),
      vnet_tx: PktBatch::new(pool),
      headroom: spec.headroom.into(),
      tailroom: spec.tailroom.into(),
      reply_share,
      core_cnt,
      egress_idle: false,
    })
  }
}

impl<Q, V, H> TurnLoop<V, H> for FanOwnerCore<'_, Q>
where
  Q: TunQueue<Batch = PktBatch>,
  V: Vnet<PktBatch, H>,
  H: CtlSink,
{
  async fn turn(&mut self, turn: u32, vnet: &mut V, handle: &H) -> Result<Turn> {
    let Self {
      queue,
      down_tx_li,
      up_rx_li,
      up_sel,
      rx,
      tx,
      vnet_tx,
      headroom,
      tailroom,
      reply_share,
      core_cnt,
      egress_idle,
    } = self;
    // Replies are drained in bulk on every turn, so an uplink-only steady
    // state still batches instead of sending one packet per turn. They take
    // at most their reserved share, leaving room for this core's egress.
    while tx.len() < *reply_share {
      let Ok(tok) = up_sel.try_select() else {
        break;
      };
      push_fan_reply(tok, up_rx_li, tx, *headroom, *tailroom)?;
    }
    // Whatever the batch could not hold stays queued for the next turn instead
    // of being produced again or dropped.
    for pkt in vnet_tx.drain_prefix(BATCH_CAP.saturating_sub(tx.len())) {
      tx.push(pkt);
    }
    // A stop is handled by the skeleton, which drops this turn; a dead worker
    // must still win against a device that never becomes writable. A lane is not
    // registered on the device queue, so its death would never wake a blocked
    // send: the watcher polls the lanes on a deadline but only resolves once one
    // of them is really gone, so the send is dropped on teardown alone and never
    // during ordinary backpressure.
    let lane_gone = async {
      loop {
        sleep(SEND_RETRY).await;
        if up_rx_li.iter().any(AsyncRx::is_closed) {
          return;
        }
      }
    };
    let send_stop = drain_send(
      &mut **queue,
      tx,
      || up_rx_li.iter().any(AsyncRx::is_closed),
      lane_gone,
    )
    .await?;
    if send_stop == SendStop::Cancelled {
      // A worker that is gone has already stopped or reported its own error,
      // which `join_err` prefers; ending gracefully here keeps a clean stop from
      // surfacing as a synthetic `Closed`.
      return Ok(Turn::Done);
    }
    let stuck = send_stop == SendStop::Refused;
    rx.clear();
    let outcome: Result<FanWait<'_>> = if stuck {
      // A device that accepted nothing keeps `tx` full, which would make the
      // uplink token resolve every turn and spin this core against a ring that
      // cannot take more. Wait for one device turn instead and hand its packets
      // on below, the same backpressure the direct path applies. Egress stays
      // parked: `tx` is not empty, so it could not append anyway.
      let lane_gone = async {
        loop {
          if up_rx_li.iter().any(AsyncRx::is_closed) {
            return;
          }
          sleep(SEND_RETRY).await;
        }
      };
      match select(lane_gone, recv_wait(&mut **queue, rx, true)).await {
        Either::Left(()) => Ok(FanWait::Lane),
        Either::Right(Ok(_)) => Ok(FanWait::Turn),
        Either::Right(Err(err)) => Err(Error::Tun(err)),
      }
    } else {
      // The lane check runs on every poll rather than after the await:
      // `select_async` reports an error only once every slot is closed, so a
      // single dead worker would keep this core waiting for the others.
      let mut recv_fut = pin!(queue.recv_batch(&mut *rx));
      let mut select_fut = pin!(up_sel.select_async());
      // `tx` is empty whenever the device did not refuse, so only the staging
      // batch and the idle flag can park egress.
      let mut egress_fut = pin!(poll_egress(vnet, *egress_idle, vnet_tx, handle));
      // Both receivers and egress can be ready under load; alternate which one
      // is polled first so neither direction starves.
      let egress_first = turn % 2 == 1;
      poll_fn(|cx| {
        if up_rx_li.iter().any(AsyncRx::is_closed) {
          return Poll::Ready(Ok(FanWait::Lane));
        }
        if egress_first && let Poll::Ready(res) = egress_fut.as_mut().poll(cx) {
          return Poll::Ready(res.map(FanWait::Egress).map_err(Error::from));
        }
        match recv_fut.as_mut().poll(cx) {
          Poll::Ready(res) => {
            return Poll::Ready(res.map(|_| FanWait::Turn).map_err(Error::from));
          }
          Poll::Pending => {}
        }
        match select_fut.as_mut().poll(cx) {
          Poll::Ready(Ok(tok)) => return Poll::Ready(Ok(FanWait::Reply(tok))),
          Poll::Ready(Err(_)) => return Poll::Ready(Ok(FanWait::Lane)),
          Poll::Pending => {}
        }
        if !egress_first && let Poll::Ready(res) = egress_fut.as_mut().poll(cx) {
          return Poll::Ready(res.map(FanWait::Egress).map_err(Error::from));
        }
        Poll::Pending
      })
      .await
    };
    match outcome? {
      // Ends the body, which drops the downlink and lets every worker finish;
      // the join reports a real worker error if there was one.
      FanWait::Lane => return Ok(Turn::Done),
      FanWait::Turn => {
        if !rx.is_empty() {
          *egress_idle = false;
        }
      }
      FanWait::Egress(cnt) => note_egress(egress_idle, cnt),
      FanWait::Reply(tok) => {
        // The token owns one reply, and this turn always has room for it: the
        // batch is empty here unless the device refused everything, and that
        // case took the branch above.
        push_fan_reply(tok, up_rx_li, tx, *headroom, *tailroom)?;
        *egress_idle = false;
      }
    }
    let mut closed = false;
    rx.retain(|pkt| {
      let target = pkt.meta().flow_hash as usize % *core_cnt;
      if target == 0 {
        return true;
      }
      let lane = &down_tx_li[target - 1];
      // A full or closed lane pays no copy: the packet is dropped either way,
      // and building the staged bytes first would waste an allocation.
      if lane.is_full() || lane.is_closed() {
        closed |= lane.is_closed();
        return false;
      }
      if lane.try_send(FanPkt::of(pkt)).is_err() {
        // Either way the packet is gone; a full ring is ordinary backpressure
        // and only a closed one marks the worker dead.
        closed |= lane.is_closed();
      }
      false
    });
    if closed {
      // A dead lane ends the body gracefully, and a real worker error still
      // surfaces through the join.
      return Ok(Turn::Done);
    }
    Ok(Turn::Again)
  }

  fn rx(&mut self) -> &mut PktBatch {
    &mut self.rx
  }

  fn close(&mut self) {
    // Dropping the downlink senders closes every worker lane, so the workers
    // finish while this core still runs `on_detach`.
    self.down_tx_li.clear();
  }
}

/// Worker core of a fan-out device: no native queue, only the SPSC lanes.
///
/// The egress side is driven by the downlink: a worker polls its virtual
/// network for outgoing packets once per received batch, so a network that
/// produces packets on a timer needs a downlink packet to flush them. This
/// mirrors the direct driver, where transmit and receive share one turn.
pub(super) struct FanWorkerCore {
  /// Downlink SPSC receiver from the owner.
  down_rx: AsyncRx<spsc::Ring<FanPkt>>,
  /// Uplink SPSC sender back to the owner.
  up_tx: AsyncTx<spsc::Ring<FanPkt>>,
  /// Receive batch reused every turn.
  rx: PktBatch,
  /// Egress batch reused every turn.
  tx: PktBatch,
  /// Headroom reserved when rebuilding a downlink packet.
  headroom: usize,
  /// Tailroom reserved when rebuilding a downlink packet.
  tailroom: usize,
  /// Set when egress reported no packets.
  egress_idle: bool,
}

impl FanWorkerCore {
  /// Validates the geometry before the network attaches.
  pub(super) fn new(
    pool: PktPool,
    spec: VnetSpec,
    down_rx: AsyncRx<spsc::Ring<FanPkt>>,
    up_tx: AsyncTx<spsc::Ring<FanPkt>>,
  ) -> Result<Self> {
    preflight(&pool, spec.headroom, spec.tailroom, spec.mtu)?;
    Ok(Self {
      down_rx,
      up_tx,
      rx: PktBatch::new(pool.clone()),
      tx: PktBatch::new(pool),
      headroom: spec.headroom.into(),
      tailroom: spec.tailroom.into(),
      egress_idle: false,
    })
  }
}

/// Flushes the egress prefix a dropped concurrent poll may have left behind.
fn flush_up(tx: &PktBatch, up_tx: &AsyncTx<spsc::Ring<FanPkt>>) {
  for pkt in tx.slice() {
    if up_tx.is_full() || up_tx.is_closed() {
      break;
    }
    let _ = up_tx.try_send(FanPkt::of(pkt));
  }
}

impl<V, H> TurnLoop<V, H> for FanWorkerCore
where
  V: Vnet<PktBatch, H>,
  H: CtlSink,
{
  fn rx(&mut self) -> &mut PktBatch {
    &mut self.rx
  }

  async fn turn(&mut self, turn: u32, vnet: &mut V, handle: &H) -> Result<Turn> {
    let Self {
      down_rx,
      up_tx,
      rx,
      tx,
      headroom,
      tailroom,
      egress_idle,
    } = self;
    tx.clear();
    // Egress and downlink are raced: awaiting `poll_tun_tx` alone would stop
    // this worker from receiving while a network waits for its own transport.
    let outcome = {
      let down = async { WorkerWake::Down(down_rx.recv().await.ok()) };
      let egress = async { WorkerWake::Egress(poll_egress(vnet, *egress_idle, tx, handle).await) };
      // `select` is left-biased and both halves can be ready under load;
      // alternate the bias so a saturated downlink cannot starve egress.
      match select_biased(turn.is_multiple_of(2), down, egress).await {
        Either::Left(wake) | Either::Right(wake) => wake,
      }
    };
    match outcome {
      // A closed downlink means the owner ended; finish like a stopped core.
      WorkerWake::Down(None) => return Ok(Turn::Done),
      WorkerWake::Egress(res) => {
        // Egress either produced packets or reported none; send the prefix a
        // dropped concurrent poll may have left behind, then loop.
        flush_up(tx, up_tx);
        note_egress(egress_idle, res?);
        return Ok(Turn::Again);
      }
      WorkerWake::Down(Some(pkt)) => {
        // A concurrent egress may have appended a prefix before the downlink
        // won; it is sendable on its own, so flush it first.
        flush_up(tx, up_tx);
        *egress_idle = false;
        rx.clear();
        // The downlink is lossy on the worker side: a packet whose geometry
        // this worker's pool cannot hold is dropped instead of killing the
        // core. The owner treats the mirror case as fatal, because a worker
        // reply it cannot hold means that worker's geometry disagrees with
        // the owner's and every later reply would fail the same way.
        let _ = pkt.into_buf(rx, *headroom, *tailroom);
        while rx.len() < BATCH_CAP {
          let Ok(fan_pkt) = down_rx.try_recv() else {
            break;
          };
          let _ = fan_pkt.into_buf(rx, *headroom, *tailroom);
        }
      }
    }
    Ok(Turn::Again)
  }
}

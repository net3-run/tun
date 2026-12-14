//! Deterministic driver tests: no device, no runtime, one core.

use core::{
  future::{Future, pending},
  pin::{Pin, pin},
  task::{Context, Poll, Waker},
};
use std::{
  panic::{AssertUnwindSafe, catch_unwind},
  time::{Duration, Instant},
};

use hio::chan::{WaitGroup, mpsc, spsc};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  Ipv6Cidr, Ipv6Route, Result as TunResult, TunCtl, TunError, TunQueue, Vnet, VnetSpec,
};

use crate::{
  CtlHandle, CtlServer, Error,
  runner::{
    ExitGuard, StopTx,
    ctl::CoreCtl,
    direct::DirectCore,
    fan::{FAN_RING_CAP, FanOwnerCore, FanPkt, FanWorkerCore},
    pinned::{StopBus, join_err},
    serve_core,
  },
};

/// Polls a future whose channel is already ready.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Completes once `delay` has elapsed, without needing an executor timer.
struct Delay(Instant);

impl Delay {
  fn after(delay: Duration) -> Self {
    Self(Instant::now() + delay)
  }
}

impl Future for Delay {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    if Instant::now() >= self.0 {
      Poll::Ready(())
    } else {
      cx.waker().wake_by_ref();
      Poll::Pending
    }
  }
}

/// Stop source that broadcasts to the one core under test.
fn fan_stop(after: Duration) -> impl Future<Output = ()> {
  let (stop_tx, stop_rx) = mpsc::one_async::<()>();
  let bus = StopBus {
    rx: stop_rx,
    tx_li: vec![stop_tx],
  };
  bus.wait(Delay::after(after))
}

/// Control handle with no state, enough for the fan drivers.
#[derive(Default)]
struct IdleCtl;

impl TunCtl for IdleCtl {
  fn name(&self) -> &str {
    "idle"
  }

  fn if_idx(&self) -> u32 {
    1
  }

  fn mtu(&self) -> u32 {
    1500
  }

  fn set_mtu(&mut self, _mtu: u32) -> TunResult<()> {
    Ok(())
  }

  fn add_addr(&mut self, _cidr: Ipv6Cidr) -> TunResult<()> {
    Ok(())
  }

  fn del_addr(&mut self, _cidr: Ipv6Cidr) -> TunResult<()> {
    Ok(())
  }

  fn addr_li(&self) -> &[Ipv6Cidr] {
    &[]
  }

  fn add_route(&mut self, _route: Ipv6Route) -> TunResult<()> {
    Ok(())
  }

  fn del_route(&mut self, _route: Ipv6Route) -> TunResult<()> {
    Ok(())
  }

  fn route_li(&self) -> &[Ipv6Route] {
    &[]
  }
}

/// Queue that never delivers and accepts nothing.
struct IdleQueue;

impl TunQueue for IdleQueue {
  type Batch = PktBatch;

  fn queue_idx(&self) -> u16 {
    0
  }

  async fn recv_batch(&mut self, _batch: &mut PktBatch) -> TunResult<usize> {
    pending().await
  }

  async fn send_batch(&mut self, _batch: &mut PktBatch) -> TunResult<usize> {
    Ok(0)
  }
}

/// Queue whose receive half is always ready with an empty batch.
struct BusyQueue;

impl TunQueue for BusyQueue {
  type Batch = PktBatch;

  fn queue_idx(&self) -> u16 {
    0
  }

  async fn recv_batch(&mut self, _batch: &mut PktBatch) -> TunResult<usize> {
    Ok(0)
  }

  async fn send_batch(&mut self, _batch: &mut PktBatch) -> TunResult<usize> {
    Ok(0)
  }
}

/// Network that counts how often egress was polled and never produces.
#[derive(Default)]
struct CountingEgress {
  polls: u32,
}

impl Vnet<PktBatch, CtlHandle> for CountingEgress {
  fn spec(&self) -> VnetSpec {
    VnetSpec {
      headroom: 128,
      tailroom: 32,
      mtu: 1500,
    }
  }

  async fn on_attach(&mut self, _ctl: &CtlHandle) -> TunResult<()> {
    Ok(())
  }

  async fn on_tun_rx(&mut self, _batch: &mut PktBatch, _ctl: &CtlHandle) -> TunResult<()> {
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &CtlHandle) -> TunResult<usize> {
    self.polls = self.polls.saturating_add(1);
    Ok(0)
  }
}

/// Network whose egress stays pending far longer than the stop.
struct SlowEgress {
  delay: Duration,
}

impl Vnet<PktBatch, CtlHandle> for SlowEgress {
  fn spec(&self) -> VnetSpec {
    VnetSpec {
      headroom: 128,
      tailroom: 32,
      mtu: 1500,
    }
  }

  async fn on_attach(&mut self, _ctl: &CtlHandle) -> TunResult<()> {
    Ok(())
  }

  async fn on_tun_rx(&mut self, _batch: &mut PktBatch, _ctl: &CtlHandle) -> TunResult<()> {
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &CtlHandle) -> TunResult<usize> {
    Delay::after(self.delay).await;
    Ok(0)
  }
}

#[test]
fn a_ready_receive_turn_still_polls_egress() {
  let (_ctl, _port, handle) = CtlServer::new(IdleCtl).into_parts();
  let mut vnet = CountingEgress::default();
  let spec = vnet.spec();
  let mut queue = BusyQueue;
  let driver = DirectCore::new(&mut queue, PktPool::new(), spec).expect("driver");
  let res = block_on(serve_core(
    &mut vnet,
    &handle,
    driver,
    Delay::after(Duration::from_millis(20)),
    None::<CoreCtl<'_, IdleCtl>>,
  ));
  assert!(res.is_ok(), "clean stop: {res:?}");
  assert!(
    vnet.polls > 0,
    "a ready receive half must not starve egress"
  );
}

#[test]
fn a_fan_owner_stops_while_egress_is_pending() {
  let (mut ctl, mut port, handle) = CtlServer::new(IdleCtl).into_parts();
  let (down_tx, _down_rx) = spsc::bounded_async::<FanPkt>(FAN_RING_CAP);
  let (_up_tx, up_rx) = spsc::bounded_async::<FanPkt>(FAN_RING_CAP);
  let up_rx_li = vec![up_rx];
  let mut vnet = SlowEgress {
    delay: Duration::from_millis(600),
  };
  let spec = vnet.spec();
  let mut queue = IdleQueue;
  let driver =
    FanOwnerCore::new(&mut queue, PktPool::new(), spec, vec![down_tx], &up_rx_li).expect("driver");
  let start = Instant::now();
  let res = block_on(serve_core(
    &mut vnet,
    &handle,
    driver,
    fan_stop(Duration::from_millis(20)),
    Some(CoreCtl {
      ctl: &mut ctl,
      port: &mut port,
    }),
  ));
  assert!(res.is_ok(), "clean stop: {res:?}");
  assert!(
    start.elapsed() < Duration::from_millis(300),
    "egress blocked the stop for {:?}",
    start.elapsed()
  );
}

#[test]
fn a_fan_worker_stops_while_egress_is_pending() {
  let mut vnet = SlowEgress {
    delay: Duration::from_millis(600),
  };
  let (_ctl, _port, handle) = CtlServer::new(IdleCtl).into_parts();
  let (down_tx, down_rx) = spsc::bounded_async::<FanPkt>(FAN_RING_CAP);
  let (up_tx, _up_rx) = spsc::bounded_async::<FanPkt>(FAN_RING_CAP);
  let spec = vnet.spec();
  let driver = FanWorkerCore::new(PktPool::new(), spec, down_rx, up_tx).expect("driver");
  let start = Instant::now();
  let res = block_on(serve_core(
    &mut vnet,
    &handle,
    driver,
    fan_stop(Duration::from_millis(20)),
    None::<CoreCtl<'_, IdleCtl>>,
  ));
  let _ = down_tx;
  assert!(res.is_ok(), "clean stop: {res:?}");
  assert!(
    start.elapsed() < Duration::from_millis(300),
    "egress blocked the stop for {:?}",
    start.elapsed()
  );
}

#[test]
fn a_clean_stop_absorbs_a_closed_detach() {
  let closed = || Error::Tun(TunError::Closed);
  assert!(join_err(vec![Ok(()), Err(closed())], true).is_ok());
  assert!(join_err(vec![Err(closed())], false).is_err());
  let real = Error::Tun(TunError::PermissionDenied);
  assert!(matches!(
    join_err(vec![Err(closed()), Err(real)], true),
    Err(Error::Tun(TunError::PermissionDenied))
  ));
}

#[test]
fn exit_guard_reports_completion_when_a_core_unwinds() {
  let (tx, mut rx) = mpsc::one_async::<()>();
  let tx_li: [StopTx; 1] = [tx];
  let wg = WaitGroup::new();
  let done_guard = wg.guard();
  let res = catch_unwind(AssertUnwindSafe(|| {
    let _guard = ExitGuard {
      tx_li: &tx_li,
      _done_guard: done_guard,
    };
    panic!("test unwind");
  }));
  assert!(res.is_err(), "the panic must propagate");
  drop(tx_li);
  // One peer stop broadcast and WaitGroup completion survived the unwind.
  block_on(async {
    assert!(rx.recv().await.is_ok());
    wg.wait_async().await;
  });
}

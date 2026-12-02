use std::{
  future::Future,
  net::Ipv6Addr,
  pin::pin,
  task::{Context, Poll, Waker},
};

use itun_mock::{Error, MockTunPair, MockTunQueue, QUEUE_CAP};
use itun_pkt::{IPV6_HDR_LEN, Ipv6View, PktBatch, PktBuf, PktPool, udp6_flow};
use itun_trait::{
  CtlCmd, Ipv6Cidr, Ipv6Route, MIN_MTU, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue,
  test_util::block_on,
};

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

/// Source address shared by the generated packets.
const SRC: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);

/// Routable destination address shared by the generated packets.
const DST: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2);

/// Link-local destination the default filter must drop.
const LINK_LOCAL: Ipv6Addr = Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1);

/// Multicast destination the default filter must drop.
const MULTICAST: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1);

/// Headroom requested for every generated packet.
const HEADROOM: usize = 128;

/// Tailroom requested for every generated packet.
const TAILROOM: usize = 32;

/// Length of the UDP header the generated packets carry.
const UDP_HDR_LEN: usize = 8;

/// Drives `fut` with a no-op waker.
///
/// Every call site arranges the data first, so a future that cannot finish by
/// re-polling means the mock lost a packet or woke the wrong queue.
fn now<F: Future>(fut: F) -> F::Output {
  block_on(fut)
}

/// Builds one IPv6/UDP packet with the given flow label and payload.
fn mk_pkt(pool: &PktPool, src: Ipv6Addr, dst: Ipv6Addr, flow: u32, data: &[u8]) -> PktBuf {
  let raw = udp6_flow(src, dst, flow, 1000, 2000, data);
  let mut pkt = pool
    .alloc_one(HEADROOM, TAILROOM, raw.len())
    .expect("packet allocation");
  assert!(pkt.put_payload(&raw));
  pkt
}

/// Builds a valid IPv6 packet whose payload is exactly `total` bytes.
fn mk_sized(pool: &PktPool, src: Ipv6Addr, dst: Ipv6Addr, total: usize) -> PktBuf {
  let data_len = total - IPV6_HDR_LEN - UDP_HDR_LEN;
  let data = vec![0xa5; data_len];
  mk_pkt(pool, src, dst, 0, &data)
}

/// Builds a packet whose bytes are not IPv6.
fn mk_raw(pool: &PktPool, bytes: &[u8]) -> PktBuf {
  let mut pkt = pool
    .alloc_one(HEADROOM, TAILROOM, bytes.len())
    .expect("packet allocation");
  assert!(pkt.put_payload(bytes));
  pkt
}

/// Sends `pkt_li` through `queue` and returns the consumed count with the
/// batch that still holds the rejected tail.
fn send(queue: &mut MockTunQueue, pool: &PktPool, pkt_li: Vec<PktBuf>) -> (usize, PktBatch) {
  let mut batch = PktBatch::with_capacity(pool.clone(), pkt_li.len());
  for pkt in pkt_li {
    batch.push(pkt);
  }
  let accepted = now(queue.send_batch(&mut batch)).expect("send_batch");
  (accepted, batch)
}

/// Receives every packet waiting in `queue`.
fn recv(queue: &mut MockTunQueue, pool: &PktPool) -> (usize, PktBatch) {
  let mut batch = PktBatch::new(pool.clone());
  let got = now(queue.recv_batch(&mut batch)).expect("recv_batch");
  (got, batch)
}

/// Index of the first queue that holds a packet.
fn busy_index(queue_li: &[MockTunQueue]) -> usize {
  queue_li
    .iter()
    .position(|queue| queue.rx_len() > 0)
    .expect("one queue must hold a packet")
}

#[test]
fn rss_keeps_one_flow_on_one_queue() {
  let cfg = TunCfg::new().with_queue_cnt(4);
  let MockTunPair { mut side_a, side_b } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();
  let pkt_li = [b"a".as_slice(), b"bb", b"cccc"]
    .into_iter()
    .map(|data| mk_pkt(&pool, SRC, DST, 0x12345, data))
    .collect();
  let (accepted, rest) = send(&mut side_a.queue_li[0], &pool, pkt_li);
  assert_eq!(accepted, 3);
  assert!(rest.is_empty());

  let busy: Vec<usize> = (0..4)
    .filter(|&idx| side_b.queue_li[idx].rx_len() > 0)
    .collect();
  assert_eq!(busy.len(), 1, "a flow must not be split across queues");
  assert_eq!(side_b.queue_li[busy[0]].rx_len(), 3);
}

#[test]
fn more_than_64_queues_route_and_wake() {
  // The send path keeps a per-call wake table once the queue count passes the
  // bitmask width, so exercise that branch end to end.
  let cfg = TunCfg::new().with_queue_cnt(65);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();
  let pkt_li = [b"x".as_slice(), b"yy", b"zzz"]
    .into_iter()
    .map(|data| mk_pkt(&pool, SRC, DST, 0x777, data))
    .collect();
  let (accepted, rest) = send(&mut side_a.queue_li[0], &pool, pkt_li);
  assert_eq!(accepted, 3);
  assert!(rest.is_empty());

  // RSS still lands the whole flow on one queue, whichever of the 65 it is.
  let busy = busy_index(&side_b.queue_li);
  assert_eq!(side_b.queue_li[busy].rx_len(), 3);
  assert!(
    side_b
      .queue_li
      .iter()
      .enumerate()
      .all(|(idx, queue)| idx == busy || queue.rx_len() == 0)
  );
  let (got, batch) = recv(&mut side_b.queue_li[busy], &pool);
  assert_eq!(got, 3);
  assert_eq!(batch.len(), 3);
}

#[test]
fn rss_spreads_distinct_flows() {
  let cfg = TunCfg::new().with_queue_cnt(4);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();
  let pkt_li = (1..=64u32)
    .map(|flow| mk_pkt(&pool, SRC, DST, flow, &[flow as u8]))
    .collect();
  let (accepted, rest) = send(&mut side_a.queue_li[0], &pool, pkt_li);
  assert_eq!(accepted, 64);
  assert!(rest.is_empty());

  let mut total = 0;
  for (idx, queue) in side_b.queue_li.iter_mut().enumerate() {
    let len = queue.rx_len();
    assert!(len > 0, "queue {idx} received nothing");
    let (got, _) = recv(queue, &pool);
    assert_eq!(got, len);
    total += got;
  }
  assert_eq!(total, 64);
}

#[test]
fn transfers_packets_both_ways() {
  let cfg = TunCfg::new().with_queue_cnt(2);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();
  let dst = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0x99);

  let (accepted, _) = send(
    &mut side_a.queue_li[0],
    &pool,
    vec![mk_pkt(&pool, SRC, dst, 7, b"ping")],
  );
  assert_eq!(accepted, 1);
  let bidx = busy_index(&side_b.queue_li);
  let (got, mut rx) = recv(&mut side_b.queue_li[bidx], &pool);
  assert_eq!(got, 1);
  let pkt = rx.pop().expect("received packet");
  let view = Ipv6View::parse(pkt.payload()).expect("IPv6 packet");
  assert_eq!(Ipv6Addr::from(view.src()), SRC);
  assert_eq!(Ipv6Addr::from(view.dst()), dst);
  assert_eq!(&pkt.payload()[IPV6_HDR_LEN + UDP_HDR_LEN..], b"ping");

  let (accepted, _) = send(
    &mut side_b.queue_li[bidx],
    &pool,
    vec![mk_pkt(&pool, dst, SRC, 9, b"pong")],
  );
  assert_eq!(accepted, 1);
  let aidx = busy_index(&side_a.queue_li);
  let (got, mut rx) = recv(&mut side_a.queue_li[aidx], &pool);
  assert_eq!(got, 1);
  let pkt = rx.pop().expect("received packet");
  let view = Ipv6View::parse(pkt.payload()).expect("IPv6 packet");
  assert_eq!(Ipv6Addr::from(view.dst()), SRC);
  assert_eq!(&pkt.payload()[IPV6_HDR_LEN + UDP_HDR_LEN..], b"pong");
}

#[test]
fn drops_noise_packets() {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();
  let pkt_li = vec![
    mk_raw(&pool, &[0x45; IPV6_HDR_LEN]),
    mk_pkt(&pool, SRC, LINK_LOCAL, 1, b"link local"),
    mk_pkt(&pool, SRC, MULTICAST, 2, b"multicast"),
    mk_pkt(&pool, SRC, DST, 3, b"keep"),
  ];
  let (accepted, rest) = send(&mut side_a.queue_li[0], &pool, pkt_li);
  assert_eq!(accepted, 4);
  assert!(rest.is_empty());
  assert_eq!(side_b.queue_li[0].rx_len(), 1);

  let (got, mut rx) = recv(&mut side_b.queue_li[0], &pool);
  assert_eq!(got, 1);
  let pkt = rx.pop().expect("received packet");
  let view = Ipv6View::parse(pkt.payload()).expect("IPv6 packet");
  assert_eq!(Ipv6Addr::from(view.dst()), DST);
}

#[test]
fn keeps_noise_when_filter_is_disabled() {
  let cfg = TunCfg::new()
    .with_queue_cnt(1)
    .with_drop_link_local(false)
    .with_drop_multicast(false);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();
  let pkt_li = vec![
    mk_pkt(&pool, SRC, LINK_LOCAL, 1, b"link local"),
    mk_pkt(&pool, SRC, MULTICAST, 2, b"multicast"),
  ];
  let (accepted, _) = send(&mut side_a.queue_li[0], &pool, pkt_li);
  assert_eq!(accepted, 2);
  let (got, _) = recv(&mut side_b.queue_li[0], &pool);
  assert_eq!(got, 2);
}

#[test]
fn enforces_mtu_boundary() {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();

  let exact = mk_sized(&pool, SRC, DST, cfg.mtu as usize);
  let oversized = mk_sized(&pool, SRC, DST, cfg.mtu as usize + 1);
  let (accepted, rest) = send(&mut side_a.queue_li[0], &pool, vec![exact, oversized]);
  assert_eq!(accepted, 2, "oversized packets are consumed and dropped");
  assert!(rest.is_empty());
  assert_eq!(side_b.queue_li[0].rx_len(), 1);

  let (got, mut rx) = recv(&mut side_b.queue_li[0], &pool);
  assert_eq!(got, 1);
  assert_eq!(rx.pop().expect("received packet").payload().len(), 1500);

  side_a.ctl.set_mtu(MIN_MTU).expect("lower MTU");
  assert!(matches!(
    side_a.ctl.set_mtu(MIN_MTU - 1),
    Err(TunError::InvalidMtu(mtu)) if mtu == MIN_MTU - 1
  ));
  let exact = mk_sized(&pool, SRC, DST, MIN_MTU as usize);
  let oversized = mk_sized(&pool, SRC, DST, MIN_MTU as usize + 1);
  let (accepted, rest) = send(&mut side_a.queue_li[0], &pool, vec![exact, oversized]);
  assert_eq!(accepted, 2);
  assert!(rest.is_empty());
  let (got, _) = recv(&mut side_b.queue_li[0], &pool);
  assert_eq!(got, 1);
}

#[test]
fn applies_backpressure() {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();

  let pkt_li = (0..QUEUE_CAP)
    .map(|_| mk_pkt(&pool, SRC, DST, 1, b"fill"))
    .collect();
  let (accepted, rest) = send(&mut side_a.queue_li[0], &pool, pkt_li);
  assert_eq!(accepted, QUEUE_CAP);
  assert!(rest.is_empty());

  let (accepted, mut blocked) = send(
    &mut side_a.queue_li[0],
    &pool,
    vec![mk_pkt(&pool, SRC, DST, 1, b"blocked")],
  );
  assert_eq!(accepted, 0, "a full inbox must reject the packet");
  assert_eq!(blocked.len(), 1, "the rejected packet stays in the batch");

  let (got, _) = recv(&mut side_b.queue_li[0], &pool);
  assert_eq!(got, QUEUE_CAP);

  let accepted = now(side_a.queue_li[0].send_batch(&mut blocked)).expect("send after drain");
  assert_eq!(
    accepted, 1,
    "space freed by the receiver accepts the packet"
  );
  assert!(blocked.is_empty());
}

#[test]
fn recv_waits_for_arrival() {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();
  let mut rx = PktBatch::new(pool.clone());
  let mut cx = Context::from_waker(Waker::noop());
  let mut fut = pin!(side_b.queue_li[0].recv_batch(&mut rx));
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  let (accepted, _) = send(
    &mut side_a.queue_li[0],
    &pool,
    vec![mk_pkt(&pool, SRC, DST, 5, b"wake")],
  );
  assert_eq!(accepted, 1);

  match fut.as_mut().poll(&mut cx) {
    Poll::Ready(Ok(got)) => assert_eq!(got, 1),
    Poll::Ready(Err(err)) => panic!("recv_batch failed: {err}"),
    Poll::Pending => panic!("notify did not wake the receiver"),
  }
}

#[test]
fn recv_appends_to_a_non_empty_batch() {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();
  let (accepted, _) = send(
    &mut side_a.queue_li[0],
    &pool,
    vec![
      mk_pkt(&pool, SRC, DST, 7, b"one"),
      mk_pkt(&pool, SRC, DST, 7, b"two"),
    ],
  );
  assert_eq!(accepted, 2);

  let mut rx = PktBatch::new(pool.clone());
  rx.push(mk_pkt(&pool, SRC, DST, 8, b"kept"));
  let got = now(side_b.queue_li[0].recv_batch(&mut rx)).expect("recv_batch");
  assert_eq!(got, 2, "the return count covers this call's additions");
  assert_eq!(rx.len(), 3, "the caller's packet stays in front");
  assert!(rx.slice()[0].payload().ends_with(b"kept"));
}

#[test]
fn cancelling_recv_leaves_the_batch_unchanged() {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();
  let mut rx = PktBatch::new(pool.clone());
  rx.push(mk_pkt(&pool, SRC, DST, 9, b"kept"));
  let mut cx = Context::from_waker(Waker::noop());
  {
    let mut fut = pin!(side_b.queue_li[0].recv_batch(&mut rx));
    assert!(fut.as_mut().poll(&mut cx).is_pending());
  }
  assert_eq!(rx.len(), 1, "a dropped wait must not consume the batch");

  let (accepted, _) = send(
    &mut side_a.queue_li[0],
    &pool,
    vec![mk_pkt(&pool, SRC, DST, 9, b"late")],
  );
  assert_eq!(accepted, 1);
  let got = now(side_b.queue_li[0].recv_batch(&mut rx)).expect("recv_batch");
  assert_eq!(got, 1);
  assert_eq!(rx.len(), 2);
}

#[test]
fn a_prefix_change_keeps_a_pinned_route_on_the_double() {
  let cfg = TunCfg::new();
  let MockTunPair { mut side_a, .. } = MockTunPair::new(&cfg).expect("pair");
  let addr: Ipv6Cidr = "2001:db8:7::1/64".parse().expect("CIDR");
  let narrow: Ipv6Cidr = "2001:db8:7::1/128".parse().expect("CIDR");
  let dst: Ipv6Cidr = "2001:db8:8::/64".parse().expect("CIDR");
  let pinned = Ipv6Route::new(dst, Some(addr.addr()), 10);
  side_a.ctl.add_addr(addr).expect("add addr");
  side_a.ctl.add_route(pinned).expect("add route");
  // The double follows macOS/Windows: replacing the prefix does not drop the
  // source, so the route keeps it without a rewrite. Linux clears it and needs
  // `sync_route_li`; the mux double covers that shape.
  side_a.ctl.add_addr(narrow).expect("replace prefix");
  assert!(side_a.ctl.route_li().contains(&pinned));
}

#[test]
fn syncs_addresses_and_routes() {
  let cfg = TunCfg::new();
  let MockTunPair { mut side_a, side_b } = MockTunPair::new(&cfg).expect("pair");

  assert_eq!(side_a.ctl.name(), "mock0");
  assert_eq!(side_b.ctl.name(), "mock1");
  assert_ne!(side_a.ctl.if_idx(), side_b.ctl.if_idx());
  assert_eq!(side_a.ctl.mtu(), cfg.mtu);
  assert!(side_a.ctl.addr_li().is_empty());
  assert!(side_a.ctl.route_li().is_empty());

  let addr_1: Ipv6Cidr = "2001:db8::1/64".parse().expect("CIDR");
  let addr_2: Ipv6Cidr = "2001:db8:1::1/64".parse().expect("CIDR");
  let addr_3: Ipv6Cidr = "2001:db8:2::1/64".parse().expect("CIDR");
  side_a.ctl.add_addr(addr_1).expect("add");
  side_a.ctl.add_addr(addr_1).expect("add again");
  assert_eq!(side_a.ctl.addr_li(), &[addr_1]);
  side_a.ctl.add_addr(addr_2).expect("add");
  assert_eq!(side_a.ctl.addr_li().len(), 2);
  side_a
    .ctl
    .apply_cmd(CtlCmd::SyncAddrList(vec![addr_2]))
    .expect("sync");
  assert_eq!(side_a.ctl.addr_li(), &[addr_2]);
  side_a
    .ctl
    .del_addr(addr_3)
    .expect("deleting a missing address");
  assert_eq!(side_a.ctl.addr_li(), &[addr_2]);
  // A device keeps one prefix per address, so a second add with another prefix
  // replaces the shape instead of storing two entries.
  let reshaped: Ipv6Cidr = "2001:db8:1::1/48".parse().expect("CIDR");
  side_a.ctl.add_addr(reshaped).expect("reshape");
  assert_eq!(side_a.ctl.addr_li(), &[reshaped]);
  // A delete names the address alone, so the prefix it spells does not matter.
  side_a
    .ctl
    .del_addr(addr_2)
    .expect("delete through another shape");
  assert!(side_a.ctl.addr_li().is_empty());
  // A link-local address belongs to the kernel and is never in the snapshot.
  let link_local: Ipv6Cidr = "fe80::1/64".parse().expect("CIDR");
  assert!(matches!(
    side_a.ctl.add_addr(link_local),
    Err(TunError::NotSupported)
  ));
  assert!(matches!(
    side_a.ctl.del_addr(link_local),
    Err(TunError::NotSupported)
  ));
  assert!(
    side_b.ctl.addr_li().is_empty(),
    "endpoints stay independent"
  );

  // A delete spelled with host bits still removes the stored entry.
  let route_spelled = Ipv6Route::new(addr_1, None, 10);
  side_a.ctl.add_route(route_spelled).expect("add spelled");
  side_a.ctl.del_route(route_spelled).expect("del spelled");
  assert!(
    side_a.ctl.route_li().is_empty(),
    "a host-bit delete must remove the masked entry"
  );
  let route_1 = Ipv6Route::new(addr_1, None, 10);
  let route_2 = Ipv6Route::new(addr_2, Some(SRC), 20);
  let route_3 = Ipv6Route::new(addr_3, None, 30);
  // A device stores a route by its network, so the mock reports the masked form
  // of what it was handed, exactly like the real backends.
  let masked_1 = side_a.ctl.norm_route(route_1);
  let masked_2 = route_2.masked();
  side_a.ctl.add_route(route_1).expect("add");
  side_a.ctl.add_route(route_1).expect("add again");
  assert_eq!(side_a.ctl.route_li(), &[masked_1]);
  // One route per destination: another metric replaces the installed shape.
  let retuned = Ipv6Route::new(addr_1, None, 40);
  side_a.ctl.add_route(retuned).expect("add another metric");
  assert_eq!(side_a.ctl.route_li(), &[side_a.ctl.norm_route(retuned)]);
  side_a
    .ctl
    .apply_cmd(CtlCmd::SyncRouteList(vec![route_1, route_2]))
    .expect("sync");
  assert_eq!(side_a.ctl.route_li(), &[masked_1, masked_2]);
  side_a
    .ctl
    .del_route(route_3)
    .expect("deleting a missing route");
  side_a
    .ctl
    .apply_cmd(CtlCmd::SyncRouteList(vec![route_2]))
    .expect("sync");
  assert_eq!(side_a.ctl.route_li(), &[masked_2]);
  // The double follows macOS/Windows here: a delete names the destination, so
  // a different metric still removes it. Linux needs the installed metric.
  side_a
    .ctl
    .del_route(Ipv6Route::new(addr_2, None, 99))
    .expect("delete through another metric");
  assert!(side_a.ctl.route_li().is_empty());
}

#[test]
fn pinned_route_loses_its_source_with_the_address() {
  let cfg = TunCfg::new();
  let MockTunPair { mut side_a, .. } = MockTunPair::new(&cfg).expect("pair");
  let addr: Ipv6Cidr = "2001:db8:5::1/64".parse().expect("CIDR");
  let dst: Ipv6Cidr = "2001:db8:6::/64".parse().expect("CIDR");
  let pinned = Ipv6Route::new(dst, Some(addr.addr()), 10);
  side_a.ctl.add_addr(addr).expect("add addr");
  side_a.ctl.add_route(pinned).expect("add route");
  assert!(side_a.ctl.route_li().contains(&pinned));

  // The kernel drops the binding when the address disappears.
  side_a.ctl.del_addr(addr).expect("del addr");
  let neutral = Ipv6Route::new(dst, None, 10);
  assert_eq!(side_a.ctl.route_li(), &[neutral]);

  // An add does not rewrite the source; a metric change replaces the row.
  side_a.ctl.add_addr(addr).expect("add addr again");
  side_a
    .ctl
    .add_route(pinned)
    .expect("source-only add is a no-op");
  assert!(side_a.ctl.route_li().contains(&neutral));
  let retuned = Ipv6Route::new(dst, None, 20);
  side_a.ctl.add_route(retuned).expect("add another metric");
  assert_eq!(side_a.ctl.route_li(), &[retuned]);
}

#[test]
fn rejects_invalid_config() {
  let err = MockTunPair::new(&TunCfg::new().with_mtu(MIN_MTU - 1))
    .err()
    .expect("MTU must be rejected");
  assert!(matches!(err, Error::Tun(TunError::InvalidMtu(mtu)) if mtu == MIN_MTU - 1));

  let err = MockTunPair::new(&TunCfg::new().with_queue_cnt(0))
    .err()
    .expect("zero queues must be rejected");
  assert!(matches!(err, Error::Tun(TunError::InvalidQueueCnt(0))));

  // Linux refuses a virtio header that does not fit the headroom.
  let err = MockTunPair::new(&TunCfg::new().with_headroom(4))
    .err()
    .expect("a short headroom must be rejected");
  assert!(matches!(err, Error::Tun(TunError::NoSpace)));

  // Linux caps the descriptor count; the double mirrors the same bound.
  let err = MockTunPair::new(&TunCfg::new().with_queue_cnt(257))
    .err()
    .expect("too many queues must be rejected");
  assert!(matches!(err, Error::Tun(TunError::InvalidQueueCnt(257))));
}

#[test]
fn set_mtu_above_the_opening_mtu_is_refused() {
  let cfg = TunCfg::new().with_mtu(1400);
  let MockTunPair { mut side_a, .. } = MockTunPair::new(&cfg).expect("pair");
  side_a.ctl.set_mtu(1400).expect("same MTU");
  assert!(matches!(side_a.ctl.set_mtu(1401), Err(TunError::NoSpace)));
  assert_eq!(side_a.ctl.mtu(), 1400);
}

#[test]
fn routes_a_multi_chunk_batch_over_many_queues() {
  let cfg = TunCfg::new().with_queue_cnt(65);
  let MockTunPair { mut side_a, side_b } = MockTunPair::new(&cfg).expect("pair");
  let pool = PktPool::new();

  // One more packet than the inbox holds forces the send loop's second chunk,
  // where the routing scan finds no room and breaks.
  let pkt_li = (0..QUEUE_CAP + 1)
    .map(|_| mk_pkt(&pool, SRC, DST, 0x11, b"fill"))
    .collect();
  let (accepted, rest) = send(&mut side_a.queue_li[0], &pool, pkt_li);
  assert_eq!(accepted, QUEUE_CAP);
  assert_eq!(
    rest.len(),
    1,
    "the first packet of the second chunk is kept"
  );

  // The inbox of flow 0x11 is full now, so the routing scan breaks instead of
  // looping forever and the caller keeps the rejected tail.
  let (accepted, rest) = send(
    &mut side_a.queue_li[0],
    &pool,
    vec![mk_pkt(&pool, SRC, DST, 0x11, b"blocked")],
  );
  assert_eq!(accepted, 0);
  assert_eq!(rest.len(), 1);

  // A second flow lands on another queue and still flows, and both targets
  // woke through the wide wake table.
  let (accepted, _) = send(
    &mut side_a.queue_li[0],
    &pool,
    (0..4)
      .map(|_| mk_pkt(&pool, SRC, DST, 0x22, b"other"))
      .collect(),
  );
  assert_eq!(accepted, 4);

  let busy_cnt = side_b
    .queue_li
    .iter()
    .filter(|queue| queue.rx_len() > 0)
    .count();
  assert_eq!(busy_cnt, 2, "exactly the two targeted queues hold packets");
}

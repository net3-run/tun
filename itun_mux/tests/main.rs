use core::cell::{Cell, RefCell};
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, FLOW_CACHE_LIMIT, FLOW_TTL_SEC, FlowCache, Mux, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, FlowKey, PktBatch, PktBuf, PktPool, udp6};
use itun_trait::{
  CtlCmd, CtlSink, Ipv6Cidr, Ipv6Route, NetId, Result as TunResult, TunBatch, TunCtl, TunError,
  TunPkt, test_util::block_on,
};

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

/// Control device that records every operation it applies.
#[derive(Debug, Default)]
struct MockTunCtl {
  mtu: u32,
  addr_li: Vec<Ipv6Cidr>,
  route_li: Vec<Ipv6Route>,
  cmd_li: Vec<CtlCmd>,
  /// Fails the next route add, so a partially applied delta can be exercised.
  fail_add_route: Cell<bool>,
  fail_del_addr: Cell<bool>,
  fail_del_route: Cell<bool>,
}

impl MockTunCtl {
  fn new(mtu: u32) -> Self {
    Self {
      mtu,
      ..Self::default()
    }
  }
}

impl TunCtl for MockTunCtl {
  fn name(&self) -> &str {
    "mock0"
  }

  /// Matches Linux, where metric 0 names the kernel default priority rather
  /// than a wildcard; a delta that skipped this would resend an add per sync.
  fn norm_route(&self, route: Ipv6Route) -> Ipv6Route {
    let route = route.masked();
    match route.metric {
      0 => Ipv6Route::new(route.dst, route.pref_src, 1024),
      _ => route,
    }
  }

  fn if_idx(&self) -> u32 {
    7
  }

  fn mtu(&self) -> u32 {
    self.mtu
  }

  fn set_mtu(&mut self, mtu: u32) -> TunResult<()> {
    // The device window is fixed at open time, like the real backends.
    if mtu > 1500 {
      return Err(TunError::NoSpace);
    }
    self.mtu = mtu;
    self.cmd_li.push(CtlCmd::SetMtu(mtu));
    Ok(())
  }

  fn add_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    // One prefix per address, like a device.
    self.addr_li.retain(|have| have.addr() != cidr.addr());
    self.addr_li.push(cidr);
    self.cmd_li.push(CtlCmd::AddAddr(cidr));
    Ok(())
  }

  fn del_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    if self.fail_del_addr.replace(false) {
      return Err(TunError::NoSpace);
    }
    // The address alone names the entry, and a route that preferred it loses
    // the source.
    let addr = cidr.addr();
    self.addr_li.retain(|have| have.addr() != addr);
    for route in &mut self.route_li {
      if route.pref_src == Some(addr) {
        route.pref_src = None;
      }
    }
    self.cmd_li.push(CtlCmd::DelAddr(cidr));
    Ok(())
  }

  fn addr_li(&self) -> &[Ipv6Cidr] {
    &self.addr_li
  }

  fn add_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    if self.fail_add_route.replace(false) {
      return Err(TunError::NoSpace);
    }
    let route = route.masked();
    match self.route_li.iter().position(|have| have.dst == route.dst) {
      // Another metric replaces the row; another source for the same metric is
      // answered as already routed and keeps what is installed.
      Some(at) if self.route_li[at].metric != route.metric => {
        self.route_li[at] = route;
        self.cmd_li.push(CtlCmd::AddRoute(route));
      }
      Some(_) => {}
      None => {
        self.route_li.push(route);
        self.cmd_li.push(CtlCmd::AddRoute(route));
      }
    }
    Ok(())
  }

  fn del_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    if self.fail_del_route.replace(false) {
      return Err(TunError::NoSpace);
    }
    let route = self.norm_route(route);
    // Linux keys a route by destination and metric: a different metric names a
    // different row, so a caller must pass the installed shape.
    if !self
      .route_li
      .iter()
      .any(|have| have.dst == route.dst && have.metric == route.metric)
    {
      return Ok(());
    }
    self.route_li.retain(|have| have.dst != route.dst);
    self.cmd_li.push(CtlCmd::DelRoute(route));
    Ok(())
  }

  fn route_li(&self) -> &[Ipv6Route] {
    &self.route_li
  }
}

fn cidr(text: &str) -> Ipv6Cidr {
  text.parse().expect("valid IPv6 CIDR")
}

fn route(text: &str) -> Ipv6Route {
  Ipv6Route::new(cidr(text), None, 0)
}

fn pool() -> PktPool {
  PktPool::new()
}

fn claim(addr: &[&str], route_li: &[&str], mtu: Option<u32>) -> MuxClaim {
  MuxClaim {
    addr_li: addr.iter().map(|text| cidr(text)).collect(),
    route_li: route_li.iter().map(|text| route(text)).collect(),
    mtu,
  }
}

fn sorted_addr(mut addr_li: Vec<Ipv6Cidr>) -> Vec<Ipv6Cidr> {
  addr_li.sort_unstable();
  addr_li
}

fn sorted_route(mut route_li: Vec<Ipv6Route>) -> Vec<Ipv6Route> {
  route_li.sort_unstable();
  route_li
}

fn packet(pool: &PktPool, src: &str, dst: &str) -> PktBuf {
  let src: Ipv6Addr = src.parse().expect("valid source");
  let dst: Ipv6Addr = dst.parse().expect("valid destination");
  let raw = udp6(src, dst, 1000, 2000, &[]);
  let mut pkt = pool
    .alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())
    .expect("pool allocates one packet");
  assert!(pkt.put_payload(&raw));
  pkt
}

fn batch_of(pool: &PktPool, pair_li: &[(&str, &str)]) -> PktBatch {
  let mut batch = PktBatch::new(pool.clone());
  for (src, dst) in pair_li {
    batch.push(packet(pool, src, dst));
  }
  batch
}

fn dst_of(pkt: &PktBuf) -> u128 {
  u128::from_be_bytes(pkt.payload()[24..40].try_into().expect("fixed header"))
}

#[test]
fn a_claim_below_the_ipv6_minimum_is_rejected() {
  let mut table = ClaimTable::new();
  let claim = MuxClaim {
    mtu: Some(1),
    ..MuxClaim::default()
  };
  let err = table
    .upsert(NetId(1), claim)
    .expect_err("an unusable MTU must be rejected");
  assert!(matches!(err, TunError::InvalidMtu(1)));
  assert!(
    table.claim(NetId(1)).is_none(),
    "a rejected claim must not stick"
  );
}

#[test]
fn overlapping_claims_are_rejected() {
  let mut table = ClaimTable::new();
  let _ = table
    .upsert(
      NetId(1),
      claim(&["2001:db8:1::/64"], &["2001:db8:100::/48"], None),
    )
    .expect("first claim is free");

  let err = table
    .upsert(NetId(2), claim(&["2001:db8:1::42/128"], &[], None))
    .expect_err("address inside another network conflicts");
  assert!(matches!(err, TunError::Conflict));
  assert!(table.claim(NetId(2)).is_none());

  let err = table
    .upsert(
      NetId(2),
      claim(&["2001:db8:2::/64"], &["2001:db8:100::/64"], None),
    )
    .expect_err("route inside another network conflicts");
  assert!(matches!(err, TunError::Conflict));
  assert!(table.claim(NetId(2)).is_none());

  let _ = table
    .upsert(NetId(1), claim(&["2001:db8:1::/48"], &[], None))
    .expect("one network may restate its own space");
}

#[test]
fn releasing_a_route_spelled_with_host_bits_removes_it() {
  let mut table = ClaimTable::new();
  let _ = table
    .upsert(NetId(1), claim(&[], &["2001:db8:150::/48"], None))
    .expect("claim is free");
  // The same prefix written with host bits has to release the entry the table
  // holds, or the route would stay on the device and keep the prefix claimed.
  let delta = table.del_route(NetId(1), route("2001:db8:150::42/48"));
  assert_eq!(delta.del_route_li, vec![route("2001:db8:150::/48")]);
}

#[test]
fn a_route_claim_is_reported_in_its_network_form() {
  let mut table = ClaimTable::new();
  let spelled = cidr("2001:db8:100::42/48");
  let delta = table
    .upsert(NetId(1), claim(&[], &["2001:db8:100::42/48"], None))
    .expect("claim is free");
  // The device stores the network, and the delta names the same shape, so a
  // later release matches what is actually installed.
  assert_eq!(
    delta.add_route_li,
    vec![Ipv6Route::new(spelled.network(), None, 0)]
  );
  let released = table.remove(NetId(1));
  assert_eq!(released.del_route_li, delta.add_route_li);
}

#[test]
fn delta_reports_only_changed_items() {
  /// MTU the device was opened with, restored when no network asks for one.
  const BASE_MTU: u32 = 1500;
  let mut table = ClaimTable::new();
  let base_mtu = BASE_MTU;
  let addr_1 = cidr("2001:db8:1::1/64");
  let addr_2 = cidr("2001:db8:1:2::1/64");
  let addr_3 = cidr("2001:db8:1:3::1/64");
  let addr_other = cidr("2001:db8:2::1/64");
  let route_1 = route("2001:db8:100::/48");
  let route_2 = route("2001:db8:200::/48");

  let first = table
    .upsert(
      NetId(1),
      claim(
        &["2001:db8:1::1/64", "2001:db8:1:2::1/64"],
        &["2001:db8:100::/48"],
        Some(1400),
      ),
    )
    .expect("claim is free");
  assert_eq!(
    sorted_addr(first.add_addr_li.clone()),
    sorted_addr(vec![addr_1, addr_2])
  );
  assert_eq!(first.effective_mtu, Some(1400));

  let mut ctl = MockTunCtl::new(1500);
  table
    .sync_ctl(&mut ctl, &first, base_mtu)
    .expect("initial sync");
  assert_eq!(ctl.mtu, 1400);
  assert_eq!(
    sorted_addr(ctl.addr_li.clone()),
    sorted_addr(vec![addr_1, addr_2])
  );
  assert_eq!(
    sorted_route(ctl.route_li.clone()),
    vec![ctl.norm_route(route_1)]
  );

  let second = table
    .upsert(NetId(2), claim(&["2001:db8:2::1/64"], &[], Some(1500)))
    .expect("second network is free");
  assert_eq!(second.effective_mtu, None);
  table
    .sync_ctl(&mut ctl, &second, base_mtu)
    .expect("second sync");

  let delta = table
    .upsert(
      NetId(1),
      claim(
        &["2001:db8:1:2::1/64", "2001:db8:1:3::1/64"],
        &["2001:db8:200::/48"],
        Some(1300),
      ),
    )
    .expect("replacement is free");
  assert_eq!(sorted_addr(delta.add_addr_li.clone()), vec![addr_3]);
  assert_eq!(sorted_addr(delta.del_addr_li.clone()), vec![addr_1]);
  assert_eq!(delta.add_route_li, vec![route_2]);
  assert_eq!(delta.del_route_li, vec![route_1]);
  assert_eq!(delta.effective_mtu, Some(1300));

  let before = ctl.cmd_li.len();
  table
    .sync_ctl(&mut ctl, &delta, base_mtu)
    .expect("incremental sync");
  assert_eq!(ctl.cmd_li.len() - before, 5);
  assert_eq!(ctl.mtu, 1300);
  assert_eq!(
    sorted_addr(ctl.addr_li.clone()),
    sorted_addr(vec![addr_2, addr_3, addr_other])
  );
  assert_eq!(
    sorted_route(ctl.route_li.clone()),
    vec![ctl.norm_route(route_2)]
  );

  let unchanged = table
    .upsert(
      NetId(1),
      claim(
        &["2001:db8:1:2::1/64", "2001:db8:1:3::1/64"],
        &["2001:db8:200::/48"],
        Some(1300),
      ),
    )
    .expect("same claim");
  assert!(unchanged.is_empty());

  let removed = table.remove(NetId(2));
  assert_eq!(sorted_addr(removed.del_addr_li), vec![addr_other]);
  assert_eq!(removed.effective_mtu, None);

  let removed = table.remove(NetId(1));
  assert_eq!(
    sorted_addr(removed.del_addr_li.clone()),
    vec![addr_2, addr_3]
  );
  assert_eq!(removed.del_route_li, vec![route_2]);
  assert_eq!(table.effective_mtu(), None);
  // The last MTU claimant left, so the device returns to its opening MTU.
  assert!(removed.mtu_released);
  table
    .sync_ctl(&mut ctl, &removed, base_mtu)
    .expect("release sync");
  assert_eq!(ctl.mtu, base_mtu);
}

/// Async control sink backed by the synchronous mock device.
#[derive(Default)]
struct RefSink(RefCell<MockTunCtl>);

impl CtlSink for RefSink {
  async fn submit(&self, cmd: CtlCmd) -> TunResult<()> {
    self.0.borrow_mut().apply_cmd(cmd)
  }
}

/// Async control sink that records submitted commands.
#[derive(Default)]
struct RecSink {
  cmd_li: RefCell<Vec<CtlCmd>>,
}

impl CtlSink for RecSink {
  async fn submit(&self, cmd: CtlCmd) -> TunResult<()> {
    self.cmd_li.borrow_mut().push(cmd);
    Ok(())
  }
}

#[test]
fn submit_sends_removals_before_additions() {
  let del_addr = cidr("2001:db8:1::1/64");
  let add_addr = cidr("2001:db8:2::1/64");
  let del_route = route("2001:db8:1::/64");
  let add_route = route("2001:db8:2::/64");
  // One replacement carries both a removal and an addition of each kind.
  let mut table = ClaimTable::new();
  let _ = table
    .upsert(
      NetId(1),
      MuxClaim {
        addr_li: vec![del_addr],
        route_li: vec![del_route],
        mtu: None,
      },
    )
    .expect("claim is free");
  let delta = table
    .upsert(
      NetId(1),
      MuxClaim {
        addr_li: vec![add_addr],
        route_li: vec![add_route],
        mtu: None,
      },
    )
    .expect("replacement is free");
  let sink = RecSink::default();
  block_on(delta.submit(&sink, 1500)).expect("submit");
  assert_eq!(
    sink.cmd_li.borrow().as_slice(),
    &[
      CtlCmd::DelAddr(del_addr),
      CtlCmd::DelRoute(del_route),
      CtlCmd::AddAddr(add_addr),
      CtlCmd::AddRoute(add_route),
    ]
  );
}

#[test]
fn a_superseded_delta_is_refused() {
  let addr = cidr("2001:db8:9::1/64");
  let mut table = ClaimTable::new();
  let first = table
    .upsert(NetId(1), claim(&["2001:db8:9::1/64"], &[], None))
    .expect("claim is free");
  let removed = table.remove(NetId(1));
  let mut ctl = MockTunCtl::new(1500);
  table
    .sync_ctl(&mut ctl, &removed, 1500)
    .expect("remove applies");
  assert!(matches!(
    table.sync_ctl(&mut ctl, &first, 1500),
    Err(TunError::Superseded)
  ));
  assert!(ctl.addr_li().is_empty(), "the stale add must not land");

  // A delta whose change is still current replays as a no-op, which is the
  // recovery path that remains valid.
  table
    .sync_ctl(&mut ctl, &removed, 1500)
    .expect("current delta replays");
  assert!(ctl.addr_li().is_empty());

  let readded = table
    .upsert(NetId(1), claim(&["2001:db8:9::1/64"], &[], None))
    .expect("re-add is free");
  table
    .sync_ctl(&mut ctl, &readded, 1500)
    .expect("re-add applies");
  assert!(matches!(
    table.sync_ctl(&mut ctl, &removed, 1500),
    Err(TunError::Superseded)
  ));
  assert_eq!(ctl.addr_li(), &[addr]);
}

#[test]
fn a_route_delete_names_the_installed_metric() {
  let mut ctl = MockTunCtl::new(1500);
  let dst = cidr("2001:db8:9::/64");
  let installed = Ipv6Route::new(dst, None, 7);
  ctl.add_route(installed).expect("add route");
  ctl
    .del_route(Ipv6Route::new(dst, None, 9))
    .expect("wrong metric");
  assert_eq!(ctl.route_li(), &[installed], "another metric names no row");
  ctl.del_route(installed).expect("installed metric");
  assert!(ctl.route_li().is_empty());
}

#[test]
fn a_stale_mtu_delta_is_refused() {
  let mut table = ClaimTable::new();
  let mut ctl = MockTunCtl::new(1500);
  let first = table
    .upsert(NetId(1), claim(&["2001:db8:a::1/64"], &[], Some(1400)))
    .expect("claim is free");
  let second = table
    .upsert(NetId(2), claim(&["2001:db8:b::1/64"], &[], Some(1280)))
    .expect("second claim is free");
  table
    .sync_ctl(&mut ctl, &second, 1500)
    .expect("newer minimum applies");
  assert_eq!(ctl.mtu(), 1280);
  assert!(matches!(
    table.sync_ctl(&mut ctl, &first, 1500),
    Err(TunError::Superseded)
  ));
  assert_eq!(ctl.mtu(), 1280, "the stale delta must not raise the MTU");

  let released = table.remove(NetId(2));
  table
    .sync_ctl(&mut ctl, &released, 1500)
    .expect("release applies");
  let readded = table
    .upsert(NetId(2), claim(&["2001:db8:b::1/64"], &[], Some(1300)))
    .expect("re-add is free");
  table
    .sync_ctl(&mut ctl, &readded, 1500)
    .expect("re-add applies");
  assert_eq!(ctl.mtu(), 1300);
  assert!(matches!(
    table.sync_ctl(&mut ctl, &released, 1500),
    Err(TunError::Superseded)
  ));
  assert_eq!(ctl.mtu(), 1300, "a stale release must not reset the MTU");
}

#[test]
fn a_rejected_mtu_does_not_strand_addresses() {
  let addr = cidr("2001:db8:c::1/64");
  let mut table = ClaimTable::new();
  let mut ctl = MockTunCtl::new(1500);
  let bad = table
    .upsert(NetId(1), claim(&["2001:db8:c::1/64"], &[], Some(9000)))
    .expect("table accepts the claim");
  assert!(table.sync_ctl(&mut ctl, &bad, 1500).is_err());
  // Addresses land before the MTU check, so the table and device agree on
  // everything except the rejected MTU.
  assert!(ctl.addr_li().contains(&addr));
  assert_eq!(ctl.mtu(), 1500);
  let fixed = table
    .upsert(NetId(1), claim(&["2001:db8:c::1/64"], &[], Some(1400)))
    .expect("corrected claim");
  table
    .sync_ctl(&mut ctl, &fixed, 1500)
    .expect("correction applies");
  assert_eq!(ctl.mtu(), 1400);
  assert!(ctl.addr_li().contains(&addr));
}

#[test]
fn an_async_submit_repairs_a_changed_route_shape() {
  let addr = cidr("2001:db8:30::1/64");
  let dst = cidr("2001:db8:31::/64");
  let pinned = Ipv6Route::new(dst, Some(addr.addr()), 10);
  let plain = Ipv6Route::new(dst, None, 10);
  let mut table = ClaimTable::new();
  let ctl = RefSink(RefCell::new(MockTunCtl::new(1500)));
  let first = table
    .upsert(
      NetId(1),
      MuxClaim {
        addr_li: vec![addr],
        route_li: vec![pinned],
        mtu: None,
      },
    )
    .expect("claim is free");
  block_on(table.submit(&ctl, &first, 1500)).expect("initial submit");
  assert!(
    ctl
      .0
      .borrow()
      .route_li()
      .contains(&ctl.0.borrow().norm_route(pinned))
  );

  // The delete fails, so the device keeps the pinned shape while the table
  // moves to one without a source.
  ctl.0.borrow_mut().fail_del_route.set(true);
  let changed = table
    .upsert(
      NetId(1),
      MuxClaim {
        addr_li: vec![addr],
        route_li: vec![plain],
        mtu: None,
      },
    )
    .expect("replacement is free");
  assert!(block_on(table.submit(&ctl, &changed, 1500)).is_err());

  let other = table
    .upsert(NetId(2), claim(&["2001:db8:32::1/64"], &[], None))
    .expect("second claim is free");
  block_on(table.submit(&ctl, &other, 1500)).expect("repair submit");
  let device = ctl.0.borrow();
  assert!(device.route_li().contains(&device.norm_route(plain)));
  assert!(!device.route_li().contains(&device.norm_route(pinned)));
}

#[test]
fn a_failed_delete_is_reoffered_by_the_next_claim_change() {
  let a = cidr("2001:db8:10::1/64");
  let b = cidr("2001:db8:11::1/64");
  let c = cidr("2001:db8:12::1/64");
  let mut table = ClaimTable::new();
  let mut ctl = MockTunCtl::new(1500);
  let first = table
    .upsert(NetId(1), claim(&["2001:db8:10::1/64"], &[], None))
    .expect("claim is free");
  table.sync_ctl(&mut ctl, &first, 1500).expect("initial");
  assert!(ctl.addr_li().contains(&a));

  ctl.fail_del_addr.set(true);
  let mixed = table
    .upsert(NetId(1), claim(&["2001:db8:11::1/64"], &[], None))
    .expect("replacement is free");
  assert!(table.sync_ctl(&mut ctl, &mixed, 1500).is_err());
  assert!(ctl.addr_li().contains(&a), "the delete failed");
  assert!(!ctl.addr_li().contains(&b), "the add never ran");

  // The table no longer contains A, so without the pending record no later
  // diff would ever delete it from the device.
  let other = table
    .upsert(NetId(2), claim(&["2001:db8:12::1/64"], &[], None))
    .expect("second claim is free");
  table
    .sync_ctl(&mut ctl, &other, 1500)
    .expect("repair applies");
  assert!(!ctl.addr_li().contains(&a));
  assert!(ctl.addr_li().contains(&b));
  assert!(ctl.addr_li().contains(&c));
}

#[test]
fn a_noop_delta_after_a_repair_commit_keeps_the_obligation() {
  let dst = cidr("2001:db8:40::/64");
  let route = Ipv6Route::new(dst, None, 0);
  let mut table = ClaimTable::new();
  let mut ctl = MockTunCtl::new(1500);
  ctl.fail_add_route.set(true);
  let first = table
    .upsert(
      NetId(1),
      claim(&["2001:db8:40::1/64"], &["2001:db8:40::/64"], None),
    )
    .expect("claim is free");
  assert!(table.sync_ctl(&mut ctl, &first, 1500).is_err());
  // The next commit carries the repair, but the caller syncs only a no-op
  // delta of the same generation.
  let _repair = table
    .upsert(NetId(2), claim(&["2001:db8:41::1/64"], &[], None))
    .expect("second claim is free");
  let noop = table.del_addr(NetId(9), cidr("2001:db8:99::1/64"));
  table
    .sync_ctl(&mut ctl, &noop, 1500)
    .expect("no-op delta applies");
  assert!(!ctl.route_li().contains(&ctl.norm_route(route)));

  // A later unrelated change must still re-offer the failed entry.
  let next = table
    .upsert(NetId(3), claim(&["2001:db8:42::1/64"], &[], None))
    .expect("third claim is free");
  table
    .sync_ctl(&mut ctl, &next, 1500)
    .expect("repair applies");
  assert!(ctl.route_li().contains(&ctl.norm_route(route)));
  assert!(ctl.addr_li().contains(&cidr("2001:db8:40::1/64")));
}

#[test]
fn an_older_delta_success_does_not_clear_the_repair_obligation() {
  let addr = cidr("2001:db8:20::1/64");
  let dst = cidr("2001:db8:21::/64");
  let route = Ipv6Route::new(dst, None, 0);
  let mut table = ClaimTable::new();
  let mut ctl = MockTunCtl::new(1500);
  ctl.fail_add_route.set(true);
  let first = table
    .upsert(
      NetId(1),
      claim(&["2001:db8:20::1/64"], &["2001:db8:21::/64"], None),
    )
    .expect("claim is free");
  assert!(table.sync_ctl(&mut ctl, &first, 1500).is_err());
  assert!(!ctl.route_li().contains(&ctl.norm_route(route)));

  // A no-op delta of the same generation cannot clear the obligation: it was
  // not built after the failure and carries no repair.
  let noop = table.del_addr(NetId(9), addr);
  table
    .sync_ctl(&mut ctl, &noop, 1500)
    .expect("no-op delta applies");
  assert!(!ctl.route_li().contains(&ctl.norm_route(route)));

  // The next change was built after the failure, so it re-offers the route.
  let next = table
    .upsert(NetId(3), claim(&["2001:db8:23::1/64"], &[], None))
    .expect("third claim is free");
  table
    .sync_ctl(&mut ctl, &next, 1500)
    .expect("repair applies");
  assert!(ctl.route_li().contains(&ctl.norm_route(route)));
  assert!(ctl.addr_li().contains(&addr));
}

#[test]
fn a_failed_delta_is_reoffered_by_the_next_claim_change() {
  let dst = cidr("2001:db8:e::/64");
  let route = Ipv6Route::new(dst, None, 0);
  let mut table = ClaimTable::new();
  let mut ctl = MockTunCtl::new(1500);
  ctl.fail_add_route.set(true);
  let first = table
    .upsert(
      NetId(1),
      claim(&["2001:db8:d::1/64"], &["2001:db8:e::/64"], None),
    )
    .expect("claim is free");
  assert!(table.sync_ctl(&mut ctl, &first, 1500).is_err());
  assert!(!ctl.route_li().contains(&ctl.norm_route(route)));

  // An unrelated change on another network must re-offer the missing route.
  let second = table
    .upsert(NetId(2), claim(&["2001:db8:f::1/64"], &[], None))
    .expect("second claim is free");
  table
    .sync_ctl(&mut ctl, &second, 1500)
    .expect("repair applies");
  assert!(ctl.route_li().contains(&ctl.norm_route(route)));
}

#[test]
fn incremental_helpers_edit_one_item() {
  let mut table = ClaimTable::new();
  let addr = cidr("2001:db8:1::1/64");
  let route_1 = route("2001:db8:100::/48");
  let route_2 = route("2001:db8:200::/48");

  let delta = table.add_addr(NetId(1), addr).expect("free address");
  assert_eq!(delta.add_addr_li, vec![addr]);
  assert!(table.add_addr(NetId(1), addr).expect("repeat").is_empty());

  let delta = table.add_route(NetId(1), route_1).expect("free route");
  assert_eq!(delta.add_route_li, vec![route_1]);
  assert!(
    table
      .add_route(NetId(1), route_1)
      .expect("repeat")
      .is_empty()
  );

  let err = table
    .add_addr(NetId(2), cidr("2001:db8:1::2/128"))
    .expect_err("overlap conflicts");
  assert!(matches!(err, TunError::Conflict));
  assert!(table.claim(NetId(2)).is_none());

  let removed = table.del_route(NetId(1), route_1);
  assert_eq!(removed.del_route_li, vec![route_1]);
  assert!(table.del_route(NetId(1), route_1).is_empty());

  let removed = table.del_addr(NetId(1), addr);
  assert_eq!(removed.del_addr_li, vec![addr]);
  assert!(table.del_addr(NetId(1), addr).is_empty());

  let _ = table
    .upsert(NetId(2), claim(&[], &["2001:db8:100::/48"], None))
    .expect("free route");
  assert!(table.add_route(NetId(1), route_2).is_ok());
  assert_eq!(table.effective_mtu(), None);
}

#[test]
fn router_upsert_keeps_flows_when_prefixes_are_unchanged() {
  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim(&["2001:db8:a::/64"], &[], None));

  let pool = PktPool::new();
  let mut rx = batch_of(&pool, &[("2001:db8:a::1", "2001:db8:a::9")]);
  router.dispatch_rx(&mut rx, &mut |_, _| {});
  assert_eq!(router.flow_len(), 1);

  // An MTU-only control-plane delta rewrites the claim but not the prefixes,
  // so the pinned flow stays and the next packet still hits the cache.
  router.upsert(NetId(1), &claim(&["2001:db8:a::/64"], &[], Some(1400)));
  assert_eq!(router.flow_len(), 1);
  let mut rx = batch_of(&pool, &[("2001:db8:a::1", "2001:db8:a::9")]);
  let mut lpm_miss = 0;
  router.dispatch_rx(&mut rx, &mut |_, _| lpm_miss += 1);
  assert_eq!(lpm_miss, 1);
  assert_eq!(router.flow_len(), 1);

  // Any real prefix change still wipes the cache.
  router.upsert(NetId(1), &claim(&["2001:db8:b::/64"], &[], None));
  assert_eq!(router.flow_len(), 0);
}

#[test]
fn router_prefers_longest_prefix() {
  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim(&["2001:db8::/32"], &[], None));
  router.upsert(NetId(2), &claim(&["2001:db8:1::/48"], &[], None));

  let pool = PktPool::new();
  let mut rx = batch_of(
    &pool,
    &[
      ("2001:db8:1::2", "2001:db8:1::9"),
      ("2001:db8:2::2", "2001:db8:2::9"),
    ],
  );
  let mut got = Vec::new();
  router.dispatch_rx(&mut rx, &mut |net, pkt| got.push((net, dst_of(&pkt))));
  assert!(rx.is_empty());
  assert_eq!(
    got,
    vec![
      (NetId(2), ip_u128("2001:db8:1::9")),
      (NetId(1), ip_u128("2001:db8:2::9"))
    ]
  );
}

#[test]
fn router_validates_source_network() {
  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim(&["2001:db8:1::/48"], &[], None));
  router.upsert(NetId(2), &claim(&["2001:db8:2::/64"], &[], None));

  let pool = PktPool::new();
  let mut rx = batch_of(
    &pool,
    &[
      ("2001:db8:1::2", "2001:db8:2::9"),
      ("2001:db8:2::2", "2001:db8:2::9"),
      ("2001:db8:3::2", "2001:db8:3::9"),
    ],
  );
  let mut raw = pool
    .alloc_one(DEF_HEADROOM, DEF_TAILROOM, 8)
    .expect("pool allocates one packet");
  assert!(raw.put_payload(&[0x60; 8]));
  rx.push(raw);

  let mut got = Vec::new();
  router.dispatch_rx(&mut rx, &mut |net, _| got.push(net));
  assert!(rx.is_empty());
  assert_eq!(got, vec![NetId(2)]);
}

#[test]
fn mux_keeps_the_router_in_step_with_the_table() {
  let mut mux = Mux::new();
  let delta = mux
    .upsert(NetId(1), claim(&["2001:db8:1::1/64"], &[], None))
    .expect("claim is free");
  assert_eq!(delta.add_addr_li.len(), 1);

  let pool = PktPool::new();
  let mut seen = Vec::new();
  let mut rx = batch_of(&pool, &[("2001:db8:1::2", "2001:db8:1::9")]);
  mux
    .router_mut()
    .dispatch_rx(&mut rx, &mut |net, _| seen.push(net));
  assert_eq!(seen, vec![NetId(1)]);

  let delta = mux.remove(NetId(1));
  assert_eq!(delta.del_addr_li.len(), 1);
  let mut seen = 0;
  let mut rx = batch_of(&pool, &[("2001:db8:1::2", "2001:db8:1::9")]);
  mux.router_mut().dispatch_rx(&mut rx, &mut |_, _| seen += 1);
  assert_eq!(seen, 0, "a removed network receives nothing");
}

#[test]
fn router_caches_flow_affinity() {
  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim(&["2001:db8:1::/48"], &[], None));
  let pool = PktPool::new();

  let mut seen = 0u32;
  let mut rx = batch_of(&pool, &[("2001:db8:1::2", "2001:db8:1::9")]);
  router.dispatch_rx(&mut rx, &mut |_, _| seen += 1);
  assert_eq!(seen, 1);
  assert_eq!(router.flow_len(), 1);

  let mut rx = batch_of(&pool, &[("2001:db8:1::2", "2001:db8:1::9")]);
  router.dispatch_rx(&mut rx, &mut |_, _| seen += 1);
  assert_eq!(seen, 2);
  assert_eq!(router.flow_len(), 1);

  router.upsert(NetId(2), &claim(&["2001:db8:2::/64"], &[], None));
  assert_eq!(router.flow_len(), 0);

  let mut rx = batch_of(&pool, &[("2001:db8:1::2", "2001:db8:1::9")]);
  router.dispatch_rx(&mut rx, &mut |_, _| seen += 1);
  assert_eq!(router.flow_len(), 1);
  router.remove(NetId(2));
  assert_eq!(router.flow_len(), 0);
}

#[test]
fn flow_cache_is_bounded_and_expires() {
  let mut cache = FlowCache::new();
  for idx in 0..FLOW_CACHE_LIMIT + 8 {
    cache.insert(FlowKey::new(idx as u128, 0), NetId(1), 100);
  }
  assert!(cache.len() <= FLOW_CACHE_LIMIT);

  let key = FlowKey::new(7, 0);
  cache.insert(key, NetId(2), 200);
  assert_eq!(cache.get(key, 200), Some(NetId(2)));
  assert_eq!(cache.get(key, 200 + FLOW_TTL_SEC + 1), None);

  cache.insert(FlowKey::new(9, 9), NetId(1), 200 + FLOW_TTL_SEC + 1);
  cache.insert(FlowKey::new(10, 10), NetId(1), 200 + FLOW_TTL_SEC + 1);
  assert_eq!(cache.len(), 2);
}

#[test]
fn collect_tx_enforces_network_isolation() {
  let mut router = MuxRouter::new();
  router.upsert(
    NetId(1),
    &claim(&["2001:db8:1::/48"], &["2001:db8:100::/48"], None),
  );

  let pool = PktPool::new();
  let mut tx = batch_of(
    &pool,
    &[
      ("2001:db8:1::1", "2001:db8:1::9"),
      ("2001:db8:1::1", "2001:db8:100::9"),
      ("2001:db8:1::1", "2001:db8:2::9"),
    ],
  );
  let mut nic_out = PktBatch::new(pool.clone());
  router.collect_tx(NetId(1), &mut tx, &mut nic_out);
  assert!(tx.is_empty());
  assert_eq!(nic_out.len(), 2);
  assert!(
    nic_out
      .slice()
      .iter()
      .all(|pkt| pkt.meta().net_id == NetId(1))
  );
  assert_eq!(dst_of(&nic_out.slice()[0]), ip_u128("2001:db8:1::9"));
  assert_eq!(dst_of(&nic_out.slice()[1]), ip_u128("2001:db8:100::9"));

  let mut tx = batch_of(&pool, &[("2001:db8:1::1", "2001:db8:1::9")]);
  let mut nic_out = PktBatch::new(pool.clone());
  router.collect_tx(NetId(9), &mut tx, &mut nic_out);
  assert!(tx.is_empty());
  assert!(nic_out.is_empty());
}

#[test]
fn flow_cache_churn_and_cross_prefix_lpm() {
  let mut cache = FlowCache::new();
  for idx in 0..(FLOW_CACHE_LIMIT * 2) {
    cache.insert(FlowKey::new(idx as u128, 1), NetId(1), 500);
  }
  assert!(cache.len() <= FLOW_CACHE_LIMIT);
  // Stale table clears in O(1) once max_seen_sec expires.
  assert_eq!(cache.get(FlowKey::new(0, 1), 500 + FLOW_TTL_SEC + 1), None);
  assert_eq!(cache.len(), 0);

  let mut router = MuxRouter::new();
  router.upsert(
    NetId(1),
    &claim(&["2001:db8::/32"], &["2001:db8:99::/48"], None),
  );
  router.upsert(NetId(2), &claim(&["2001:db8:1::/48"], &[], None));
  router.upsert(NetId(3), &claim(&["2001:db8:1:2::/64"], &[], None));
  router.upsert(NetId(4), &claim(&["2001:db8:1:2::9/128"], &[], None));

  let pool = PktPool::new();
  // Source lies in 2001:db8::/32 while dst hits route 2001:db8:99::/48 on NetId(1).
  let mut rx = batch_of(
    &pool,
    &[
      ("2001:db8:88::2", "2001:db8:99::7"),
      ("2001:db8:1:2::1", "2001:db8:1:2::9"),
      ("2001:db8:1:2::1", "2001:db8:1:2::8"),
      ("2001:db8:1::2", "2001:db8:1::9"),
      ("2001:db8:9::2", "2001:db8:9::9"),
    ],
  );
  let mut got = Vec::new();
  router.dispatch_rx(&mut rx, &mut |net, _| got.push(net));
  // Packet 2 src (2001:db8:1:2::1) is NOT owned by NetId(4), which only claims ::9/128!
  assert_eq!(got, vec![NetId(1), NetId(3), NetId(2), NetId(1)]);
}

fn ip_u128(text: &str) -> u128 {
  u128::from_be_bytes(
    text
      .parse::<Ipv6Addr>()
      .expect("valid IPv6 address")
      .octets(),
  )
}

#[test]
fn identical_prefixes_across_networks_conflict() {
  let mut table = ClaimTable::new();
  let _ = table
    .upsert(NetId(1), claim(&["2001:db8:1::/64"], &[], None))
    .expect("first claim is free");
  let err = table
    .upsert(NetId(2), claim(&["2001:db8:1::/64"], &[], None))
    .expect_err("the very same prefix conflicts");
  assert!(matches!(err, TunError::Conflict));
  assert!(table.claim(NetId(2)).is_none());
}

#[test]
fn a_default_prefix_matches_every_destination() {
  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim(&["::/0"], &[], None));

  let mut rx = batch_of(
    &pool(),
    &[
      ("2001:db8:9::1", "2001:db8:7::1"),
      ("fd00::1", "2001:db8::1"),
    ],
  );
  let mut hit_li = Vec::new();
  router.dispatch_rx(&mut rx, &mut |net, _| hit_li.push(net));
  assert_eq!(hit_li, [NetId(1), NetId(1)]);

  let mut tx = batch_of(&pool(), &[("2001:db8:1::1", "2001:dead::1")]);
  let mut nic_out = PktBatch::new(pool());
  router.collect_tx(NetId(1), &mut tx, &mut nic_out);
  assert_eq!(nic_out.len(), 1);
}

#[test]
fn a_full_batch_of_sixty_four_packets_routes_completely() {
  // Mirrors the benchmark shape: eight disjoint prefixes, sixty-four packets
  // spread over them, every packet must find its owner.
  let mut router = MuxRouter::new();
  for idx in 0..8u16 {
    let mut claim = MuxClaim::default();
    claim
      .addr_li
      .push(Ipv6Cidr::new(Ipv6Addr::new(0xfd00, 0, idx + 1, 0, 0, 0, 0, 1), 64).expect("cidr"));
    router.upsert(NetId(u32::from(idx) + 1), &claim);
  }
  let pool = pool();
  let mut rx = PktBatch::new(pool.clone());
  for idx in 0..64u16 {
    let net_idx = idx % 8;
    let src = Ipv6Addr::new(0xfd00, 0, net_idx + 1, 0, 0, 0, 0, 2);
    let dst = Ipv6Addr::new(0xfd00, 0, net_idx + 1, 0, 0, 0, 0, idx);
    let raw = udp6(src, dst, 5000, 6000, &[0x24; 64]);
    let mut pkt = rx
      .alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())
      .expect("alloc");
    assert!(pkt.put_payload(&raw));
    rx.push(pkt);
  }
  assert_eq!(rx.len(), 64);
  let mut accepted = 0;
  router.dispatch_rx(&mut rx, &mut |_, _| accepted += 1);
  assert_eq!(accepted, 64, "every packet of the batch finds its network");
}

/// A prefix change rewrites the address and the route that pinned it, once.
#[test]
fn prefix_change_rewrites_the_pinned_route_once() {
  let mut table = ClaimTable::new();
  let mut ctl = MockTunCtl::new(1500);
  let wide: Ipv6Cidr = "2001:db8:200::1/48".parse().expect("CIDR");
  let narrow: Ipv6Cidr = "2001:db8:200::1/64".parse().expect("CIDR");
  let dst: Ipv6Cidr = "2001:db8:300::/48".parse().expect("CIDR");
  let route = Ipv6Route::new(dst, Some(wide.addr()), 10);

  let first = table
    .upsert(
      NetId(1),
      MuxClaim {
        addr_li: vec![wide],
        route_li: vec![route],
        mtu: None,
      },
    )
    .expect("claim is free");
  table.sync_ctl(&mut ctl, &first, 1500).expect("apply");
  assert!(ctl.addr_li.contains(&wide));
  assert!(ctl.route_li.contains(&route));

  ctl.cmd_li.clear();
  let second = table
    .upsert(
      NetId(1),
      MuxClaim {
        addr_li: vec![narrow],
        route_li: vec![route],
        mtu: None,
      },
    )
    .expect("the same network may reshape its address");
  table.sync_ctl(&mut ctl, &second, 1500).expect("apply");
  assert!(ctl.addr_li.contains(&narrow));
  assert!(
    ctl.route_li.contains(&route),
    "the route gets its preferred source back"
  );
  assert_eq!(
    ctl.cmd_li.len(),
    4,
    "delete address, delete route, add address, add route"
  );

  // Replaying a finished delta issues nothing at all.
  table.sync_ctl(&mut ctl, &second, 1500).expect("replay");
  assert_eq!(ctl.cmd_li.len(), 4, "a replay is a no-op");
}

/// A delta that stopped halfway converges when the same delta is replayed.
#[test]
fn a_failed_delta_converges_when_replayed() {
  let mut table = ClaimTable::new();
  let mut ctl = MockTunCtl::new(1500);
  let wide: Ipv6Cidr = "2001:db8:400::1/48".parse().expect("CIDR");
  let narrow: Ipv6Cidr = "2001:db8:400::1/64".parse().expect("CIDR");
  let dst: Ipv6Cidr = "2001:db8:500::/48".parse().expect("CIDR");
  let route = Ipv6Route::new(dst, Some(wide.addr()), 10);

  let first = table
    .upsert(
      NetId(1),
      MuxClaim {
        addr_li: vec![wide],
        route_li: vec![route],
        mtu: None,
      },
    )
    .expect("claim is free");
  table.sync_ctl(&mut ctl, &first, 1500).expect("apply");

  let second = table
    .upsert(
      NetId(1),
      MuxClaim {
        addr_li: vec![narrow],
        route_li: vec![route],
        mtu: None,
      },
    )
    .expect("reshape");
  ctl.fail_add_route.set(true);
  assert!(
    table.sync_ctl(&mut ctl, &second, 1500).is_err(),
    "the injected failure stops the delta"
  );
  assert!(!ctl.route_li.contains(&route), "the route was removed");

  // The table already holds the new claim, so replaying the same delta is the
  // only recovery path available to a caller.
  table
    .sync_ctl(&mut ctl, &second, 1500)
    .expect("replay converges");
  assert!(ctl.addr_li.contains(&narrow));
  assert!(ctl.route_li.contains(&route));
}

/// Removing an address clears the source of the routes that pinned it.
#[test]
fn removing_an_address_clears_the_source_it_pinned() {
  let mut table = ClaimTable::new();
  let mut ctl = MockTunCtl::new(1500);
  let addr: Ipv6Cidr = "2001:db8:600::1/64".parse().expect("CIDR");
  let dst: Ipv6Cidr = "2001:db8:700::/48".parse().expect("CIDR");
  let route = Ipv6Route::new(dst, Some(addr.addr()), 10);
  let first = table
    .upsert(
      NetId(1),
      MuxClaim {
        addr_li: vec![addr],
        route_li: vec![route],
        mtu: None,
      },
    )
    .expect("claim is free");
  table.sync_ctl(&mut ctl, &first, 1500).expect("apply");
  assert!(ctl.route_li.contains(&route));

  let delta = table.del_addr(NetId(1), addr);
  assert_eq!(delta.del_addr_li, vec![addr]);
  table.sync_ctl(&mut ctl, &delta, 1500).expect("apply");

  // The kernel depins the route, and the claim follows so a later reconcile
  // does not expect a source the device cannot hold.
  let claimed = table.claim(NetId(1)).expect("the route keeps the network");
  let neutral = Ipv6Route::new(dst, None, 10);
  assert_eq!(claimed.route_li, vec![neutral]);
  assert!(ctl.route_li.contains(&neutral));

  // Replaying the finished delta issues nothing.
  let ops = ctl.cmd_li.len();
  table.sync_ctl(&mut ctl, &delta, 1500).expect("replay");
  assert_eq!(ctl.cmd_li.len(), ops);
}

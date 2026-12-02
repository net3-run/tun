use core::{mem::size_of, str::FromStr};
use std::{cell::RefCell, net::Ipv6Addr};

use aok::{OK, Void};
use itun_trait::{
  CtlCache, CtlCmd, CtlSink, GsoKind, Ipv6Cidr, Ipv6Route, MIN_MTU, NetId, PktMeta, Result,
  TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue, Vnet, VnetSpec, test_util::block_on,
};
use log::info;

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

/// Host address used across the prefix tests.
const HOST: Ipv6Addr = Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 1);

fn cidr(text: &str) -> Ipv6Cidr {
  Ipv6Cidr::from_str(text).expect("valid IPv6 CIDR")
}

#[test]
fn cidr_prefix_edge() -> Void {
  info!("check /0, /64 and /128 prefixes");
  let everywhere = cidr("::/0");
  assert_eq!(everywhere.prefix(), 0);
  assert_eq!(everywhere.mask_u128(), 0);
  assert_eq!(everywhere.net_u128(), 0);
  assert!(everywhere.contains(HOST));
  assert!(everywhere.contains(Ipv6Addr::LOCALHOST));
  assert_eq!(everywhere.network(), everywhere);

  let net = cidr("2001:db8::/64");
  assert_eq!(net.prefix(), 64);
  assert_eq!(net.mask_u128(), u128::MAX << 64);
  assert_eq!(
    net.net_u128(),
    u128::from_be_bytes(HOST.octets()) & (u128::MAX << 64)
  );
  assert!(net.contains(HOST));
  assert!(!net.contains(Ipv6Addr::LOCALHOST));
  assert_eq!(net.network(), net);

  // Host bits stay in the value but are masked out of the network.
  let with_host = Ipv6Cidr::new(HOST, 64)?;
  assert_ne!(with_host, net);
  assert_eq!(with_host.network(), net);

  let host = Ipv6Cidr::host(HOST);
  assert_eq!(host.prefix(), 128);
  assert_eq!(host.mask_u128(), u128::MAX);
  assert!(host.contains(HOST));
  assert!(!host.contains(Ipv6Addr::LOCALHOST));
  assert_eq!(host.to_string(), "2001:db8::1/128");

  // Prefix widths that are not multiples of eight must mask exactly, with no
  // byte-rounded neighbour accepted.
  let odd = cidr("2001:db8::1/65");
  assert_eq!(odd.mask_u128(), u128::MAX << 63);
  assert_eq!(odd.network(), cidr("2001:db8::/65"));
  let narrow = cidr("2001:db8::1/127");
  assert_eq!(narrow.mask_u128(), u128::MAX << 1);
  assert!(narrow.contains(HOST));
  assert!(!narrow.contains(Ipv6Addr::LOCALHOST));
  // A link-local address belongs to the kernel's address configuration and is
  // never claimable by a virtual network.
  assert!(!cidr("fe80::1/64").is_claimable());
  assert!(!cidr("ff02::1/64").is_claimable());
  assert!(!cidr("::1/128").is_claimable());
  assert!(!cidr("::/0").is_claimable());
  assert!(cidr("2001:db8::1/64").is_claimable());
  assert!(cidr("fd00::1/64").is_claimable());

  assert!(matches!(
    Ipv6Cidr::new(HOST, 129),
    Err(TunError::InvalidCidr)
  ));
  assert!(matches!(
    Ipv6Cidr::from_str("2001:db8::/129"),
    Err(TunError::InvalidCidr)
  ));
  assert!(matches!(
    Ipv6Cidr::from_str("2001:db8::/wide"),
    Err(TunError::InvalidCidr)
  ));
  assert!(matches!(
    Ipv6Cidr::from_str("not-an-address"),
    Err(TunError::Addr(_))
  ));
  OK
}

#[test]
fn cidr_overlap_and_contain() -> Void {
  let wide = cidr("2001:db8::/32");
  let narrow = cidr("2001:db8:1::/48");
  let apart = cidr("2001:db9::/32");
  let host = cidr("2001:db8:1::7/128");

  assert!(wide.overlaps(&narrow));
  assert!(narrow.overlaps(&wide));
  assert!(!wide.overlaps(&apart));
  assert!(!apart.overlaps(&wide));
  assert!(wide.overlaps(&cidr("::/0")));
  assert!(host.overlaps(&narrow));

  assert!(wide.contains_cidr(&narrow));
  assert!(!narrow.contains_cidr(&wide));
  assert!(wide.contains_cidr(&wide));
  assert!(wide.contains_cidr(&host));
  assert!(!wide.contains_cidr(&apart));
  assert!(!host.contains_cidr(&narrow));

  // Equal-length prefixes overlap exactly when they are equal.
  assert!(!cidr("2001:db8::1/128").overlaps(&cidr("2001:db8::2/128")));
  assert!(cidr("2001:db8::1/128").overlaps(&cidr("2001:db8::1/128")));
  OK
}

#[test]
fn cidr_text_roundtrip() -> Void {
  for text in ["::/0", "2001:db8::/32", "2001:db8::1/128", "fd00::42/64"] {
    let parsed = cidr(text);
    assert_eq!(parsed.to_string(), text);
    assert_eq!(Ipv6Cidr::from_str(&parsed.to_string())?, parsed);
  }
  assert_eq!(cidr("::1"), Ipv6Cidr::host(Ipv6Addr::LOCALHOST));
  assert_eq!(cidr(" 2001:db8::/64 "), cidr("2001:db8::/64"));
  OK
}

#[test]
fn pkt_meta_layout() -> Void {
  assert_eq!(size_of::<PktMeta>(), 16);
  assert_eq!(size_of::<GsoKind>(), 1);
  // The discriminants are a wire-visible contract, not stylistic numbering: a
  // default-built descriptor must mean "no offload".
  assert_eq!(GsoKind::None as u8, 0);
  assert_eq!(GsoKind::TcpV6 as u8, 1);
  assert_eq!(GsoKind::UdpV6 as u8, 2);

  let meta = PktMeta {
    flow_hash: 0xdead_beef,
    net_id: NetId(7),
    gso_size: 1448,
    csum_start: 40,
    csum_offset: 16,
    gso_kind: GsoKind::TcpV6,
    needs_csum: true,
  };
  assert_ne!(meta, PktMeta::default());
  assert_eq!(meta.net_id, NetId(7));
  OK
}

#[test]
fn cfg_validate() -> Void {
  let def = TunCfg::new();
  assert_eq!(def, TunCfg::default());
  assert_eq!(def.name, "");
  assert_eq!(def.mtu, 1500);
  assert_eq!(def.queue_cnt, 1);
  assert!(def.vnet_hdr);
  assert_eq!(def.headroom, 128);
  assert_eq!(def.tailroom, 32);
  assert!(def.drop_link_local);
  assert!(def.drop_multicast);
  def.validate()?;

  assert!(matches!(
    TunCfg::new().with_mtu(1279).validate(),
    Err(TunError::InvalidMtu(1279))
  ));
  TunCfg::new().with_mtu(MIN_MTU).validate()?;
  assert!(matches!(
    TunCfg::new().with_queue_cnt(0).validate(),
    Err(TunError::InvalidQueueCnt(0))
  ));
  assert!(matches!(
    TunCfg::new().with_name("abcdefghijklmnop").validate(),
    Err(TunError::InvalidName)
  ));
  assert!(matches!(
    TunCfg::new().with_name("it un0").validate(),
    Err(TunError::InvalidName)
  ));
  TunCfg::new().with_name("itun.0").validate()?;

  let custom = TunCfg::new()
    .with_name("itun1")
    .with_mtu(9000)
    .with_queue_cnt(4)
    .with_vnet_hdr(false)
    .with_headroom(64)
    .with_tailroom(16)
    .with_drop_link_local(false)
    .with_drop_multicast(false);
  custom.validate()?;
  assert_eq!(
    custom,
    TunCfg {
      name: "itun1".to_owned(),
      mtu: 9000,
      queue_cnt: 4,
      vnet_hdr: false,
      headroom: 64,
      tailroom: 16,
      drop_link_local: false,
      drop_multicast: false,
    }
  );
  OK
}

/// Packet backed by one flat allocation, mirroring what `itun_pkt` does on top
/// of a pooled buffer.
struct TestPkt {
  raw: Vec<u8>,
  head: usize,
  len: usize,
  meta: PktMeta,
}

impl TestPkt {
  fn with_cap(headroom: usize, tailroom: usize, cap: usize) -> Self {
    Self {
      raw: vec![0; headroom + cap + tailroom],
      head: headroom,
      len: 0,
      meta: PktMeta::default(),
    }
  }
}

impl TunPkt for TestPkt {
  fn payload(&self) -> &[u8] {
    &self.raw[self.head..self.head + self.len]
  }

  fn payload_mut(&mut self) -> &mut [u8] {
    &mut self.raw[self.head..self.head + self.len]
  }

  fn meta(&self) -> PktMeta {
    self.meta
  }

  fn set_meta(&mut self, meta: PktMeta) {
    self.meta = meta;
  }

  fn headroom(&self) -> usize {
    self.head
  }

  fn tailroom(&self) -> usize {
    self.raw.len() - self.head - self.len
  }

  fn push_head(&mut self, n: usize) -> bool {
    if n > self.head {
      return false;
    }
    self.head -= n;
    self.len += n;
    true
  }

  fn pull_head(&mut self, n: usize) -> bool {
    if n > self.len {
      return false;
    }
    self.head += n;
    self.len -= n;
    true
  }

  fn spare_head_mut(&mut self, n: usize) -> Option<&mut [u8]> {
    if n > self.head {
      return None;
    }
    Some(&mut self.raw[self.head - n..self.head])
  }

  fn push_tail(&mut self, n: usize) -> bool {
    if n > self.tailroom() {
      return false;
    }
    self.len += n;
    true
  }

  fn pull_tail(&mut self, n: usize) -> bool {
    if n > self.len {
      return false;
    }
    self.len -= n;
    true
  }

  fn spare_tail_mut(&mut self, n: usize) -> Option<&mut [u8]> {
    if n > self.tailroom() {
      return None;
    }
    let end = self.head + self.len;
    Some(&mut self.raw[end..end + n])
  }

  fn set_payload_len(&mut self, len: usize) -> bool {
    if len > self.raw.len() - self.head {
      return false;
    }
    self.len = len;
    true
  }
}

#[derive(Default)]
struct TestBatch {
  pkt_li: Vec<TestPkt>,
}

impl TunBatch for TestBatch {
  type Pkt = TestPkt;

  fn len(&self) -> usize {
    self.pkt_li.len()
  }

  fn is_empty(&self) -> bool {
    self.pkt_li.is_empty()
  }

  fn clear(&mut self) {
    self.pkt_li.clear();
  }

  fn push(&mut self, pkt: TestPkt) {
    self.pkt_li.push(pkt);
  }

  fn pop(&mut self) -> Option<TestPkt> {
    self.pkt_li.pop()
  }

  fn slice(&self) -> &[TestPkt] {
    &self.pkt_li
  }

  fn slice_mut(&mut self) -> &mut [TestPkt] {
    &mut self.pkt_li
  }

  fn drop_front(&mut self, n: usize) {
    let cnt = n.min(self.pkt_li.len());
    self.pkt_li.drain(..cnt);
  }

  fn alloc_one(&mut self, headroom: usize, tailroom: usize, cap: usize) -> Result<TestPkt> {
    Ok(TestPkt::with_cap(headroom, tailroom, cap))
  }
}

#[test]
fn pkt_head_tail_is_zero_copy() -> Void {
  let mut pkt = TestPkt::with_cap(128, 32, 1500);
  assert_eq!(pkt.headroom(), 128);
  assert_eq!(pkt.tailroom(), 1532);
  assert!(pkt.push_tail(20));
  let payload = pkt.payload().as_ptr();
  for (idx, byte) in pkt.payload_mut().iter_mut().enumerate() {
    *byte = idx as u8;
  }

  // An encapsulation header goes in front without moving the payload.
  pkt.spare_head_mut(16).expect("headroom left").fill(0xAA);
  assert!(pkt.push_head(16));
  assert_eq!(pkt.headroom(), 112);
  assert_eq!(pkt.payload()[16..].as_ptr(), payload);
  assert_eq!(&pkt.payload()[..16], &[0xAA; 16]);
  for (idx, byte) in pkt.payload()[16..].iter().enumerate() {
    assert_eq!(*byte, idx as u8);
  }

  // An AEAD tag goes behind it the same way.
  pkt.spare_tail_mut(16).expect("tailroom left").fill(0x55);
  assert!(pkt.push_tail(16));
  assert_eq!(&pkt.payload()[36..52], &[0x55; 16]);

  // Over-committing fails and leaves the packet untouched.
  assert!(!pkt.push_tail(1497));
  assert!(!pkt.pull_head(53));
  assert!(pkt.spare_head_mut(113).is_none());
  assert!(pkt.spare_tail_mut(1497).is_none());

  let meta = PktMeta {
    flow_hash: 5,
    net_id: NetId(2),
    ..PktMeta::default()
  };
  pkt.set_meta(meta);
  assert_eq!(pkt.meta(), meta);

  assert!(pkt.push_tail(1496));
  assert_eq!(pkt.payload().len(), 1548);
  assert!(!pkt.set_payload_len(1549));
  assert!(pkt.set_payload_len(1548));

  assert!(pkt.pull_head(16));
  assert_eq!(pkt.headroom(), 128);
  assert!(pkt.pull_tail(16));
  assert_eq!(pkt.tailroom(), 16);
  assert!(!pkt.pull_head(1533));
  OK
}

#[test]
fn batch_drop_front_and_pop() -> Void {
  let mut src = TestBatch::default();
  src.push(TestPkt::with_cap(128, 32, 64));
  src.push(TestPkt::with_cap(128, 32, 64));
  assert_eq!(src.len(), 2);
  assert!(!src.is_empty());
  assert_eq!(src.slice().len(), 2);
  assert_eq!(src.slice_mut().len(), 2);
  assert!(src.pop().is_some());
  assert_eq!(src.len(), 1);

  src.drop_front(1);
  assert!(src.is_empty());
  OK
}

/// In-memory control handle that records the edits it applies.
#[derive(Default)]
struct MemCtl {
  mtu: u32,
  addr_li: Vec<Ipv6Cidr>,
  route_li: Vec<Ipv6Route>,
  add_cnt: u32,
  del_cnt: u32,
  route_add_cnt: u32,
  route_del_cnt: u32,
  /// Metric that replaces `0`, standing in for Linux's kernel default.
  norm_to: Option<u32>,
  /// Store the masked request instead of the normal form, so a test can put a
  /// raw metric 0 in the snapshot and exercise the have-side comparison.
  store_raw: bool,
}

impl TunCtl for MemCtl {
  fn name(&self) -> &str {
    "itun-test"
  }

  fn norm_route(&self, route: Ipv6Route) -> Ipv6Route {
    let route = route.masked();
    match (self.norm_to, route.metric) {
      (Some(to), 0) => Ipv6Route::new(route.dst, route.pref_src, to),
      _ => route,
    }
  }

  fn if_idx(&self) -> u32 {
    7
  }

  fn mtu(&self) -> u32 {
    self.mtu
  }

  fn set_mtu(&mut self, mtu: u32) -> Result<()> {
    if mtu < MIN_MTU {
      return Err(TunError::InvalidMtu(mtu));
    }
    self.mtu = mtu;
    Ok(())
  }

  /// Replaces another prefix of the same address, like every backend and the
  /// contract require; comparing the whole CIDR would hide a flip-flop.
  fn add_addr(&mut self, cidr: Ipv6Cidr) -> Result<()> {
    self.addr_li.retain(|have| have.addr() != cidr.addr());
    self.addr_li.push(cidr);
    self.add_cnt += 1;
    Ok(())
  }

  /// Names the address alone, like the device call.
  fn del_addr(&mut self, cidr: Ipv6Cidr) -> Result<()> {
    if !self.addr_li.iter().any(|have| have.addr() == cidr.addr()) {
      return Ok(());
    }
    self.addr_li.retain(|have| have.addr() != cidr.addr());
    self.del_cnt += 1;
    Ok(())
  }

  fn addr_li(&self) -> &[Ipv6Cidr] {
    &self.addr_li
  }

  /// Stores the masked route, the shape a kernel keeps and every backend
  /// caches, so the double cannot hide a difference the real device would show.
  /// Like Linux and the mock, a different metric replaces the row while a new
  /// preferred source alone leaves it untouched; macOS keeps its row.
  fn add_route(&mut self, route: Ipv6Route) -> Result<()> {
    let route = if self.store_raw {
      route.masked()
    } else {
      self.norm_route(route)
    };
    if self
      .route_li
      .iter()
      .any(|have| have.dst == route.dst && have.metric == route.metric)
    {
      return Ok(());
    }
    self.route_li.retain(|have| have.dst != route.dst);
    self.route_li.push(route);
    self.route_add_cnt += 1;
    Ok(())
  }

  fn del_route(&mut self, route: Ipv6Route) -> Result<()> {
    let route = route.masked();
    self.route_li.retain(|have| have.dst != route.dst);
    self.route_del_cnt += 1;
    Ok(())
  }

  fn route_li(&self) -> &[Ipv6Route] {
    &self.route_li
  }
}

#[test]
fn tun_ctl_default_sync() -> Void {
  let a = cidr("fd00::a/128");
  let b = cidr("fd00::b/128");
  let c = cidr("fd00::c/128");
  let route = Ipv6Route::new(cidr("fd00:1::/48"), Some(cidr("fd00::a/128").addr()), 10);
  let mut ctl = MemCtl {
    mtu: 1500,
    ..MemCtl::default()
  };

  ctl.apply_cmd(CtlCmd::SyncAddrList(vec![a, b]))?;
  assert_eq!(ctl.addr_li(), [a, b].as_slice());
  assert_eq!((ctl.add_cnt, ctl.del_cnt), (2, 0));

  // One stale entry, one new entry: exactly one edit per side.
  ctl.apply_cmd(CtlCmd::SyncAddrList(vec![a, c]))?;
  assert_eq!(ctl.addr_li(), [a, c].as_slice());
  assert_eq!((ctl.add_cnt, ctl.del_cnt), (3, 1));

  // Repeating the same sync, duplicates included, issues no edit.
  ctl.sync_addr_li(&[a, c, c])?;
  assert_eq!((ctl.add_cnt, ctl.del_cnt), (3, 1));

  ctl.apply_cmd(CtlCmd::SetMtu(9000))?;
  assert_eq!(ctl.mtu(), 9000);
  assert!(matches!(
    ctl.apply_cmd(CtlCmd::SetMtu(1200)),
    Err(TunError::InvalidMtu(1200))
  ));

  ctl.apply_cmd(CtlCmd::SyncRouteList(vec![route]))?;
  assert_eq!(ctl.route_li(), [route].as_slice());
  ctl.apply_cmd(CtlCmd::DelRoute(route))?;
  assert!(ctl.route_li().is_empty());
  assert_eq!((ctl.route_add_cnt, ctl.route_del_cnt), (1, 1));
  OK
}

#[test]
fn sync_addr_li_keeps_one_prefix_per_address() -> Void {
  let addr: Ipv6Addr = "fd00::1".parse()?;
  let narrow = Ipv6Cidr::new(addr, 128)?;
  let wide = Ipv6Cidr::new(addr, 64)?;
  let mut ctl = MemCtl::default();
  // A device holds one prefix per address, so applying the list in order leaves
  // the last spelling; comparing both would flip the prefix on every call.
  ctl.sync_addr_li(&[narrow, wide])?;
  assert_eq!(ctl.addr_li(), &[wide]);
  let ops = ctl.add_cnt + ctl.del_cnt;
  ctl.sync_addr_li(&[narrow, wide])?;
  assert_eq!(ctl.addr_li(), &[wide]);
  assert_eq!(
    ctl.add_cnt + ctl.del_cnt,
    ops,
    "a repeated sync must issue no new edit"
  );
  OK
}

#[test]
fn sync_addr_li_replaces_a_prefix_on_the_same_address() -> Void {
  let addr: Ipv6Addr = "fd00::1".parse()?;
  let wide = Ipv6Cidr::new(addr, 64)?;
  let narrow = Ipv6Cidr::new(addr, 128)?;
  let mut ctl = MemCtl::default();
  ctl.add_addr(wide)?;
  assert_eq!((ctl.add_cnt, ctl.del_cnt), (1, 0));
  // A device holds one prefix per address, so the old one has to go first.
  ctl.sync_addr_li(&[narrow])?;
  assert_eq!(ctl.addr_li(), &[narrow]);
  assert_eq!((ctl.add_cnt, ctl.del_cnt), (2, 1));
  OK
}

#[test]
fn sync_route_li_compares_both_sides_in_the_backend_normal_form() -> Void {
  let dst: Ipv6Cidr = "fd00:7::/64".parse()?;
  let mut ctl = MemCtl {
    norm_to: Some(7),
    ..MemCtl::default()
  };
  ctl.add_route(Ipv6Route::new(dst, None, 7))?;
  let ops = ctl.route_add_cnt + ctl.route_del_cnt;
  // `0` normalizes to the installed metric, so the diff is empty instead of a
  // delete plus an add on every call.
  ctl.sync_route_li(&[Ipv6Route::new(dst, None, 0)])?;
  assert_eq!(ctl.route_add_cnt + ctl.route_del_cnt, ops);
  assert_eq!(ctl.route_li(), &[Ipv6Route::new(dst, None, 7)]);
  OK
}

/// Control sink that records every submitted command.
#[derive(Default)]
struct RecCtl {
  cmd_li: RefCell<Vec<CtlCmd>>,
}

impl CtlSink for RecCtl {
  async fn submit(&self, cmd: CtlCmd) -> Result<()> {
    self.cmd_li.borrow_mut().push(cmd);
    Ok(())
  }
}

/// Virtual network that exercises both the overridden and the default hooks.
struct TestVnet {
  attach_cnt: u32,
  detach_cnt: u32,
  rx_cnt: usize,
  tx_cnt: usize,
}

impl Vnet<TestBatch, RecCtl> for TestVnet {
  fn spec(&self) -> VnetSpec {
    VnetSpec {
      headroom: 96,
      tailroom: 16,
      mtu: 1400,
    }
  }

  async fn on_attach<'a>(&'a mut self, ctl: &'a RecCtl) -> Result<()> {
    self.attach_cnt += 1;
    ctl.add_addr(cidr("fd00::1/128")).await
  }

  async fn on_tun_rx<'a>(&'a mut self, batch: &'a mut TestBatch, _ctl: &'a RecCtl) -> Result<()> {
    self.rx_cnt += batch.len();
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx<'a>(
    &'a mut self,
    batch: &'a mut TestBatch,
    _ctl: &'a RecCtl,
  ) -> Result<usize> {
    let mut pkt = batch.alloc_one(96, 16, 1400)?;
    pkt.push_tail(40);
    self.tx_cnt += 1;
    batch.push(pkt);
    Ok(batch.len())
  }

  async fn on_detach<'a>(&'a mut self, _ctl: &'a RecCtl) -> Result<()> {
    self.detach_cnt += 1;
    Ok(())
  }
}

/// Control sink that accepts every command and does nothing.
struct IdleCtl;

impl CtlSink for IdleCtl {
  async fn submit(&self, _cmd: CtlCmd) -> Result<()> {
    Ok(())
  }
}

/// Virtual network that leaves `spec`, `on_attach` and `on_detach` at their
/// defaults.
struct BareVnet;

impl Vnet<TestBatch, IdleCtl> for BareVnet {
  async fn on_tun_rx<'a>(&'a mut self, _batch: &'a mut TestBatch, _ctl: &'a IdleCtl) -> Result<()> {
    Ok(())
  }

  async fn poll_tun_tx<'a>(
    &'a mut self,
    _batch: &'a mut TestBatch,
    _ctl: &'a IdleCtl,
  ) -> Result<usize> {
    Ok(0)
  }
}

#[test]
fn vnet_lifecycle() -> Void {
  let ctl = RecCtl::default();
  let mut vnet = TestVnet {
    attach_cnt: 0,
    detach_cnt: 0,
    rx_cnt: 0,
    tx_cnt: 0,
  };
  assert_eq!(
    vnet.spec(),
    VnetSpec {
      headroom: 96,
      tailroom: 16,
      mtu: 1400,
    }
  );

  block_on(vnet.on_attach(&ctl))?;
  assert_eq!(vnet.attach_cnt, 1);
  assert_eq!(
    ctl.cmd_li.borrow().as_slice(),
    [CtlCmd::AddAddr(cidr("fd00::1/128"))].as_slice()
  );

  let mut batch = TestBatch::default();
  batch.push(TestPkt::with_cap(96, 16, 1400));
  batch.push(TestPkt::with_cap(96, 16, 1400));
  block_on(vnet.on_tun_rx(&mut batch, &ctl))?;
  assert_eq!(vnet.rx_cnt, 2);
  assert!(batch.is_empty());

  assert_eq!(block_on(vnet.poll_tun_tx(&mut batch, &ctl))?, 1);
  assert_eq!(batch.len(), 1);
  assert_eq!(vnet.tx_cnt, 1);

  block_on(vnet.on_detach(&ctl))?;
  assert_eq!(vnet.detach_cnt, 1);

  // Defaults cover a network that only implements the two packet paths.
  let mut bare = BareVnet;
  assert_eq!(bare.spec(), VnetSpec::default());
  assert_eq!(bare.spec().mtu, 1500);
  block_on(bare.on_attach(&IdleCtl))?;
  block_on(bare.on_detach(&IdleCtl))?;
  OK
}

#[test]
fn ctl_sink_shortcut() -> Void {
  let a = cidr("fd00::a/128");
  let route = Ipv6Route::new(cidr("fd00:2::/48"), None, 5);
  let sink = RecCtl::default();
  block_on(sink.set_mtu(9000))?;
  block_on(sink.add_addr(a))?;
  block_on(sink.del_addr(a))?;
  block_on(sink.sync_addr_li(vec![a]))?;
  block_on(sink.add_route(route))?;
  block_on(sink.del_route(route))?;
  block_on(sink.sync_route_li(vec![route]))?;

  assert_eq!(
    sink.cmd_li.borrow().as_slice(),
    [
      CtlCmd::SetMtu(9000),
      CtlCmd::AddAddr(a),
      CtlCmd::DelAddr(a),
      CtlCmd::SyncAddrList(vec![a]),
      CtlCmd::AddRoute(route),
      CtlCmd::DelRoute(route),
      CtlCmd::SyncRouteList(vec![route]),
    ]
    .as_slice()
  );

  block_on(IdleCtl.submit(CtlCmd::SetMtu(1500)))?;
  OK
}

struct TestQueue {
  idx: u16,
}

impl TunQueue for TestQueue {
  type Batch = TestBatch;

  fn queue_idx(&self) -> u16 {
    self.idx
  }

  async fn recv_batch<'a>(&'a mut self, batch: &'a mut Self::Batch) -> Result<usize> {
    let before = batch.len();
    batch.push(TestPkt::with_cap(128, 32, 1500));
    Ok(batch.len() - before)
  }

  async fn send_batch<'a>(&'a mut self, batch: &'a mut Self::Batch) -> Result<usize> {
    // The device accepts at most half of one turn, so the contract lets the
    // caller keep the unaccepted tail in place.
    let sent = batch.len() / 2;
    batch.drop_front(sent);
    Ok(sent)
  }
}

#[test]
fn queue_roundtrip() -> Void {
  let mut queue = TestQueue { idx: 3 };
  assert_eq!(queue.queue_idx(), 3);

  let mut batch = TestBatch::default();
  assert_eq!(block_on(queue.recv_batch(&mut batch))?, 1);
  assert_eq!(block_on(queue.recv_batch(&mut batch))?, 1);
  assert_eq!(batch.len(), 2);
  assert_eq!(block_on(queue.send_batch(&mut batch))?, 1);
  assert_eq!(batch.len(), 1);
  assert_eq!(block_on(queue.send_batch(&mut batch))?, 0);
  assert_eq!(batch.len(), 1);
  OK
}

#[test]
fn sync_route_li_compares_routes_by_network() {
  let mut ctl = MemCtl::default();
  let spelled = Ipv6Cidr::new("fd00::42".parse().expect("addr"), 64).expect("cidr");
  let route = Ipv6Route::new(spelled, None, 0);
  ctl.add_route(route).expect("first add");
  let edits = ctl.route_add_cnt + ctl.route_del_cnt;
  // The same network spelled with host bits is already installed, so a second
  // reconcile must issue no operation at all.
  ctl.sync_route_li(&[route]).expect("repeated sync");
  assert_eq!(
    ctl.route_add_cnt + ctl.route_del_cnt,
    edits,
    "a repeated sync must not touch the device"
  );
}

#[test]
fn sync_route_li_reinstalls_an_entry_whose_metric_changed() {
  let mut ctl = MemCtl::default();
  let dst = cidr("fd00:1::/48");
  ctl
    .add_route(Ipv6Route::new(dst, None, 0))
    .expect("install");
  let edits = ctl.route_add_cnt + ctl.route_del_cnt;
  ctl
    .sync_route_li(&[Ipv6Route::new(dst, None, 10)])
    .expect("metric change");
  assert_eq!(
    ctl.route_add_cnt + ctl.route_del_cnt,
    edits + 2,
    "a changed metric is one delete plus one add"
  );
  assert_eq!(ctl.route_li(), &[Ipv6Route::new(dst, None, 10)]);
  // Repeating it settles.
  ctl
    .sync_route_li(&[Ipv6Route::new(dst, None, 10)])
    .expect("repeat");
  assert_eq!(ctl.route_add_cnt + ctl.route_del_cnt, edits + 2);
}

#[test]
fn sync_route_li_normalizes_the_installed_side_too() -> Void {
  let dst: Ipv6Cidr = "fd00:8::/64".parse()?;
  let mut ctl = MemCtl {
    norm_to: Some(7),
    store_raw: true,
    ..MemCtl::default()
  };
  // The snapshot holds a raw metric 0, which the backend would report for a
  // route it installed with the kernel default.
  ctl.add_route(Ipv6Route::new(dst, None, 0))?;
  assert_eq!(ctl.route_li()[0].metric, 0);
  let ops = ctl.route_add_cnt + ctl.route_del_cnt;
  ctl.sync_route_li(&[Ipv6Route::new(dst, None, 7)])?;
  assert_eq!(
    ctl.route_add_cnt + ctl.route_del_cnt,
    ops,
    "the installed side must be normalized before comparing"
  );
  OK
}

#[test]
fn sync_route_li_keeps_one_entry_per_destination() {
  let mut ctl = MemCtl::default();
  let dst = cidr("fd00:2::/48");
  ctl
    .sync_route_li(&[Ipv6Route::new(dst, None, 0), Ipv6Route::new(dst, None, 20)])
    .expect("first spelling wins");
  assert_eq!(ctl.route_li(), &[Ipv6Route::new(dst, None, 0)]);
}

#[test]
fn a_route_masks_its_destination_to_the_network() {
  let spelled = Ipv6Cidr::new("fd00::42".parse().expect("addr"), 64).expect("cidr");
  let network = spelled.network();
  let route = Ipv6Route::new(spelled, None, 7).masked();
  assert_eq!(route.dst, network);
  assert_eq!(route.metric, 7, "the rest of the route stays as it was");
  // Masking twice changes nothing, which is what makes a cache of installed
  // routes idempotent.
  assert_eq!(route.masked(), route);
  // An unspecified preferred source means "let the system choose", and Linux
  // stores it as an absent attribute; folding it keeps a sync from rewriting
  // the same route on every turn.
  let unspecified = Ipv6Route::new(network, Some(Ipv6Addr::UNSPECIFIED), 7).masked();
  assert_eq!(unspecified.pref_src, None);
}

#[test]
fn sync_route_li_applies_a_mixed_diff() -> Void {
  let stale = Ipv6Route::new(cidr("fd00:1::/48"), None, 1);
  let keep = Ipv6Route::new(cidr("fd00:2::/48"), None, 2);
  let fresh = Ipv6Route::new(cidr("fd00:3::/48"), None, 3);

  let mut ctl = MemCtl::default();
  ctl.sync_route_li(&[stale, keep])?;
  assert_eq!(ctl.route_li(), [stale, keep].as_slice());
  assert_eq!((ctl.route_add_cnt, ctl.route_del_cnt), (2, 0));

  // One stale entry, one new entry: exactly one edit per side.
  ctl.sync_route_li(&[keep, fresh])?;
  assert_eq!(ctl.route_li(), [keep, fresh].as_slice());
  assert_eq!((ctl.route_add_cnt, ctl.route_del_cnt), (3, 1));
  OK
}

#[test]
fn ctl_cache_keeps_one_shape_per_address_and_sorts() {
  let addr = cidr("2001:db8::1/64");
  let narrow = cidr("2001:db8::1/128");
  let other = cidr("2001:db8:1::1/64");
  let mut cache = CtlCache::new();
  // The second add of an address replaces its prefix instead of joining it.
  cache.record_addr(other);
  cache.record_addr(addr);
  cache.record_addr(narrow);
  assert_eq!(cache.addr_li(), &[narrow, other]);
  assert_eq!(cache.addr(addr.addr()), Some(&narrow));
  // A delete names the address, so every shape of it goes.
  cache.forget_addr(addr.addr());
  assert_eq!(cache.addr_li(), &[other]);
  // A dump is sorted and exact duplicates are dropped.
  cache.replace_addr_li([addr, other, addr]);
  assert_eq!(cache.addr_li(), &[addr, other]);
  // A kernel dump can still hold two prefixes for one address; an exact lookup
  // must find the requested shape even when it is not the first one.
  cache.replace_addr_li([addr, narrow]);
  assert_eq!(cache.addr(addr.addr()), Some(&addr));
  assert!(cache.contains_addr(narrow));
  assert!(!cache.contains_addr(cidr("2001:db8::1/96")));
}

#[test]
fn ctl_cache_keys_routes_by_destination_and_by_metric() {
  let dst_1 = cidr("fd00:1::/48");
  let dst_2 = cidr("fd00:2::/48");
  let src = Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 9);
  let mut cache = CtlCache::new();
  cache.record_route(Ipv6Route::new(dst_1, None, 10));
  // Linux keys a row by destination and metric, so two metrics coexist and a
  // delete of one leaves the other.
  cache.record_route_at(Ipv6Route::new(dst_2, Some(src), 20));
  cache.record_route_at(Ipv6Route::new(dst_2, Some(src), 30));
  assert!(cache.route_at(dst_2, 20).is_some());
  assert!(cache.route_at(dst_2, 30).is_some());
  cache.forget_route_at(dst_2, 20);
  assert!(cache.route_at(dst_2, 20).is_none());
  assert!(cache.route_at(dst_2, 30).is_some());
  // Dropping the address clears the source but keeps the route.
  cache.clear_pref_src(src);
  let neutral = Ipv6Route::new(dst_2, None, 30);
  assert_eq!(
    cache.route_li(),
    &[Ipv6Route::new(dst_1, None, 10), neutral]
  );
  // macOS and Windows name a row by destination alone, so another metric of
  // the same destination replaces it.
  cache.record_route(Ipv6Route::new(dst_2, None, 40));
  assert_eq!(cache.route(dst_2), Some(&Ipv6Route::new(dst_2, None, 40)));
  assert_eq!(cache.route_li().len(), 2);
  cache.forget_route(dst_2);
  assert!(cache.route(dst_2).is_none());
}

#[test]
fn ctl_cache_finds_another_metric_behind_the_first_row() {
  let dst = cidr("fd00:3::/48");
  let mut cache = CtlCache::new();
  // The first row carries the metric the caller is about to retune, so a
  // lookup that only inspected the first destination entry would miss the
  // second row Linux has to delete.
  cache.record_route_at(Ipv6Route::new(dst, None, 10));
  cache.record_route_at(Ipv6Route::new(dst, None, 20));
  assert_eq!(cache.route(dst).map(|route| route.metric), Some(10));
  assert_eq!(
    cache.route_other_metric(dst, 10).map(|route| route.metric),
    Some(20)
  );
  assert_eq!(
    cache.route_other_metric(dst, 20).map(|route| route.metric),
    Some(10)
  );
  // A metric no row carries still selects the first row.
  assert!(cache.route_other_metric(dst, 30).is_some());
  cache.forget_route_at(dst, 20);
  assert!(cache.route_other_metric(dst, 10).is_none());
}

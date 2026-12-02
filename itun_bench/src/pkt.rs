//! Packet-path microbenchmarks: IPv6 parse and filter, layer-4 checksums,
//! GRO coalescing, GSO segmentation and mux routing.

use core::hint::black_box;
use std::net::Ipv6Addr;

use ihash::hash64;
use itun::mux::{MuxClaim, MuxRouter};
use itun_pkt::{
  BATCH_CAP, FilterCfg, GroTable, IPV6_HDR_LEN, PktBatch, PktBuf, PktError, PktPool, fill_l4_csum,
  gso_split, should_keep, tcp6, udp6,
};
use itun_trait::{GsoKind, Ipv6Cidr, NetId, PktMeta, TunBatch, TunPkt};

use crate::base::{Amt, CAL_MAX, Opt, Row, SyncCase, digest_u64, measure, skip_row};

/// Implementation name of every packet-path row.
const IMP: &str = "itun";

/// Scene of the parse and filter case.
const SCENE_PARSE: &str = "ipv6_parse";

/// Scene of the TCP checksum case.
const SCENE_CSUM_TCP: &str = "l4_csum_tcp";

/// Scene of the UDP checksum case.
const SCENE_CSUM_UDP: &str = "l4_csum_udp";

/// Scene of the TCP GRO case.
const SCENE_GRO_TCP: &str = "gro_tcp";

/// Scene of the UDP GRO case.
const SCENE_GRO_UDP: &str = "gro_udp";

/// Scene of the TCP GSO case.
const SCENE_GSO_TCP: &str = "gso_tcp";

/// Scene of the UDP GSO case.
const SCENE_GSO_UDP: &str = "gso_udp";

/// Scene of the mux cache-hit case.
const SCENE_MUX_HIT: &str = "mux_cache_hit";

/// Scene of the mux longest-prefix-miss case.
const SCENE_MUX_MISS: &str = "mux_lpm_miss";

/// Bytes reserved before every benchmark payload.
const HEADROOM: usize = 128;

/// Bytes reserved after every benchmark payload.
const TAILROOM: usize = 32;

/// Payload bytes of one regular benchmark packet.
const PKT_PAYLOAD: usize = 1200;

/// Generated packets of the parse and checksum cases.
const GEN_CNT: usize = 32;

/// Segments in one GRO batch and packets in one mux batch.
const BATCH_PKT_CNT: usize = BATCH_CAP;

/// Payload bytes of one GRO or GSO segment.
const SEG_PAYLOAD: usize = 512;

/// Segments in one GRO batch.
const SEG_CNT: usize = 8;

/// Payload bytes of one GSO super-packet.
const GSO_PAYLOAD: usize = 8192;

/// Segment payload size announced by a GSO super-packet.
const GSO_SIZE: u16 = 1440;

/// Network count of the mux routing table.
const MUX_NET_CNT: usize = 8;

/// Offset of the checksum field inside a TCP header.
const TCP_CSUM_OFF: usize = 16;

/// Offset of the checksum field inside a UDP header.
const UDP_CSUM_OFF: usize = 6;

/// TCP ACK flag.
const TCP_FLAG_ACK: u8 = 0x10;

/// TCP PSH flag.
const TCP_FLAG_PSH: u8 = 0x08;

/// Source address shared by the generated packets.
const SRC: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);

/// Routable destination address shared by the generated packets.
const DST: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2);

/// Link-local destination the default filter drops.
const LINK_LOCAL: Ipv6Addr = Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1);

/// Multicast destination the default filter drops.
const MULTICAST: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1);

/// Fills `batch` with a fresh copy of every template packet.
///
/// Returns `false` when the pool could not hold the whole set; a silent
/// truncation would report the fixed template totals as if every packet had
/// been measured.
fn fill_batch(batch: &mut PktBatch, tmpl_li: &[Vec<u8>]) -> bool {
  batch.clear();
  for msg in tmpl_li {
    let Ok(mut pkt) = batch.alloc_one(HEADROOM, TAILROOM, msg.len()) else {
      return false;
    };
    if !pkt.put_payload(msg) {
      return false;
    }
    batch.push(pkt);
  }
  true
}

/// IPv6 parse plus noise-filter throughput.
struct ParseFilter {
  /// Mixed keep and drop templates.
  pkt_li: Vec<Vec<u8>>,
  /// Bytes of one full template cycle.
  byte_cnt: u64,
}

impl ParseFilter {
  /// Builds a deterministic mix of routable, link-local and multicast packets.
  fn new() -> Self {
    let body = [0x5a_u8; 64];
    let mut pkt_li = Vec::with_capacity(GEN_CNT);
    for idx in 0..GEN_CNT {
      let pkt = match idx % 4 {
        0 => udp6(SRC, DST, 5000, 6000, &body),
        1 => udp6(SRC, LINK_LOCAL, 5000, 6000, &body),
        2 => udp6(SRC, MULTICAST, 5000, 6000, &body),
        _ => tcp6(SRC, DST, 5000, 6000, idx as u32, TCP_FLAG_ACK, &body),
      };
      pkt_li.push(pkt);
    }
    let byte_cnt = pkt_li.iter().map(|pkt| pkt.len() as u64).sum();
    Self { pkt_li, byte_cnt }
  }
}

impl SyncCase for ParseFilter {
  const NAME: &'static str = IMP;

  fn run(&mut self, iter: u64) -> Amt {
    let len = self.pkt_li.len() as u64;
    let mut byte = 0_u64;
    // Wholes passes over the templates, then a remainder: taking an index
    // modulo the template count inside the loop would charge the measurement
    // with an integer division per packet.
    for _ in 0..iter / len {
      for pkt in &self.pkt_li {
        byte += pkt.len() as u64;
        black_box(should_keep(black_box(pkt), FilterCfg::strict()));
      }
    }
    for pkt in &self.pkt_li[..(iter % len) as usize] {
      byte += pkt.len() as u64;
      black_box(should_keep(black_box(pkt), FilterCfg::strict()));
    }
    Amt::new(iter, byte)
  }

  fn digest(&mut self) -> u64 {
    let mut field_li = Vec::with_capacity(self.pkt_li.len() + 2);
    let mut kept = 0_u64;
    for pkt in &self.pkt_li {
      if should_keep(pkt, FilterCfg::strict()) {
        kept += 1;
      }
      field_li.push(pkt.len() as u64);
    }
    field_li.insert(0, kept);
    field_li.insert(1, self.byte_cnt);
    digest_u64(&field_li)
  }
}

/// Layer-4 checksum rewrite throughput over an IPv6 packet.
struct CsumCase {
  /// Packets with a valid checksum that is rewritten on every pass.
  pkt_li: Vec<Vec<u8>>,
  /// Offset of the checksum field inside the transport header.
  csum_off: usize,
}

impl CsumCase {
  /// Builds TCP or UDP templates.
  fn new(proto_udp: bool) -> Self {
    let body = [0x3c_u8; PKT_PAYLOAD];
    let pkt_li = (0..GEN_CNT)
      .map(|idx| {
        if proto_udp {
          udp6(SRC, DST, 5000, 6000, &body)
        } else {
          tcp6(SRC, DST, 5000, 6000, idx as u32, TCP_FLAG_ACK, &body)
        }
      })
      .collect();
    Self {
      pkt_li,
      csum_off: if proto_udp {
        UDP_CSUM_OFF
      } else {
        TCP_CSUM_OFF
      },
    }
  }
}

impl SyncCase for CsumCase {
  const NAME: &'static str = IMP;

  fn run(&mut self, iter: u64) -> Amt {
    let len = self.pkt_li.len() as u64;
    let mut byte = 0_u64;
    for _ in 0..iter / len {
      for pkt in &mut self.pkt_li {
        byte += pkt.len() as u64;
        black_box(fill_l4_csum(black_box(pkt)));
      }
    }
    for pkt in &mut self.pkt_li[..(iter % len) as usize] {
      byte += pkt.len() as u64;
      black_box(fill_l4_csum(black_box(pkt)));
    }
    Amt::new(iter, byte)
  }

  fn digest(&mut self) -> u64 {
    let at = IPV6_HDR_LEN + self.csum_off;
    let mut field_li = Vec::with_capacity(self.pkt_li.len() * 2);
    for pkt in &self.pkt_li {
      field_li.push(pkt.len() as u64);
      field_li.push(u64::from(u16::from_be_bytes([pkt[at], pkt[at + 1]])));
    }
    digest_u64(&field_li)
  }
}

/// Batch-scoped GRO coalescing case.
struct GroCase {
  /// Flow table reused by every timed sample.
  table: GroTable,
  /// Packet batch rebuilt by `prep`.
  batch: PktBatch,
  /// Templates of the segments that form one batch.
  tmpl_li: Vec<Vec<u8>>,
  /// Input packets of one batch.
  in_pkt: u64,
  /// Input bytes of one batch.
  in_byte: u64,
  /// Failure observed on the last run.
  err: Option<String>,
}

impl GroCase {
  /// Builds `SEG_CNT` in-order segments of one TCP or UDP flow.
  fn new(proto_udp: bool) -> Self {
    let pool = PktPool::new();
    let mut tmpl_li = Vec::with_capacity(SEG_CNT);
    for idx in 0..SEG_CNT {
      let body = [idx as u8; SEG_PAYLOAD];
      let flags = if idx + 1 == SEG_CNT {
        TCP_FLAG_ACK | TCP_FLAG_PSH
      } else {
        TCP_FLAG_ACK
      };
      let pkt = if proto_udp {
        udp6(SRC, DST, 5000, 6000, &body)
      } else {
        tcp6(
          SRC,
          DST,
          5000,
          6000,
          1 + (idx * SEG_PAYLOAD) as u32,
          flags,
          &body,
        )
      };
      tmpl_li.push(pkt);
    }
    let in_pkt = tmpl_li.len() as u64;
    let in_byte = tmpl_li.iter().map(|pkt| pkt.len() as u64).sum();
    let mut batch = PktBatch::with_capacity(pool.clone(), SEG_CNT);
    let filled = fill_batch(&mut batch, &tmpl_li);
    Self {
      table: GroTable::new(),
      batch,
      tmpl_li,
      in_pkt,
      in_byte,
      err: (!filled).then(|| String::from("pool cannot hold the segment set")),
    }
  }
}

impl SyncCase for GroCase {
  const NAME: &'static str = IMP;

  fn prep(&mut self) {
    if !fill_batch(&mut self.batch, &self.tmpl_li) {
      self.err = Some(String::from("pool cannot hold the segment set"));
    }
  }

  fn run(&mut self, _iter: u64) -> Amt {
    if self.err.is_some() {
      return Amt::default();
    }
    match self.table.coalesce(&mut self.batch) {
      Ok(_) => Amt::new(self.in_pkt, self.in_byte),
      Err(err) => {
        self.err = Some(format!("{err}"));
        Amt::default()
      }
    }
  }

  fn digest(&mut self) -> u64 {
    self.prep();
    let Ok(merged) = self.table.coalesce(&mut self.batch) else {
      self
        .err
        .get_or_insert_with(|| String::from("digest could not coalesce the batch"));
      return 0;
    };
    let mut buf = Vec::new();
    buf.extend_from_slice(&(merged as u64).to_be_bytes());
    for pkt in self.batch.slice() {
      let payload = pkt.payload();
      buf.extend_from_slice(&(payload.len() as u64).to_be_bytes());
      buf.extend_from_slice(payload);
    }
    hash64(&buf)
  }

  fn failure(&self) -> Option<String> {
    self.err.clone()
  }
}

/// GSO segmentation throughput of one super-packet.
struct GsoCase {
  /// Super-packet handed to `gso_split`.
  pkt: PktBuf,
  /// Batch that receives the segments.
  out: PktBatch,
  /// Segments produced by one split.
  seg_cnt: u64,
  /// Wire bytes produced by one split.
  seg_byte: u64,
  /// Failure observed on the last run.
  err: Option<String>,
}

impl GsoCase {
  /// Builds one TCP or UDP super-packet and measures its initial split.
  fn new(proto_udp: bool) -> crate::Result<Self> {
    let pool = PktPool::new();
    let body = [0x7e_u8; GSO_PAYLOAD];
    let wire = if proto_udp {
      udp6(SRC, DST, 5000, 6000, &body)
    } else {
      tcp6(SRC, DST, 5000, 6000, 1, TCP_FLAG_ACK, &body)
    };
    let meta = PktMeta {
      gso_kind: if proto_udp {
        GsoKind::UdpV6
      } else {
        GsoKind::TcpV6
      },
      gso_size: GSO_SIZE,
      ..PktMeta::default()
    };
    let mut pkt = pool.alloc_one(HEADROOM, TAILROOM, wire.len())?;
    if !pkt.put_payload(&wire) {
      return Err(PktError::BadLen.into());
    }
    pkt.set_meta(meta);
    let mut out = PktBatch::with_capacity(pool, BATCH_CAP);
    let seg_cnt = gso_split(&pkt, &mut out)? as u64;
    let seg_byte = out
      .slice()
      .iter()
      .map(|seg| seg.payload().len() as u64)
      .sum();
    Ok(Self {
      pkt,
      out,
      seg_cnt,
      seg_byte,
      err: None,
    })
  }
}

impl SyncCase for GsoCase {
  const NAME: &'static str = IMP;

  fn run(&mut self, iter: u64) -> Amt {
    for _ in 0..iter {
      self.out.clear();
      match gso_split(black_box(&self.pkt), &mut self.out) {
        Ok(_) => {}
        Err(err) => {
          self.err = Some(format!("{err}"));
          return Amt::default();
        }
      }
    }
    Amt::new(self.seg_cnt * iter, self.seg_byte * iter)
  }

  fn digest(&mut self) -> u64 {
    self.out.clear();
    let Ok(seg_cnt) = gso_split(&self.pkt, &mut self.out) else {
      self
        .err
        .get_or_insert_with(|| String::from("digest could not split the super-packet"));
      return 0;
    };
    let mut buf = Vec::new();
    buf.extend_from_slice(&(seg_cnt as u64).to_be_bytes());
    for seg in self.out.slice() {
      let payload = seg.payload();
      buf.extend_from_slice(&(payload.len() as u64).to_be_bytes());
      buf.extend_from_slice(payload);
    }
    hash64(&buf)
  }

  fn failure(&self) -> Option<String> {
    self.err.clone()
  }
}

/// Mux routing case over one batch of distinct flows.
struct MuxCase {
  /// Router under test.
  router: MuxRouter,
  /// Packet batch rebuilt by `prep`.
  batch: PktBatch,
  /// Templates of the batch packets.
  tmpl_li: Vec<Vec<u8>>,
  /// Claim replayed to clear the flow cache.
  claim: MuxClaim,
  /// Whether the flow cache must be primed before each timed sample.
  hit: bool,
  /// Whether the cache was already primed.
  primed: bool,
  /// Failure latched by the builder or a short batch.
  err: Option<String>,
}

impl MuxCase {
  /// Installs `MUX_NET_CNT` disjoint prefixes and builds one batch.
  fn new(hit: bool) -> crate::Result<Self> {
    let pool = PktPool::new();
    let mut router = MuxRouter::new();
    // One claim covers net 1; `prep` replays exactly that one to flush the
    // flow cache for the miss case.
    let mut replay = MuxClaim::default();
    for idx in 0..MUX_NET_CNT {
      let net = NetId((idx + 1) as u32);
      let prefix = Ipv6Addr::new(0xfd00, 0, (idx + 1) as u16, 0, 0, 0, 0, 1);
      let cidr = Ipv6Cidr::new(prefix, 64)?;
      let mut claim = MuxClaim::default();
      claim.addr_li.push(cidr);
      router.upsert(net, &claim);
      if idx == 0 {
        replay = claim;
      }
    }
    let mut tmpl_li = Vec::with_capacity(BATCH_PKT_CNT);
    let body = [0x24_u8; 64];
    for idx in 0..BATCH_PKT_CNT {
      let net_idx = idx % MUX_NET_CNT;
      let src = Ipv6Addr::new(0xfd00, 0, (net_idx + 1) as u16, 0, 0, 0, 0, 2);
      let dst = Ipv6Addr::new(0xfd00, 0, (net_idx + 1) as u16, 0, 0, 0, 0, idx as u16);
      tmpl_li.push(udp6(src, dst, 5000, 6000, &body));
    }
    let batch = PktBatch::with_capacity(pool, BATCH_PKT_CNT);
    let mut case = Self {
      router,
      batch,
      tmpl_li,
      claim: replay,
      hit,
      primed: false,
      err: None,
    };
    case.prep();
    Ok(case)
  }

  /// Populates the flow cache once with the current batch.
  fn prime(&mut self) {
    if self.primed {
      return;
    }
    // A short fill would silently under-report, so it is latched as a failure
    // and the row becomes a skip.
    if !fill_batch(&mut self.batch, &self.tmpl_li) {
      self.err = Some(String::from("pool cannot hold the mux template set"));
    }
    self.router.dispatch_rx(&mut self.batch, &mut |_, _| {});
    self.primed = true;
  }
}

impl SyncCase for MuxCase {
  const NAME: &'static str = IMP;

  fn prep(&mut self) {
    if self.hit {
      self.prime();
    } else {
      // `MuxRouter::upsert` keeps the cache when the prefix list is unchanged,
      // so only a remove + upsert pair rebuilds the route table and clears the
      // pinned flows, sending every packet down the longest-prefix path.
      self.router.remove(NetId(1));
      self.router.upsert(NetId(1), &self.claim);
    }
    if !fill_batch(&mut self.batch, &self.tmpl_li) {
      self.err = Some(String::from("pool cannot hold the mux template set"));
    }
  }

  fn run(&mut self, _iter: u64) -> Amt {
    if self.err.is_some() {
      return Amt::default();
    }
    let mut accepted = 0_u64;
    let mut byte = 0_u64;
    self.router.dispatch_rx(&mut self.batch, &mut |_, pkt| {
      accepted += 1;
      byte += pkt.payload().len() as u64;
    });
    // Report what actually moved rather than the template totals, so a short
    // batch can never inflate the throughput. A batch that routed fewer
    // packets than it holds means the table lost an owner, which has to reach
    // the report as a skip instead of a silently small measurement.
    if accepted as usize != self.tmpl_li.len() {
      self.err = Some(format!(
        "routed {accepted} of {} packets",
        self.tmpl_li.len()
      ));
      return Amt::default();
    }
    Amt::new(accepted, byte)
  }

  fn failure(&self) -> Option<String> {
    self.err.clone()
  }

  fn digest(&mut self) -> u64 {
    self.prep();
    let mut net_li = Vec::with_capacity(self.tmpl_li.len());
    self
      .router
      .dispatch_rx(&mut self.batch, &mut |net, _| net_li.push(u64::from(net.0)));
    digest_u64(&net_li)
  }
}

/// Runs the packet-path suite.
pub(crate) fn suite(opt: &Opt) -> Vec<Row> {
  let mut row_li = Vec::new();
  if opt.keep(SCENE_PARSE, IMP) {
    row_li.push(measure(
      SCENE_PARSE,
      &mut ParseFilter::new(),
      opt,
      CAL_MAX,
      "pkt",
    ));
  }
  if opt.keep(SCENE_CSUM_TCP, IMP) {
    row_li.push(measure(
      SCENE_CSUM_TCP,
      &mut CsumCase::new(false),
      opt,
      CAL_MAX,
      "pkt",
    ));
  }
  if opt.keep(SCENE_CSUM_UDP, IMP) {
    row_li.push(measure(
      SCENE_CSUM_UDP,
      &mut CsumCase::new(true),
      opt,
      CAL_MAX,
      "pkt",
    ));
  }
  if opt.keep(SCENE_GRO_TCP, IMP) {
    row_li.push(measure(
      SCENE_GRO_TCP,
      &mut GroCase::new(false),
      opt,
      1,
      "batch",
    ));
  }
  if opt.keep(SCENE_GRO_UDP, IMP) {
    row_li.push(measure(
      SCENE_GRO_UDP,
      &mut GroCase::new(true),
      opt,
      1,
      "batch",
    ));
  }
  for (scene, proto_udp) in [(SCENE_GSO_TCP, false), (SCENE_GSO_UDP, true)] {
    if !opt.keep(scene, IMP) {
      continue;
    }
    match GsoCase::new(proto_udp) {
      Ok(mut case) => row_li.push(measure(scene, &mut case, opt, CAL_MAX, "split")),
      Err(err) => row_li.push(skip_row(scene, IMP, "split", format!("{err}"))),
    }
  }
  for (scene, hit) in [(SCENE_MUX_HIT, true), (SCENE_MUX_MISS, false)] {
    if !opt.keep(scene, IMP) {
      continue;
    }
    match MuxCase::new(hit) {
      Ok(mut case) => row_li.push(measure(scene, &mut case, opt, 1, "batch")),
      Err(err) => row_li.push(skip_row(scene, IMP, "batch", format!("{err}"))),
    }
  }
  row_li
}

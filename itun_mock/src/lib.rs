#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(unreachable_pub)]
//! Deterministic in-memory virtual NIC pair.
//!
//! [`MockTunPair`] creates two connected endpoints without a kernel driver,
//! administrator privilege or any cross-core primitive, so the full receive and
//! transmit path can run in a unit test and under Miri. Each endpoint exposes a
//! [`MockTunCtl`] for the control plane and one [`MockTunQueue`] per configured
//! queue.
//!
//! A packet written to one endpoint is filtered, checked against the sender's
//! MTU and dispatched by its IPv6 flow hash to a queue of the other endpoint,
//! which mirrors the RSS behaviour of a real multi-queue TUN device. The queue
//! hands the pooled block to the receiver unchanged, so the round trip moves
//! one pointer per hop instead of copying bytes; a block always returns to the
//! arena it came from when its last owner drops it.
//!
//! Every queue of one endpoint is `Rc<RefCell<..>>`-based and `!Send`: the pair
//! belongs to a single thread, exactly like the runtime it replaces.

mod error;

use std::{
  cell::{Cell, RefCell},
  collections::VecDeque,
  rc::Rc,
};

pub use error::{Error, Result};
use hio::sync::Notify;
use itun_pkt::{FilterCfg, Ipv6View, PktBatch, PktBuf};
use itun_trait::{
  CtlCache, Ipv6Cidr, Ipv6Route, MIN_MTU, Result as TunResult, TunBatch, TunCfg, TunCtl, TunError,
  TunPkt, TunQueue,
};

/// Packets one receive queue holds before the peer's `send_batch` reports
/// backpressure.
pub const QUEUE_CAP: usize = 64;

/// Bytes of the Linux `virtio_net_hdr` a `vnet_hdr` configuration reserves.
const MOCK_VIRTIO_HDR_LEN: usize = 10;

/// Descriptor count Linux refuses above, mirrored so the mock stays stricter
/// than every backend it stands in for.
const MOCK_MAX_QUEUE_CNT: u16 = 256;

/// Width of the per-send wake bitmask, and therefore the largest queue count
/// the bitmask fast path serves.
const WAKE_MASK_BITS: usize = 64;

/// Interface index reported by the first endpoint.
const IF_IDX_A: u32 = 1;

/// Interface index reported by the second endpoint.
const IF_IDX_B: u32 = 2;

/// A connected pair of in-memory endpoints.
///
/// Both sides share one configuration: the same MTU and filter, but each side
/// owns its control plane, so addresses, routes and a later
/// [`TunCtl::set_mtu`] stay local to the endpoint that received them. Unlike a
/// real device, a delivered packet keeps the geometry the sender allocated
/// instead of being re-based into the receiver's pool.
pub struct MockTunPair {
  /// First endpoint, typically the one a virtual network drives.
  pub side_a: MockSide,
  /// Second endpoint, typically the one a test injects packets from.
  pub side_b: MockSide,
}

/// One endpoint of a [`MockTunPair`].
pub struct MockSide {
  /// Control plane of this endpoint.
  pub ctl: MockTunCtl,
  /// Receive queues, indexed by [`TunQueue::queue_idx`].
  pub queue_li: Vec<MockTunQueue>,
}

impl MockTunPair {
  /// Builds a pair from `cfg`.
  ///
  /// `cfg.queue_cnt` queues are created on each side; a packet sent on one side
  /// is hashed into one queue of the other side.
  ///
  /// # Errors
  ///
  /// Returns [`Error::Tun`] when `cfg` fails [`TunCfg::validate`].
  pub fn new(cfg: &TunCfg) -> Result<Self> {
    cfg.validate()?;
    // The real backends refuse a geometry that cannot fit one pool block, so the
    // mock refuses it too: a case that passes here must also pass on a device.
    if !itun_pkt::cfg_fits_block(cfg.headroom, cfg.tailroom, cfg.mtu) {
      return Err(TunError::NoSpace.into());
    }
    // Linux frames a ten-byte virtio header in the headroom when the
    // configuration asks for offloads; a smaller reservation is refused there.
    if cfg.vnet_hdr && usize::from(cfg.headroom) < MOCK_VIRTIO_HDR_LEN {
      return Err(TunError::NoSpace.into());
    }
    // Linux caps the descriptor count; the mock mirrors the same bound so a
    // configuration accepted here is accepted on the strictest backend.
    if cfg.queue_cnt > MOCK_MAX_QUEUE_CNT {
      return Err(TunError::InvalidQueueCnt(cfg.queue_cnt).into());
    }
    let filter = FilterCfg {
      drop_link_local: cfg.drop_link_local,
      drop_multicast: cfg.drop_multicast,
    };
    let meta_a = Rc::new(SideMeta::new(cfg, filter));
    let meta_b = Rc::new(SideMeta::new(cfg, filter));
    let inbox_a = new_inbox_li(cfg.queue_cnt);
    let inbox_b = new_inbox_li(cfg.queue_cnt);
    let peer_a = Rc::new(Peer {
      inbox_li: inbox_b.clone(),
    });
    let peer_b = Rc::new(Peer {
      inbox_li: inbox_a.clone(),
    });
    // An unnamed pair gets two distinct names; a configured name is shared
    // because both endpoints describe the same virtual link.
    let (name_a, name_b) = if cfg.name.is_empty() {
      (String::from("mock0"), String::from("mock1"))
    } else {
      (cfg.name.clone(), cfg.name.clone())
    };
    Ok(Self {
      side_a: MockSide {
        ctl: MockTunCtl::new(name_a, IF_IDX_A, Rc::clone(&meta_a)),
        queue_li: build_queue_li(&inbox_a, &meta_a, &peer_a),
      },
      side_b: MockSide {
        ctl: MockTunCtl::new(name_b, IF_IDX_B, Rc::clone(&meta_b)),
        queue_li: build_queue_li(&inbox_b, &meta_b, &peer_b),
      },
    })
  }
}

/// Mutable state shared by an endpoint's control handle and its queues.
struct SideMeta {
  /// Interface MTU, read on every send and receive.
  mtu: Cell<u32>,
  /// MTU the device was opened with, which `set_mtu` cannot exceed.
  max_mtu: u32,
  /// Noise filter applied at both boundaries.
  filter: Cell<FilterCfg>,
}

impl SideMeta {
  /// Builds the shared state from a validated configuration.
  fn new(cfg: &TunCfg, filter: FilterCfg) -> Self {
    Self {
      mtu: Cell::new(cfg.mtu),
      max_mtu: cfg.mtu,
      filter: Cell::new(filter),
    }
  }
}

/// Receive side of one endpoint: one bounded inbox per queue.
struct Peer {
  /// Inboxes of the endpoint that receives what this endpoint sends.
  inbox_li: Vec<Rc<Inbox>>,
}

/// Bounded packet ring between two endpoints.
struct Inbox {
  /// Packets in arrival order.
  pkt_li: RefCell<VecDeque<PktBuf>>,
  /// Wakes the queue task blocked in `recv_batch`.
  notify: Notify,
}

impl Inbox {
  /// Builds an empty inbox with room for [`QUEUE_CAP`] packets.
  fn new() -> Self {
    Self {
      pkt_li: RefCell::new(VecDeque::with_capacity(QUEUE_CAP)),
      notify: Notify::new(),
    }
  }

  /// Number of packets waiting.
  fn len(&self) -> usize {
    self.pkt_li.borrow().len()
  }

  /// Whether the inbox already holds [`QUEUE_CAP`] packets.
  fn is_full(&self) -> bool {
    self.len() >= QUEUE_CAP
  }

  /// Whether no packet is waiting.
  fn is_empty(&self) -> bool {
    self.pkt_li.borrow().is_empty()
  }

  /// Appends one packet without notifying the receiver yet.
  fn push_silent(&self, pkt: PktBuf) {
    self.pkt_li.borrow_mut().push_back(pkt);
  }

  /// Wakes the queue task blocked in `recv_batch`.
  fn wake(&self) {
    self.notify.notify_one();
  }

  /// Removes the oldest packet.
  fn pop(&self) -> Option<PktBuf> {
    self.pkt_li.borrow_mut().pop_front()
  }
}

/// Creates one inbox per queue.
fn new_inbox_li(queue_cnt: u16) -> Vec<Rc<Inbox>> {
  (0..queue_cnt).map(|_| Rc::new(Inbox::new())).collect()
}

/// Builds the queues of one endpoint around its inboxes.
fn build_queue_li(
  inbox_li: &[Rc<Inbox>],
  meta: &Rc<SideMeta>,
  peer: &Rc<Peer>,
) -> Vec<MockTunQueue> {
  inbox_li
    .iter()
    .enumerate()
    .map(|(idx, inbox)| {
      // `queue_cnt` is a `u16`, so the largest index fits a `u16` as well.
      MockTunQueue::new(
        idx as u16,
        Rc::clone(meta),
        Rc::clone(inbox),
        Rc::clone(peer),
      )
    })
    .collect()
}

/// One simulated receive and send queue.
///
/// The queue receives from its own inbox, which the peer side fills, and sends
/// into the inbox of the peer side. Both directions apply the owning endpoint's
/// filter and MTU, so dynamic control-plane changes take effect on the next
/// packet. A send reports every packet it consumed, including the noise and
/// oversized packets it dropped, because the caller must not retry them.
pub struct MockTunQueue {
  /// Index among the endpoint queues.
  queue_idx: u16,
  /// MTU and filter of the owning endpoint.
  meta: Rc<SideMeta>,
  /// Packets sent by the peer and waiting for `recv_batch`.
  inbox: Rc<Inbox>,
  /// Queues of the peer endpoint.
  peer: Rc<Peer>,
}

impl MockTunQueue {
  /// Wires one queue to its endpoint state and the peer endpoint.
  fn new(queue_idx: u16, meta: Rc<SideMeta>, inbox: Rc<Inbox>, peer: Rc<Peer>) -> Self {
    Self {
      queue_idx,
      meta,
      inbox,
      peer,
    }
  }

  /// Number of packets waiting for this queue.
  ///
  /// A test uses this to pick a non-empty queue before awaiting
  /// [`TunQueue::recv_batch`], which parks while the inbox is empty.
  pub fn rx_len(&self) -> usize {
    self.inbox.len()
  }
}

impl TunQueue for MockTunQueue {
  type Batch = PktBatch;

  fn queue_idx(&self) -> u16 {
    self.queue_idx
  }

  async fn recv_batch(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    while self.inbox.is_empty() {
      self.inbox.notify.notified().await;
    }
    let filter = self.meta.filter.get();
    let mtu = self.meta.mtu.get() as usize;
    let mut got = 0;
    while let Some(mut pkt) = self.inbox.pop() {
      // The pooled block keeps its home arena through the handoff, so the
      // receiver moves one pointer instead of copying payload bytes.
      let Some(hash) = accept_flow(pkt.payload(), filter, mtu) else {
        continue;
      };
      let mut meta = pkt.meta();
      meta.flow_hash = hash;
      pkt.set_meta(meta);
      batch.push(pkt);
      got += 1;
    }
    Ok(got)
  }

  async fn send_batch(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    if batch.is_empty() {
      return Ok(0);
    }
    let filter = self.meta.filter.get();
    let mtu = self.meta.mtu.get() as usize;
    let inbox_li = &self.peer.inbox_li;
    let queue_cnt = inbox_li.len();
    let mut total_consumed = 0_usize;
    let mut woke_mask = 0_u64;
    let mut woke_li: Vec<bool> = if queue_cnt > WAKE_MASK_BITS {
      vec![false; queue_cnt]
    } else {
      Vec::new()
    };

    while !batch.is_empty() {
      let chunk_len = batch.len().min(QUEUE_CAP);
      let mut route_li: [Option<(usize, u32)>; QUEUE_CAP] = [None; QUEUE_CAP];
      let mut pending_cnt_li = [0_usize; WAKE_MASK_BITS];
      let mut consumed = 0_usize;

      for (idx, pkt) in batch.slice()[..chunk_len].iter().enumerate() {
        let Some(hash) = accept_flow(pkt.payload(), filter, mtu) else {
          consumed += 1;
          continue;
        };
        let target = hash as usize % queue_cnt;
        let pending = if queue_cnt <= WAKE_MASK_BITS {
          pending_cnt_li[target]
        } else {
          route_li[..idx]
            .iter()
            .filter(|item| matches!(item, Some((t, _)) if *t == target))
            .count()
        };
        if inbox_li[target].len() + pending >= QUEUE_CAP {
          break;
        }
        if queue_cnt <= WAKE_MASK_BITS {
          pending_cnt_li[target] += 1;
        }
        route_li[idx] = Some((target, hash));
        consumed += 1;
      }
      if consumed == 0 {
        break;
      }
      for (mut pkt, route) in batch
        .drain_prefix(consumed)
        .zip(route_li[..consumed].iter())
      {
        let Some((target, hash)) = *route else {
          continue;
        };
        let inbox = &inbox_li[target];
        // The routing loop only accepts a packet when the inbox still has
        // room for it and the packets routed ahead of it in this chunk.
        debug_assert!(!inbox.is_full());
        let mut meta = pkt.meta();
        meta.flow_hash = hash;
        pkt.set_meta(meta);
        inbox.push_silent(pkt);
        if queue_cnt <= WAKE_MASK_BITS {
          woke_mask |= 1_u64 << target;
        } else {
          woke_li[target] = true;
        }
      }
      total_consumed += consumed;
      if consumed < chunk_len {
        break;
      }
    }

    if queue_cnt <= WAKE_MASK_BITS {
      let mut mask = woke_mask;
      while mask != 0 {
        let idx = mask.trailing_zeros() as usize;
        inbox_li[idx].wake();
        mask &= mask - 1;
      }
    } else {
      for (idx, woke) in woke_li.into_iter().enumerate() {
        if woke {
          inbox_li[idx].wake();
        }
      }
    }
    Ok(total_consumed)
  }
}

/// Flow hash of a packet the device would accept, or `None` when it is noise or
/// larger than the MTU.
fn accept_flow(pkt: &[u8], filter: FilterCfg, mtu: usize) -> Option<u32> {
  if pkt.len() > mtu {
    return None;
  }
  let view = Ipv6View::parse(pkt)?;
  view.should_keep(filter).then(|| view.flow_hash())
}

/// Synchronous control handle of one mock endpoint.
///
/// The address and route tables live only here, so a test can drive the same
/// [`CtlCmd`](itun_trait::CtlCmd) sequence it would send to a real device. Adds
/// and removes are idempotent, which lets [`TunCtl::sync_addr_li`] and
/// [`TunCtl::sync_route_li`] converge without special cases.
pub struct MockTunCtl {
  /// Interface name.
  name: String,
  /// Interface index.
  if_idx: u32,
  /// MTU and filter shared with the endpoint queues.
  meta: Rc<SideMeta>,
  /// Address and route snapshots of this endpoint.
  cache: CtlCache,
}

impl MockTunCtl {
  /// Builds the control handle of one endpoint.
  fn new(name: String, if_idx: u32, meta: Rc<SideMeta>) -> Self {
    Self {
      name,
      if_idx,
      meta,
      cache: CtlCache::new(),
    }
  }
}

impl TunCtl for MockTunCtl {
  fn name(&self) -> &str {
    &self.name
  }

  fn if_idx(&self) -> u32 {
    self.if_idx
  }

  fn mtu(&self) -> u32 {
    self.meta.mtu.get()
  }

  /// Mirrors Linux's kernel default: metric 0 means `IP6_RT_PRIO_USER`, not a
  /// literal zero. The double follows the strictest backend so a claim that
  /// compares equal here also compares equal on Linux; macOS and Windows keep
  /// the literal value, which is why cross-backend tests use their own double.
  fn norm_route(&self, route: Ipv6Route) -> Ipv6Route {
    let route = route.masked();
    match route.metric {
      0 => Ipv6Route::new(route.dst, route.pref_src, 1024),
      _ => route,
    }
  }

  fn set_mtu(&mut self, mtu: u32) -> TunResult<()> {
    if mtu < MIN_MTU {
      return Err(TunError::InvalidMtu(mtu));
    }
    // The receive window was sized at open time, exactly like a real device, so
    // a larger MTU is refused here too. macOS computes its bound from the block
    // class and can allow a little more; Linux and Windows refuse above the
    // opening MTU, and the double follows the stricter pair.
    if mtu > self.meta.max_mtu {
      return Err(TunError::NoSpace);
    }
    self.meta.mtu.set(mtu);
    Ok(())
  }

  fn add_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    // Every real backend refuses a link-local claim because the kernel owns
    // that address and never lists it, so the double refuses it as well.
    if !cidr.is_claimable() {
      return Err(TunError::NotSupported);
    }
    // The kernel keeps one shape per address and replaces the prefix of a live
    // one, so the double does the same.
    self.cache.record_addr(cidr);
    Ok(())
  }

  fn del_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    if !cidr.is_claimable() {
      return Err(TunError::NotSupported);
    }
    // A delete names the address alone, like the kernel calls every backend
    // uses, so every shape of it leaves the list.
    let addr = cidr.addr();
    self.cache.forget_addr(addr);
    // A route that preferred the address loses the source on Linux and macOS, so
    // the double does the same; the caller re-issues the route to restore it.
    self.cache.clear_pref_src(addr);
    Ok(())
  }

  fn addr_li(&self) -> &[Ipv6Cidr] {
    self.cache.addr_li()
  }

  fn add_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    // Stored in `norm_route` form, like every real backend caches it, so a
    // test cannot pass here on a shape a device would reject or fail to match;
    // in particular metric 0 becomes the Linux kernel default here.
    let route = self.norm_route(route);
    // Linux and Windows replace their row only when the metric differs; macOS
    // keeps whatever it holds, so a metric change there is a no-op. The double
    // follows the Linux/Windows pair, and a case that needs the row rewritten on
    // every platform goes through `sync_route_li` (one delete plus one add).
    if self
      .cache
      .route(route.dst)
      .is_none_or(|have| have.metric != route.metric)
    {
      self.cache.record_route(route);
    }
    Ok(())
  }

  fn del_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    // A delete names the destination, like the macOS and Windows calls, so a
    // spelling with host bits or another metric still removes the entry. Linux
    // keys the row by destination and metric and only deletes a row its
    // snapshot holds; the claim table's device double models that stricter
    // shape.
    let route = self.norm_route(route);
    self.cache.forget_route(route.dst);
    Ok(())
  }

  fn route_li(&self) -> &[Ipv6Route] {
    self.cache.route_li()
  }
}

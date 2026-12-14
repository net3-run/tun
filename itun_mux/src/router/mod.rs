//! Zero-lock bidirectional packet router for a shared IPv6 NIC.
//!
//! [`MuxRouter`] groups claimed prefixes into per-prefix-length hash buckets
//! checked from longest to shortest, plus a per-network table used when a flow's
//! source prefix differs from its destination prefix. The receive path pins
//! validated flows in a 4-way set-associative [`FlowCache`] with `O(1)` lookup,
//! bounded eviction and `O(1)` generation invalidation; both paths drain
//! batches directly without an intermediate staging buffer.

mod flow;

use std::time::Instant;

pub use flow::{FLOW_CACHE_LIMIT, FLOW_TTL_SEC, FlowCache};
use hio::time::try_now_ns;
use ihash::{HashMap, HashMapExt};
use itun_pkt::{FlowKey, Ipv6View, PktBatch, PktBuf};
use itun_trait::{Ipv6Cidr, NetId, TunBatch, TunPkt};

use crate::MuxClaim;

/// Monotonic coarse-second clock keeping one consistent epoch per [`MuxRouter`].
#[derive(Clone, Copy)]
enum RouterClock {
  /// Not yet sampled; adopts the executor clock inside `hio` or `Instant` outside.
  Init,
  /// Bound to the active `hio` executor clock, tracking the last second read.
  Exec(u64),
  /// Bound to `std::time::Instant` with an initial second offset so sync/thread transitions never go backward.
  Sync { base: u64, epoch: Instant },
}

impl RouterClock {
  #[inline]
  fn now_sec(&mut self) -> u64 {
    const NS_PER_SEC: u64 = 1_000_000_000;
    match *self {
      Self::Init => match try_now_ns() {
        Ok(ns) => {
          let sec = ns / NS_PER_SEC;
          *self = Self::Exec(sec);
          sec
        }
        Err(_) => {
          *self = Self::Sync {
            base: 0,
            epoch: Instant::now(),
          };
          0
        }
      },
      Self::Exec(prev) => match try_now_ns() {
        Ok(ns) => {
          let sec = (ns / NS_PER_SEC).max(prev);
          *self = Self::Exec(sec);
          sec
        }
        Err(_) => {
          *self = Self::Sync {
            base: prev,
            epoch: Instant::now(),
          };
          prev
        }
      },
      Self::Sync { base, epoch } => base.saturating_add(epoch.elapsed().as_secs()),
    }
  }
}

/// One claimed prefix prepared for bitwise matching.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Prefix {
  /// Network bits.
  net: u128,
  /// Leading `prefix_len` bits set.
  mask: u128,
  /// Prefix length in bits, kept for bucket grouping.
  prefix_len: u8,
}

impl Prefix {
  /// Masks `cidr` down to the fields a lookup needs.
  fn of(cidr: &Ipv6Cidr) -> Self {
    Self {
      net: cidr.net_u128(),
      mask: cidr.mask_u128(),
      prefix_len: cidr.prefix(),
    }
  }

  /// Whether `ip` falls inside this prefix.
  #[inline]
  fn contains(self, ip: u128) -> bool {
    ip & self.mask == self.net
  }
}

/// All claimed prefixes of one length, queried in `O(1)` by masked address.
struct LenBucket {
  /// Leading `prefix_len` bits set.
  mask: u128,
  /// Masked network bits -> owning virtual network.
  net_map: HashMap<u128, NetId>,
  /// Prefix length in bits (`0..=128`).
  prefix_len: u8,
}

/// Per-core packet router between one NIC and several virtual networks.
pub struct MuxRouter {
  /// Prefixes owned by each network, used to validate source and destination.
  prefix_map: HashMap<NetId, Vec<Prefix>>,
  /// Length buckets ordered from longest to shortest prefix length.
  bucket_li: Vec<LenBucket>,
  /// Recently resolved flows.
  flow_cache: FlowCache,
  /// Monotonic second clock for flow cache expiration.
  clock: RouterClock,
}

impl Default for MuxRouter {
  fn default() -> Self {
    Self::new()
  }
}

impl MuxRouter {
  /// Creates a router with no network attached.
  pub fn new() -> Self {
    Self {
      prefix_map: HashMap::new(),
      bucket_li: Vec::new(),
      flow_cache: FlowCache::new(),
      clock: RouterClock::Init,
    }
  }

  /// Installs or replaces the destinations owned by `net`.
  ///
  /// The caller must keep the prefixes of all networks pairwise disjoint, as
  /// [`crate::ClaimTable`] guarantees; two networks sharing one prefix make
  /// the routing decision for it unspecified. Changing a claim invalidates
  /// every pinned flow, because a cached network might no longer own the
  /// destination that pinned it. A claim whose prefix list is unchanged, such
  /// as an MTU-only control-plane delta, keeps the cache intact. The prefix
  /// list is normalized in place, so caller-side order or duplicates never
  /// count as a change.
  pub fn upsert(&mut self, net: NetId, claim: &MuxClaim) {
    let mut prefix_li: Vec<Prefix> = claim.dst_li().map(Prefix::of).collect();
    prefix_li.sort_unstable();
    prefix_li.dedup();
    let next = if prefix_li.is_empty() {
      None
    } else {
      Some(prefix_li)
    };
    if self.prefix_map.get(&net) == next.as_ref() {
      return;
    }
    match next {
      None => {
        self.prefix_map.remove(&net);
      }
      Some(prefix_li) => {
        self.prefix_map.insert(net, prefix_li);
      }
    }
    self.rebuild_bucket_li();
    self.flow_cache.clear();
  }

  /// Detaches `net` and forgets the flows pinned to it.
  pub fn remove(&mut self, net: NetId) {
    if self.prefix_map.remove(&net).is_some() {
      self.rebuild_bucket_li();
      self.flow_cache.clear();
    }
  }

  /// Number of flows currently pinned; exposed so a caller can observe churn.
  pub fn flow_len(&self) -> usize {
    self.flow_cache.len()
  }

  /// Routes every received packet to the network that owns its destination.
  ///
  /// A packet is dropped when it is not IPv6, when no prefix matches its
  /// destination, or when its source lies outside the matched network. Accepted
  /// packets get `PktMeta::net_id` set and reach `out` in their original
  /// order.
  pub fn dispatch_rx(&mut self, rx: &mut PktBatch, out: &mut impl FnMut(NetId, PktBuf)) {
    let now_sec = self.clock.now_sec();
    for mut pkt in rx.drain() {
      let Some((src, dst)) = ip_pair(pkt.payload()) else {
        continue;
      };
      let key = FlowKey::new(src, dst);
      // Cache entries are validated at insertion and cleared on any claim edit,
      // so a hit proves both destination and source belong to the returned net.
      let net = if let Some(net) = self.flow_cache.touch(key, now_sec) {
        net
      } else {
        let Some((net, matched_net, matched_mask)) = self.route_net(dst) else {
          continue;
        };
        if (src & matched_mask) != matched_net && !self.owns(net, src) {
          continue;
        }
        self.flow_cache.insert(key, net, now_sec);
        net
      };
      let mut meta = pkt.meta();
      meta.net_id = net;
      pkt.set_meta(meta);
      out(net, pkt);
    }
  }

  /// Merges the transmit packets `net` may send into `nic_out`.
  ///
  /// A packet survives only when its destination belongs to `net`; anything
  /// else, including every packet of an unknown network, is dropped. Accepted
  /// packets get `PktMeta::net_id` set and keep their original order.
  ///
  /// Only the destination is checked, unlike [`MuxRouter::dispatch_rx`] which
  /// also requires the source to belong to the same network: a virtual network
  /// is in-process code that already holds the device handle, so a spoofed source
  /// is not a boundary this layer can defend, and checking it would also reject
  /// the link-local sources a network legitimately originates.
  pub fn collect_tx(&self, net: NetId, tx: &mut PktBatch, nic_out: &mut PktBatch) {
    for mut pkt in tx.drain() {
      let Some((_, dst)) = ip_pair(pkt.payload()) else {
        continue;
      };
      // One hash probe per claimed prefix length mirrors the receive path
      // cost instead of scanning the network's whole prefix list per packet.
      if !self
        .bucket_li
        .iter()
        .any(|bucket| bucket.net_map.get(&(dst & bucket.mask)) == Some(&net))
      {
        continue;
      }
      let mut meta = pkt.meta();
      meta.net_id = net;
      pkt.set_meta(meta);
      nic_out.push(pkt);
    }
  }

  /// Rebuilds the length-stratified lookup buckets from per-network prefixes.
  fn rebuild_bucket_li(&mut self) {
    self.bucket_li.clear();
    let mut flat_li: Vec<(Prefix, NetId)> = self
      .prefix_map
      .iter()
      .flat_map(|(net_id, prefix_li)| prefix_li.iter().map(|prefix| (*prefix, *net_id)))
      .collect();
    flat_li.sort_unstable_by(|left, right| {
      right
        .0
        .prefix_len
        .cmp(&left.0.prefix_len)
        .then_with(|| left.1.cmp(&right.1))
        .then_with(|| left.0.net.cmp(&right.0.net))
    });
    for (prefix, net_id) in flat_li {
      let push_new = self
        .bucket_li
        .last()
        .is_none_or(|last| last.prefix_len != prefix.prefix_len);
      if push_new {
        let mut net_map = HashMap::new();
        net_map.insert(prefix.net, net_id);
        self.bucket_li.push(LenBucket {
          mask: prefix.mask,
          net_map,
          prefix_len: prefix.prefix_len,
        });
      } else if let Some(bucket) = self.bucket_li.last_mut() {
        // The insert must not live inside an assertion: `debug_assert!` drops
        // its whole expression in release builds, which would silently keep
        // only the first network of every prefix length.
        if let Some(old) = bucket.net_map.insert(prefix.net, net_id) {
          // Disjoint claims guarantee one owner per masked network; a second
          // one is a caller bug.
          debug_assert_eq!(old, net_id, "two networks claimed the same prefix");
        }
      }
    }
  }

  /// Longest matching `(net_id, net, mask)` for `dst`, or `None` when nothing matches.
  #[inline]
  fn route_net(&self, dst: u128) -> Option<(NetId, u128, u128)> {
    for bucket in &self.bucket_li {
      let masked = dst & bucket.mask;
      if let Some(&net_id) = bucket.net_map.get(&masked) {
        return Some((net_id, masked, bucket.mask));
      }
    }
    None
  }

  /// Whether `net` claims `ip`.
  fn owns(&self, net: NetId, ip: u128) -> bool {
    self
      .prefix_map
      .get(&net)
      .is_some_and(|prefix_li| prefix_li.iter().any(|prefix| prefix.contains(ip)))
  }
}

/// Reads the source and destination of one fixed IPv6 packet.
#[inline]
fn ip_pair(payload: &[u8]) -> Option<(u128, u128)> {
  let view = Ipv6View::parse(payload)?;
  Some((
    u128::from_be_bytes(view.src()),
    u128::from_be_bytes(view.dst()),
  ))
}

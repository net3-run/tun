//! Bounded 4-way set-associative flow affinity cache.

use itun_pkt::FlowKey;
use itun_trait::NetId;

/// Upper bound on the number of flows pinned by [`FlowCache`].
pub const FLOW_CACHE_LIMIT: usize = 4096;

/// Seconds a flow stays pinned to the network that matched it, counted from its
/// last packet.
pub const FLOW_TTL_SEC: u64 = 180;

/// Slots per cache set in the 4-way set-associative flow table.
const WAY_CNT: usize = 4;

/// Number of cache sets (power of two).
const SET_CNT: usize = FLOW_CACHE_LIMIT / WAY_CNT;

const _: () = {
  assert!(FLOW_CACHE_LIMIT.is_multiple_of(WAY_CNT));
  assert!(SET_CNT.is_power_of_two());
};

/// One entry in the 4-way set-associative flow cache.
#[derive(Clone, Copy)]
struct FlowSlot {
  /// Source and destination flow key.
  key: FlowKey,
  /// Clock reading in seconds when this entry was last used.
  seen_sec: u64,
  /// Virtual network bound to this flow.
  net: NetId,
  /// Epoch matching [`FlowCache::epoch`] while live.
  epoch: u32,
}

impl FlowSlot {
  /// Empty initial slot.
  const EMPTY: Self = Self {
    key: FlowKey::new(0, 0),
    seen_sec: 0,
    net: NetId(0),
    epoch: 0,
  };
}

/// Maps `key` to the starting index of its 4-slot set.
#[inline]
fn set_base(key: FlowKey) -> usize {
  ((key.addr_hash() as usize) & (SET_CNT - 1)) * WAY_CNT
}

/// Bounded 4-way set-associative flow affinity cache.
///
/// Every lookup, insert and eviction scans four contiguous slots in `O(1)`
/// without allocating from the heap, and clearing the cache invalidates all
/// entries in `O(1)` via an epoch stamp.
pub struct FlowCache {
  /// Flat `SET_CNT * WAY_CNT` cache table.
  slot_li: Box<[FlowSlot]>,
  /// Active epoch stamp; slots with a different stamp are empty.
  epoch: u32,
  /// Count of currently live entries matching `epoch`.
  len: usize,
  /// Latest timestamp written into any live slot, enabling `O(1)` whole-table expiry.
  max_seen_sec: u64,
}

impl Default for FlowCache {
  fn default() -> Self {
    Self::new()
  }
}

impl FlowCache {
  /// Creates a cache with fixed capacity for [`FLOW_CACHE_LIMIT`] flows.
  pub fn new() -> Self {
    Self {
      slot_li: vec![FlowSlot::EMPTY; FLOW_CACHE_LIMIT].into_boxed_slice(),
      epoch: 1,
      len: 0,
      max_seen_sec: 0,
    }
  }

  /// Drops the entire table in `O(1)` when even the freshest entry has expired.
  #[inline]
  fn expire_all_if_stale(&mut self, now_sec: u64) {
    if self.len > 0 && now_sec.saturating_sub(self.max_seen_sec) > FLOW_TTL_SEC {
      self.clear();
    }
  }

  /// Shared lookup path for `touch` and `get`.
  #[inline]
  fn lookup(&mut self, key: FlowKey, now_sec: u64, refresh: bool) -> Option<NetId> {
    self.expire_all_if_stale(now_sec);
    let base = set_base(key);
    let epoch = self.epoch;
    for slot in &mut self.slot_li[base..base + WAY_CNT] {
      if slot.epoch == epoch && slot.key == key {
        if now_sec.saturating_sub(slot.seen_sec) <= FLOW_TTL_SEC {
          if refresh {
            slot.seen_sec = now_sec;
            self.max_seen_sec = self.max_seen_sec.max(now_sec);
          }
          return Some(slot.net);
        }
        slot.epoch = 0;
        self.len -= 1;
        return None;
      }
    }
    None
  }

  /// Network pinned to `key`, refreshing its timestamp in place on hit.
  #[inline]
  pub(crate) fn touch(&mut self, key: FlowKey, now_sec: u64) -> Option<NetId> {
    self.lookup(key, now_sec, true)
  }

  /// Network pinned to `key`, or `None` when the flow is unknown or expired.
  #[inline]
  pub fn get(&mut self, key: FlowKey, now_sec: u64) -> Option<NetId> {
    self.lookup(key, now_sec, false)
  }

  /// Pins `key` to `net` in `O(1)`, overwriting an expired or oldest way when
  /// the 4-way set is full.
  #[inline]
  pub fn insert(&mut self, key: FlowKey, net: NetId, now_sec: u64) {
    self.expire_all_if_stale(now_sec);
    let base = set_base(key);
    let epoch = self.epoch;
    let mut empty_way = None;
    let mut expired_way = None;
    let mut oldest_way = 0usize;
    let mut oldest_sec = u64::MAX;

    for (way, slot) in self.slot_li[base..base + WAY_CNT].iter_mut().enumerate() {
      if slot.epoch != epoch {
        if empty_way.is_none() {
          empty_way = Some(way);
        }
        continue;
      }
      if slot.key == key {
        slot.net = net;
        slot.seen_sec = now_sec;
        self.max_seen_sec = self.max_seen_sec.max(now_sec);
        return;
      }
      if now_sec.saturating_sub(slot.seen_sec) > FLOW_TTL_SEC && expired_way.is_none() {
        expired_way = Some(way);
      }
      if slot.seen_sec < oldest_sec {
        oldest_sec = slot.seen_sec;
        oldest_way = way;
      }
    }

    let way = if let Some(way) = empty_way {
      self.len += 1;
      way
    } else if let Some(way) = expired_way {
      way
    } else {
      oldest_way
    };
    self.slot_li[base + way] = FlowSlot {
      key,
      seen_sec: now_sec,
      net,
      epoch,
    };
    self.max_seen_sec = self.max_seen_sec.max(now_sec);
  }

  /// Drops every pinned flow in `O(1)` without touching the heap.
  pub(crate) fn clear(&mut self) {
    self.epoch = self.epoch.wrapping_add(1);
    if self.epoch == 0 {
      for slot in &mut self.slot_li {
        slot.epoch = 0;
      }
      self.epoch = 1;
    }
    self.len = 0;
    self.max_seen_sec = 0;
  }

  /// Number of slots currently occupied; a slot whose entry expired but has
  /// not been reclaimed yet still counts until its next lookup.
  pub fn len(&self) -> usize {
    self.len
  }

  /// Whether no slot is occupied.
  pub fn is_empty(&self) -> bool {
    self.len == 0
  }
}

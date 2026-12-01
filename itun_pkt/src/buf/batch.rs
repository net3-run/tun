//! Ordered batch of packets backed by one pool.

use core::fmt::{self, Debug, Formatter};
use std::vec;

use itun_trait::{Result as TunResult, TunBatch};

use super::{BATCH_CAP, PktBuf, PktPool};

/// Ordered batch of packets backed by one pool.
///
/// The batch keeps its vector across fills, so a steady-state receive or
/// transmit loop only allocates packets from the arena, never from the heap.
pub struct PktBatch {
  /// Pool that serves [`TunBatch::alloc_one`].
  pub(crate) pool: PktPool,
  /// Packets in arrival order.
  pub(crate) pkt_li: Vec<PktBuf>,
}

impl PktBatch {
  /// Creates a batch with room for [`BATCH_CAP`] packets.
  #[inline]
  pub fn new(pool: PktPool) -> Self {
    Self::with_capacity(pool, BATCH_CAP)
  }

  /// Creates a batch with room for `cap` packets before its vector grows.
  pub fn with_capacity(pool: PktPool, cap: usize) -> Self {
    Self {
      pool,
      pkt_li: Vec::with_capacity(cap),
    }
  }

  /// Pool that serves this batch.
  #[inline]
  pub fn pool(&self) -> &PktPool {
    &self.pool
  }

  /// Drains every packet in arrival order while preserving the backing vector.
  #[inline]
  pub fn drain(&mut self) -> vec::Drain<'_, PktBuf> {
    self.pkt_li.drain(..)
  }

  /// Drains up to `n` leading packets in arrival order.
  #[inline]
  pub fn drain_prefix(&mut self, n: usize) -> vec::Drain<'_, PktBuf> {
    let cnt = n.min(self.pkt_li.len());
    self.pkt_li.drain(..cnt)
  }

  /// Keeps only packets satisfying `keep`, preserving order in place.
  #[inline]
  pub fn retain(&mut self, keep: impl FnMut(&PktBuf) -> bool) {
    self.pkt_li.retain(keep);
  }

  /// Drops every packet whose bit in `keep_li` is clear, preserving the order
  /// of the rest.
  ///
  /// `keep_li` must cover every packet; the extra bits are ignored.
  pub(crate) fn retain_keep(&mut self, keep_li: &[bool]) {
    let keep_cnt = self.pkt_li.len().min(keep_li.len());
    let mut write = 0;
    for (read, keep) in keep_li.iter().take(keep_cnt).enumerate() {
      if *keep {
        if write != read {
          self.pkt_li.swap(write, read);
        }
        write += 1;
      }
    }
    self.pkt_li.truncate(write);
  }
}

impl TunBatch for PktBatch {
  type Pkt = PktBuf;

  #[inline]
  fn len(&self) -> usize {
    self.pkt_li.len()
  }

  #[inline]
  fn is_empty(&self) -> bool {
    self.pkt_li.is_empty()
  }

  #[inline]
  fn clear(&mut self) {
    self.pkt_li.clear();
  }

  #[inline]
  fn push(&mut self, pkt: Self::Pkt) {
    self.pkt_li.push(pkt);
  }

  #[inline]
  fn pop(&mut self) -> Option<Self::Pkt> {
    self.pkt_li.pop()
  }

  #[inline]
  fn slice(&self) -> &[Self::Pkt] {
    &self.pkt_li
  }

  #[inline]
  fn slice_mut(&mut self) -> &mut [Self::Pkt] {
    &mut self.pkt_li
  }

  #[inline]
  fn drop_front(&mut self, n: usize) {
    let cnt = n.min(self.pkt_li.len());
    if cnt == self.pkt_li.len() {
      self.pkt_li.clear();
    } else if cnt > 0 {
      self.pkt_li.drain(..cnt);
    }
  }

  #[inline]
  fn alloc_one(&mut self, headroom: usize, tailroom: usize, cap: usize) -> TunResult<PktBuf> {
    self.pool.alloc_one(headroom, tailroom, cap)
  }
}

impl Debug for PktBatch {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("PktBatch")
      .field("len", &self.pkt_li.len())
      .field("pkt_li", &self.pkt_li)
      .finish()
  }
}

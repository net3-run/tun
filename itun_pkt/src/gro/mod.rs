//! Coalescing of IPv6 TCP and UDP segments in one direction.
//!
//! [`GroTable::coalesce`] walks one batch in place using a single flat
//! generation-stamped open-addressed table so [`GroTable::clear`] runs in
//! `O(1)`. Each packet is parsed once, segments are appended with additive
//! native-endian checksum tracking, and modified aggregates finalize their
//! transport checksum in `O(1)` by summing only the layer-4 header. The same
//! engine serves both the receive path and a transmit path that merges small
//! segments before the device segments them again.

use core::fmt::{Debug, Formatter, Result as FmtResult};

use itun_trait::{GsoKind, TunPkt};

use self::{tcp::try_tcp, udp::try_udp};
use crate::{
  FlowKey, PktBatch, PktBuf, PktError, PktPool, Result,
  buf::{DEF_HEADROOM, DEF_TAILROOM, max_block_byte},
  csum::{csum_fold, finish_csum_be, inet_csum_ne, verify_csum_be},
  ipv6::{IPV6_HDR_LEN, Ipv6View, PROTO_TCP, PROTO_UDP},
  wire::{
    HOP_LIMIT_OFF, PAYLOAD_LEN_OFF, SRC_OFF, TCP_FLAG_ACK, TCP_FLAG_PSH, TCP_FLAGS_OFF,
    TCP_SEQ_OFF, csum_off, l4_hdr_len, put_be_u16,
  },
};

mod tcp;
mod udp;

/// Initial slot count of the flat flow table (power of two).
const FLOW_CAP: usize = 128;

/// Sentinel indicating the aggregate has not been pushed to `dirty_li` yet.
const NO_DIRTY: u16 = u16::MAX;

/// Active aggregate descriptor for one flow.
#[derive(Clone, Copy, Debug, Default)]
struct FlowEntry {
  /// Batch index of the head aggregate.
  idx: usize,
  /// Payload bytes of the first segment.
  gso_size: u16,
  /// Layer-4 header length in bytes.
  hdr_len: u8,
  /// Current payload byte count of the aggregate.
  total_payload_len: u16,
  /// Current TCP sequence start (for fast adjacency validation without re-parsing).
  seq: u32,
  /// Cached verdict of the head segment's checksum (`None` until first merge).
  csum_ok: Option<bool>,
  /// Cached folded native-endian address sum of `src + dst`.
  addr_ne: u16,
  /// Accumulated native-endian payload checksum across all merged segments.
  payload_ne: u32,
  /// Index in `dirty_li`, or [`NO_DIRTY`] when unchanged so far.
  dirty_idx: u16,
}

/// Open-addressed slot in [`GroTable`].
#[derive(Clone, Copy, Debug, Default)]
struct GroSlot {
  /// Epoch stamp matching [`GroTable::epoch`] when occupied.
  epoch: u32,
  /// Flow key.
  key: FlowKey,
  /// Active flow aggregate metadata.
  entry: FlowEntry,
}

/// Aggregate that absorbed at least one segment and needs one O(1) header
/// checksum update when the batch finishes.
#[derive(Clone, Copy, Debug)]
struct DirtyHead {
  /// Position of the head packet inside `batch.pkt_li`.
  batch_idx: usize,
  /// Cached folded native-endian address sum (`8..40`).
  addr_ne: u16,
  /// Accumulated native-endian payload checksum (`40+hdr_len..`).
  payload_ne: u32,
  /// Layer-4 header length in bytes.
  hdr_len: u8,
  /// `PROTO_TCP` or `PROTO_UDP`.
  proto: u8,
}

/// Decoded single-packet metadata produced by one parse pass.
struct Candidate {
  /// Flow 6-tuple.
  key: FlowKey,
  /// Layer-4 header length in bytes.
  hdr_len: u8,
  /// TCP sequence number (0 for UDP).
  seq: u32,
  /// TCP flags (0 for UDP).
  flags: u8,
  /// Payload bytes after the transport header.
  payload_len: u16,
}

/// Flow table that coalesces one received batch.
///
/// Uses a single epoch-stamped open-addressed table so resetting state between
/// batches is strictly `O(1)`.
pub struct GroTable {
  /// Flat power-of-two flow slots.
  slot_li: Vec<GroSlot>,
  /// Epoch counter; a slot is live iff `slot.epoch == self.epoch`.
  epoch: u32,
  /// Per-packet retain flag used by the compaction pass.
  keep_li: Vec<bool>,
  /// Aggregate entries that absorbed at least one segment.
  dirty_li: Vec<DirtyHead>,
}

impl Default for GroTable {
  fn default() -> Self {
    Self::new()
  }
}

impl Debug for GroTable {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    // The slot table spans several kilobytes; logging it wholesale would be
    // useless noise, so only the live counters are reported.
    let live = self
      .slot_li
      .iter()
      .filter(|slot| slot.epoch == self.epoch)
      .count();
    f.debug_struct("GroTable")
      .field("slots", &self.slot_li.len())
      .field("live", &live)
      .field("dirty", &self.dirty_li.len())
      .finish()
  }
}

impl GroTable {
  /// Creates an empty table with room for one batch of flows.
  pub fn new() -> Self {
    Self {
      slot_li: vec![GroSlot::default(); FLOW_CAP],
      epoch: 1,
      keep_li: Vec::with_capacity(FLOW_CAP * 2),
      dirty_li: Vec::with_capacity(FLOW_CAP),
    }
  }

  /// Forgets every flow in `O(1)`, keeping the allocations for the next batch.
  pub fn clear(&mut self) {
    self.epoch = self.epoch.wrapping_add(1);
    if self.epoch == 0 {
      for slot in &mut self.slot_li {
        slot.epoch = 0;
      }
      self.epoch = 1;
    }
    self.keep_li.clear();
    self.dirty_li.clear();
  }

  /// Ensures `slot_li` has power-of-two capacity >= `(len * 2)` before a walk.
  fn prepare_slots(&mut self, len: usize) {
    let want = len.saturating_mul(2).next_power_of_two().max(FLOW_CAP);
    if want > self.slot_li.len() {
      self.slot_li.resize(want, GroSlot::default());
    }
  }

  /// Looks up `key` or claims its empty slot for insertion.
  ///
  /// Returns `(slot_idx, already_present)`.
  #[inline]
  fn find_slot(&self, key: &FlowKey) -> (usize, bool) {
    let mask = self.slot_li.len() - 1;
    let mut idx = (key.hash64() as usize) & mask;
    let epoch = self.epoch;
    loop {
      let slot = &self.slot_li[idx];
      if slot.epoch != epoch {
        return (idx, false);
      }
      if slot.key == *key {
        return (idx, true);
      }
      idx = (idx + 1) & mask;
    }
  }

  /// Coalesces `batch` in place and returns how many packets were merged away.
  ///
  /// A packet whose flow has room for it is appended to the flow's aggregate
  /// and removed from the batch; every other packet stays and becomes the new
  /// head of its flow. Order of the surviving packets is preserved.
  ///
  /// # Errors
  ///
  /// Returns [`PktError::TooMany`] for a batch that cannot be indexed and
  /// forwards a pool failure when an aggregate has to grow. On failure the
  /// aggregates merged before the error are finalized anyway, but the batch
  /// still contains every original packet, so the caller must drop it instead
  /// of delivering the contents.
  pub fn coalesce(&mut self, batch: &mut PktBatch) -> Result<usize> {
    self.coalesce_with(batch, true)
  }

  /// Coalesces `batch` with UDP flows gated by `udp_coalesce`.
  ///
  /// A transmit path whose kernel did not negotiate UDP segmentation offload
  /// passes `false`, so UDP datagrams never merge into a super-packet the
  /// kernel would reject; TCP merges stay enabled wherever TCP segmentation
  /// offload was negotiated.
  ///
  /// # Errors
  ///
  /// The same errors as [`GroTable::coalesce`].
  pub fn coalesce_with(&mut self, batch: &mut PktBatch, udp_coalesce: bool) -> Result<usize> {
    self.clear();
    let len = batch.pkt_li.len();
    if len == 0 {
      return Ok(0);
    }
    if len > u16::MAX as usize {
      return Err(PktError::TooMany);
    }
    self.prepare_slots(len);
    let merged = match self.walk(batch, len, udp_coalesce) {
      Ok(merged) => merged,
      Err(err) => {
        // Never leak aggregates whose transport checksum was not rewritten:
        // finalize what was merged so far, then reset the walk state.
        let _ = self.finish_merged(batch);
        self.clear();
        return Err(err);
      }
    };
    self.finish_merged(batch)?;
    batch.retain_keep(&self.keep_li[..len]);
    Ok(merged)
  }

  /// One coalescing pass over `batch[..len]`, sharing the epoch stamp.
  fn walk(&mut self, batch: &mut PktBatch, len: usize, udp_coalesce: bool) -> Result<usize> {
    self.keep_li.resize(len, true);
    let pool = batch.pool.clone();
    let mut merged = 0usize;
    let epoch = self.epoch;

    for idx in 0..len {
      let Some(cand) = parse_candidate(&batch.pkt_li[idx], udp_coalesce) else {
        continue;
      };
      let (slot_idx, present) = self.find_slot(&cand.key);
      let joined = if present {
        debug_assert!(
          self.slot_li[slot_idx].entry.idx < idx,
          "a slot never names the packet being walked"
        );
        let entry = &mut self.slot_li[slot_idx].entry;
        let head_idx = entry.idx;
        let (lo, hi) = batch.pkt_li.split_at_mut(idx);
        let head = &mut lo[head_idx];
        let new = &hi[0];
        let joined = if cand.key.proto == PROTO_TCP {
          try_tcp(head, new, entry, &cand, &pool)?
        } else {
          try_udp(head, new, entry, &cand, &pool)?
        };
        if joined {
          if entry.dirty_idx == NO_DIRTY {
            let dirty_idx = u16::try_from(self.dirty_li.len()).map_err(|_| PktError::TooMany)?;
            self.dirty_li.push(DirtyHead {
              batch_idx: head_idx,
              addr_ne: entry.addr_ne,
              payload_ne: entry.payload_ne,
              hdr_len: entry.hdr_len,
              proto: cand.key.proto,
            });
            entry.dirty_idx = dirty_idx;
          } else {
            self.dirty_li[usize::from(entry.dirty_idx)].payload_ne = entry.payload_ne;
          }
        }
        joined
      } else {
        false
      };

      if joined {
        self.keep_li[idx] = false;
        merged += 1;
        continue;
      }

      self.slot_li[slot_idx] = GroSlot {
        epoch,
        key: cand.key,
        entry: FlowEntry {
          idx,
          gso_size: cand.payload_len,
          hdr_len: cand.hdr_len,
          total_payload_len: cand.payload_len,
          seq: cand.seq,
          csum_ok: None,
          addr_ne: 0,
          payload_ne: 0,
          dirty_idx: NO_DIRTY,
        },
      };
    }
    Ok(merged)
  }

  /// Finalizes the checksum of every aggregate that absorbed a segment in `O(1)`
  /// per aggregate by summing only the layer-4 header and combining cached
  /// address/payload sums.
  fn finish_merged(&self, batch: &mut PktBatch) -> Result<()> {
    for dirty in &self.dirty_li {
      let buf = batch.pkt_li[dirty.batch_idx].payload_mut();
      let hdr_end = IPV6_HDR_LEN + usize::from(dirty.hdr_len);
      if buf.len() < hdr_end {
        return Err(PktError::BadLen);
      }
      let l4_len = u16::try_from(buf.len() - IPV6_HDR_LEN).map_err(|_| PktError::BadLen)?;
      let csum_off = csum_off(dirty.proto).ok_or(PktError::BadProto(dirty.proto))?;
      let csum_at = IPV6_HDR_LEN + csum_off;
      put_be_u16(buf, csum_at, 0);
      let hdr_ne = inet_csum_ne(&buf[IPV6_HDR_LEN..hdr_end]);
      let total_ne = hdr_ne + u64::from(dirty.addr_ne) + u64::from(dirty.payload_ne);
      let csum = finish_csum_be(total_ne, l4_len, dirty.proto);
      put_be_u16(buf, csum_at, csum);
    }
    Ok(())
  }
}

/// Parses one packet once and rejects packets unsuitable for coalescing.
///
/// A packet that already carries a segmentation descriptor is rejected: its
/// transport payload is one super-packet, so taking it as an aggregate head
/// would set `gso_size` to the whole burst and the device would segment into
/// far oversized frames (and an UDP aggregate would redraw datagram borders).
#[inline]
fn parse_candidate(pkt: &PktBuf, udp_coalesce: bool) -> Option<Candidate> {
  if pkt.meta().gso_kind != GsoKind::None {
    return None;
  }
  let payload = pkt.payload();
  let view = Ipv6View::parse(payload)?;
  if view.as_bytes().len() != payload.len() {
    return None;
  }
  let proto = view.next_hdr();
  if !matches!(proto, PROTO_TCP | PROTO_UDP) {
    return None;
  }
  // UDP coalescing is a negotiated transmit capability; a kernel without USO
  // rejects the merged super-packet outright.
  if proto != PROTO_TCP && !udp_coalesce {
    return None;
  }
  let l4_len = payload.len() - IPV6_HDR_LEN;
  let hdr_len = l4_hdr_len(payload, l4_len, proto)?;
  let (seq, flags) = if proto == PROTO_TCP {
    let flags = *payload.get(IPV6_HDR_LEN + TCP_FLAGS_OFF)?;
    // Only data-carrying ACK segments coalesce; handshake and teardown do not.
    if flags & !(TCP_FLAG_ACK | TCP_FLAG_PSH) != 0 {
      return None;
    }
    let seq_at = IPV6_HDR_LEN + TCP_SEQ_OFF;
    let seq = u32::from_be_bytes(payload.get(seq_at..seq_at + 4)?.try_into().ok()?);
    (seq, flags)
  } else {
    (0, 0)
  };
  let payload_len = u16::try_from(l4_len - hdr_len).ok().filter(|&n| n != 0)?;
  let key = FlowKey {
    src: u128::from_be_bytes(view.src()),
    dst: u128::from_be_bytes(view.dst()),
    src_port: view.src_port()?,
    dst_port: view.dst_port()?,
    net_id: pkt.meta().net_id,
    proto,
  };
  Some(Candidate {
    key,
    hdr_len: hdr_len as u8,
    seq,
    flags,
    payload_len,
  })
}

/// Verifies `head`'s checksum once and populates `addr_ne` and `payload_ne`.
#[inline]
fn verify_head(head: &[u8], entry: &mut FlowEntry, proto: u8) -> bool {
  if let Some(ok) = entry.csum_ok {
    return ok;
  }
  let hdr_end = IPV6_HDR_LEN + usize::from(entry.hdr_len);
  let Some(l4_len) = head
    .len()
    .checked_sub(IPV6_HDR_LEN)
    .and_then(|n| u16::try_from(n).ok())
  else {
    entry.csum_ok = Some(false);
    return false;
  };
  let addr_ne = csum_fold(inet_csum_ne(&head[SRC_OFF..IPV6_HDR_LEN]));
  let hdr_ne = inet_csum_ne(&head[IPV6_HDR_LEN..hdr_end]);
  let pay_ne = inet_csum_ne(&head[hdr_end..]);
  let ok = verify_csum_be(u64::from(addr_ne) + hdr_ne + pay_ne, l4_len, proto);
  entry.csum_ok = Some(ok);
  if ok {
    entry.addr_ne = addr_ne;
    entry.payload_ne = u32::from(csum_fold(pay_ne));
  }
  ok
}

/// Verifies `new`'s checksum reusing the cached `addr_ne`, and returns its
/// folded native-endian payload checksum on success.
#[inline]
fn verify_new(new: &[u8], hdr_len: u8, proto: u8, addr_ne: u16) -> Option<u16> {
  let hdr_end = IPV6_HDR_LEN + usize::from(hdr_len);
  let l4_len = new
    .len()
    .checked_sub(IPV6_HDR_LEN)
    .and_then(|n| u16::try_from(n).ok())?;
  let hdr_ne = inet_csum_ne(&new[IPV6_HDR_LEN..hdr_end]);
  let pay_ne = inet_csum_ne(&new[hdr_end..]);
  if verify_csum_be(u64::from(addr_ne) + hdr_ne + pay_ne, l4_len, proto) {
    Some(csum_fold(pay_ne))
  } else {
    None
  }
}

/// Adds `new_pay_ne` into `entry.payload_ne`, byte-swapping when the preceding
/// payload byte length is odd so alignment in the coalesced frame stays exact.
#[inline]
fn add_payload_ne(entry: &mut FlowEntry, new_pay_ne: u16, added_len: u16) {
  let aligned = if (entry.total_payload_len & 1) != 0 {
    new_pay_ne.swap_bytes()
  } else {
    new_pay_ne
  };
  entry.payload_ne = entry.payload_ne.wrapping_add(u32::from(aligned));
  entry.total_payload_len = entry.total_payload_len.saturating_add(added_len);
}

/// Upper bound of one aggregate: the IPv6 payload length field is 16 bits.
const MAX_IP_PAYLOAD: usize = u16::MAX as usize;

/// Segments the kernel accepts in one UDP GSO super-packet.
///
/// `virtio_net_hdr_to_skb` rejects `SKB_GSO_UDP_L4` when the payload exceeds
/// `gso_size * 64` on kernels before 6.9 (128 afterwards); the smaller value is
/// the conservative choice, and `tun_get_user` turns a rejection into
/// `EINVAL` for the whole write. The Linux backend checks the same bound for
/// descriptors a virtual network produces itself.
pub const UDP_GSO_SEG_MAX: usize = 64;

/// Whether an aggregate of `hdr_len` header bytes plus `payload_sum` payload
/// bytes still fits one pool block with the reservations `head` carries.
///
/// The check mirrors what `append_payload` would actually request, so a merge
/// that passes it always fits: either in place, or in a fresh block sized for
/// the same headroom plus the default tailroom. The 16-bit IPv6 length bound
/// alone is looser than the pool geometry, and a merge that passed the length
/// check but missed the block would fail at allocation time.
#[inline]
fn fits_block(head: &PktBuf, hdr_len: usize, payload_sum: usize) -> bool {
  let headroom = head.headroom().max(DEF_HEADROOM);
  IPV6_HDR_LEN + hdr_len + payload_sum + headroom + DEF_TAILROOM <= max_block_byte()
}

/// Appends `new_payload` after the current payload, growing the block when the
/// tailroom cannot hold it.
///
/// The 16-bit aggregate bound is enforced by the callers, so a failure here
/// means the pool refused a genuine allocation.
fn append_payload(head: &mut PktBuf, new_payload: &[u8], pool: &PktPool) -> Result<bool> {
  let old_len = head.payload().len();
  let total = old_len
    .checked_add(new_payload.len())
    .ok_or(PktError::BadLen)?;
  if !head.put_payload(new_payload) {
    // The aggregate keeps its own headroom so a caller that promised a larger
    // reservation never receives a shrunken head, but the tailroom resets to
    // the default: carrying the block's residual tailroom would ask for a
    // block larger than any class serves and make every growth fail.
    let headroom = head.headroom().max(DEF_HEADROOM);
    let tailroom = DEF_TAILROOM;
    let Ok(mut bigger) = pool.alloc_one(headroom, tailroom, total) else {
      return Ok(false);
    };
    // `alloc_one` sized the block for exactly these two payloads, so both
    // appends fit and never truncate.
    let head_payload = head.payload();
    if !bigger.put_payload(head_payload) || !bigger.put_payload(new_payload) {
      // The block was sized for both payloads, so this cannot happen; returning
      // "no merge" keeps a hypothetical short block from truncating the tail.
      return Ok(false);
    }
    let meta = head.meta();
    *head = bigger;
    head.set_meta(meta);
  }
  Ok(true)
}

/// Whether two packets share the header fields that must stay equal to merge.
///
/// The 20-bit flow label is part of the comparison: an aggregate advertises the
/// head's label, and merging a different label would silently reroute the tail
/// segments' share of any flow-label-based downstream hash.
fn same_ip_path(left: &[u8], right: &[u8]) -> bool {
  left.len() >= IPV6_HDR_LEN
    && right.len() >= IPV6_HDR_LEN
    && left[0] == right[0]
    && left[1] == right[1]
    && left[2] == right[2]
    && left[3] == right[3]
    && left[HOP_LIMIT_OFF] == right[HOP_LIMIT_OFF]
}

/// Shared admission gate for merging `cand`'s segment into the aggregate `entry`.
///
/// Both transports need the same aggregate geometry, IPv6 path invariants and
/// 16-bit payload and pool-block bounds. TCP adds its own header, sequence and
/// flag checks on top; UDP needs nothing else. `seg_max` is the protocol's
/// segment budget.
#[inline]
fn can_merge(
  head: &PktBuf,
  new: &PktBuf,
  entry: &FlowEntry,
  cand: &Candidate,
  seg_max: usize,
) -> bool {
  let gso_size = usize::from(entry.gso_size);
  let head_hdr_len = usize::from(entry.hdr_len);
  let head_payload_len = usize::from(entry.total_payload_len);
  let new_payload_len = usize::from(cand.payload_len);
  gso_size != 0
    && head_hdr_len == usize::from(cand.hdr_len)
    && head_payload_len % gso_size == 0
    && new_payload_len != 0
    && new_payload_len <= gso_size
    && same_ip_path(head.payload(), new.payload())
    // The length field of the merged IPv6 header is 16 bits and the aggregate
    // must stay inside one pool block. Today the block bound is the tighter
    // one, but both are checked so a larger pool class could never break the
    // wire-format guarantee; an outgrown flow starts a fresh aggregate.
    && head_hdr_len + head_payload_len + new_payload_len <= MAX_IP_PAYLOAD
    // Keep the aggregate splittable: a super-packet past the segment budget
    // would be dropped whole by `wire_ready` instead of reaching the wire.
    && head_payload_len + new_payload_len <= gso_size * seg_max
    && fits_block(head, head_hdr_len, head_payload_len + new_payload_len)
}

/// Verifies both checksums, appends `new`'s transport payload to `head`, and
/// rewrites the IPv6 payload length in one place shared by TCP and UDP.
///
/// Returns `false` when a checksum does not verify or the pool refuses to grow
/// the aggregate; the packet is then left untouched.
#[inline]
fn commit_merge(
  head: &mut PktBuf,
  new: &PktBuf,
  entry: &mut FlowEntry,
  cand: &Candidate,
  proto: u8,
  pool: &PktPool,
) -> Result<bool> {
  if !verify_head(head.payload(), entry, proto) {
    return Ok(false);
  }
  let new_byte_li = new.payload();
  let Some(new_pay_ne) = verify_new(new_byte_li, cand.hdr_len, proto, entry.addr_ne) else {
    return Ok(false);
  };
  let new_payload = &new_byte_li[IPV6_HDR_LEN + usize::from(cand.hdr_len)..];
  if !append_payload(head, new_payload, pool)? {
    return Ok(false);
  }
  add_payload_ne(entry, new_pay_ne, cand.payload_len);
  let total = head.payload().len();
  put_be_u16(
    head.payload_mut(),
    PAYLOAD_LEN_OFF,
    (total - IPV6_HDR_LEN) as u16,
  );
  Ok(true)
}

/// Stamps the descriptor of an aggregate that absorbed at least one segment.
#[inline]
fn set_merged_meta(head: &mut PktBuf, gso_kind: GsoKind, gso_size: u16) {
  let mut meta = head.meta();
  meta.gso_kind = gso_kind;
  meta.gso_size = gso_size;
  meta.needs_csum = false;
  meta.csum_start = 0;
  meta.csum_offset = 0;
  head.set_meta(meta);
}

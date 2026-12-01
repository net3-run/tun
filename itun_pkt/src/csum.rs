//! RFC 1071 checksums over the IPv6 pseudo-header.
//!
//! Sums native-endian 32-bit words across eight independent `u64` lanes so
//! LLVM breaks the carry dependency chain and auto-vectorizes across 32-byte
//! blocks, then folds into 16 bits once at the end.

use core::ptr;

use crate::{
  ipv6::{IPV6_HDR_LEN, Ipv6View},
  wire::{SRC_OFF, csum_off, l4_hdr_len, put_be_u16},
};

/// Number of parallel `u64` accumulator lanes per 32-byte block.
const LANE_CNT: usize = 8;

/// Bytes summed by one unrolled vector step.
const CHUNK_BYTE: usize = LANE_CNT * 4;

/// Reads a native-endian 32-bit word at byte offset `at` inside `chunk`.
#[inline(always)]
fn load_u32_ne(chunk: &[u8], at: usize) -> u64 {
  u64::from(u32::from_ne_bytes([
    chunk[at],
    chunk[at + 1],
    chunk[at + 2],
    chunk[at + 3],
  ]))
}

/// Folds the trailing `< 32` bytes into `lane_li[0]`.
#[inline(always)]
fn tail_csum_ne(mut tail: &[u8], acc: &mut u64) {
  let (quad_li, rest) = tail.as_chunks::<4>();
  for quad in quad_li {
    *acc = acc.wrapping_add(u64::from(u32::from_ne_bytes(*quad)));
  }
  tail = rest;
  if let Some((pair, rest)) = tail.split_at_checked(2) {
    *acc = acc.wrapping_add(u64::from(u16::from_ne_bytes([pair[0], pair[1]])));
    tail = rest;
  }
  if let Some(&last) = tail.first() {
    *acc = acc.wrapping_add(u64::from(u16::from_ne_bytes([last, 0])));
  }
}

/// Collapses the eight 64-bit accumulator lanes into one 64-bit sum.
#[inline(always)]
fn lane_merge(lane_li: [u64; LANE_CNT]) -> u64 {
  let total: u128 = lane_li.into_iter().map(u128::from).sum();
  let lo = (total as u64).wrapping_add((total >> 64) as u64);
  if lo < (total as u64) {
    lo.wrapping_add(1)
  } else {
    lo
  }
}

/// Accumulates native-endian words across `data` using eight parallel lanes.
#[inline]
pub(crate) fn inet_csum_ne(data: &[u8]) -> u64 {
  let mut lane_li = [0_u64; LANE_CNT];
  let (chunk_li, rem) = data.as_chunks::<CHUNK_BYTE>();
  for chunk in chunk_li {
    for (idx, lane) in lane_li.iter_mut().enumerate() {
      *lane = lane.wrapping_add(load_u32_ne(chunk, idx * 4));
    }
  }
  tail_csum_ne(rem, &mut lane_li[0]);
  lane_merge(lane_li)
}

/// Copies `src` into `dst` and returns its native-endian one's complement sum.
///
/// # Safety
///
/// `dst` must be valid for writes of `src.len()` bytes and must not overlap
/// `src`.
#[inline]
pub(crate) unsafe fn copy_and_csum_ne(dst: *mut u8, src: &[u8]) -> u64 {
  let mut lane_li = [0_u64; LANE_CNT];
  let (chunk_li, rem) = src.as_chunks::<CHUNK_BYTE>();
  let mut off = 0_usize;
  for chunk in chunk_li {
    // SAFETY: caller guarantees `dst` has at least `src.len()` writable bytes
    // non-overlapping with `src`, and `off + CHUNK_BYTE <= src.len()`.
    unsafe {
      ptr::copy_nonoverlapping(chunk.as_ptr(), dst.add(off), CHUNK_BYTE);
    }
    for (idx, lane) in lane_li.iter_mut().enumerate() {
      *lane = lane.wrapping_add(load_u32_ne(chunk, idx * 4));
    }
    off += CHUNK_BYTE;
  }
  if !rem.is_empty() {
    // SAFETY: caller guarantees `off + rem.len() == src.len()` writable bytes at
    // `dst` non-overlapping with `rem`.
    unsafe {
      ptr::copy_nonoverlapping(rem.as_ptr(), dst.add(off), rem.len());
    }
    tail_csum_ne(rem, &mut lane_li[0]);
  }
  lane_merge(lane_li)
}

/// Reduces a native-endian word sum plus pseudo-header length and protocol into
/// the 16-bit host-order one's complement sum.
#[inline]
fn sum_be_fold(ne_sum: u64, l4_len: u16, proto: u8) -> u16 {
  let be_acc = u64::from(csum_fold(ne_sum).to_be()) + u64::from(l4_len) + u64::from(proto);
  csum_fold(be_acc)
}

/// Completes a layer-4 checksum from a native-endian sum of addresses and
/// transport bytes with the checksum field zeroed.
#[inline]
pub(crate) fn finish_csum_be(ne_sum: u64, l4_len: u16, proto: u8) -> u16 {
  let csum = !sum_be_fold(ne_sum, l4_len, proto);
  // Zero is the one's complement spelling of 0xffff, which both protocols send
  // instead of a zero field so it never reads as "checksum disabled".
  if csum == 0 { u16::MAX } else { csum }
}

/// Returns whether a native-endian sum including the packet's checksum field
/// verifies under RFC 1071.
#[inline]
pub(crate) fn verify_csum_be(ne_sum: u64, l4_len: u16, proto: u8) -> bool {
  sum_be_fold(ne_sum, l4_len, proto) == u16::MAX
}

/// Accumulates `data` into a 64-bit one's complement sum.
///
/// Sums aligned 32-bit native-endian words across eight parallel lanes, then
/// folds into 16 bits and swaps once into big-endian order before adding to
/// `initial`.
#[inline]
pub fn inet_csum(data: &[u8], initial: u64) -> u64 {
  initial.wrapping_add(u64::from(csum_fold(inet_csum_ne(data)).to_be()))
}

/// Folds a 64-bit accumulator into the 16-bit one's complement checksum.
#[inline]
pub fn csum_fold(mut acc: u64) -> u16 {
  loop {
    if let Ok(folded) = u16::try_from(acc) {
      return folded;
    }
    acc = (acc >> 16) + (acc & 0xffff);
  }
}

/// Accumulates the IPv6 pseudo-header of one transport segment.
///
/// `l4_len` is the transport length, i.e. the payload length of the fixed
/// IPv6 header.
#[inline]
pub fn ipv6_pseudo_sum(src: &[u8; 16], dst: &[u8; 16], l4_len: u16, proto: u8) -> u64 {
  let addr_ne = load_u32_ne(src, 0)
    + load_u32_ne(src, 4)
    + load_u32_ne(src, 8)
    + load_u32_ne(src, 12)
    + load_u32_ne(dst, 0)
    + load_u32_ne(dst, 4)
    + load_u32_ne(dst, 8)
    + load_u32_ne(dst, 12);
  u64::from(csum_fold(addr_ne).to_be()) + u64::from(l4_len) + u64::from(proto)
}

/// Pseudo-header checksum in the form a checksum offload expects.
///
/// A device that completes the checksum starts from this value instead of
/// recomputing the addresses and the length, which is exactly what a virtio
/// header carries.
#[inline]
pub fn compute_partial_csum(src: &[u8; 16], dst: &[u8; 16], l4_len: u16, proto: u8) -> u16 {
  csum_fold(ipv6_pseudo_sum(src, dst, l4_len, proto))
}

/// Writes the complete layer-4 checksum of a fixed IPv6 packet in place.
///
/// Accepts TCP and UDP only, zeroes the checksum field, sums the contiguous
/// addresses and transport bytes in one pass, and stores the one's complement.
/// Returns `false` without touching the header when the packet is not a
/// well-formed TCP or UDP over IPv6 packet.
#[inline]
pub fn fill_l4_csum(pkt: &mut [u8]) -> bool {
  let Some(view) = Ipv6View::parse(pkt) else {
    return false;
  };
  let proto = view.next_hdr();
  let Some(csum_off) = csum_off(proto) else {
    return false;
  };
  let payload_len = view.payload_len();
  let l4_len = usize::from(payload_len);
  // The transport header is validated by the same decoder the splitter and the
  // coalescer use, so a truncated or self-contradicting header is rejected here
  // instead of being summed into a wrong checksum.
  let Some(hdr_len) = l4_hdr_len(pkt, l4_len, proto) else {
    return false;
  };
  let end = IPV6_HDR_LEN + l4_len;
  if end > pkt.len() || l4_len < hdr_len {
    return false;
  }
  let at = IPV6_HDR_LEN + csum_off;
  put_be_u16(pkt, at, 0);
  let ne = inet_csum_ne(&pkt[SRC_OFF..end]);
  let csum = finish_csum_be(ne, payload_len, proto);
  put_be_u16(pkt, at, csum);
  true
}

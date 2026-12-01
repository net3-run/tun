//! Transmit-side segmentation of one IPv6 TCP or UDP super-packet.
//!
//! The engine only understands the fixed IPv6 header, so a packet carrying an
//! extension header is rejected instead of guessed at. Addresses are summed
//! once upfront, and each output segment copies its payload slice while
//! computing its native-endian checksum in a single pass.

use itun_trait::{GsoKind, PktMeta, TunBatch, TunPkt};

use crate::{
  PktBatch, PktBuf, PktError, Result,
  buf::{DEF_HEADROOM, DEF_TAILROOM},
  csum::{copy_and_csum_ne, fill_l4_csum, finish_csum_be, inet_csum_ne},
  ipv6::{IPV6_HDR_LEN, Ipv6View, PROTO_TCP, PROTO_UDP},
  wire::{
    PAYLOAD_LEN_OFF, SRC_OFF, TCP_FLAG_CWR, TCP_FLAG_FIN, TCP_FLAG_PSH, TCP_FLAGS_OFF, TCP_SEQ_OFF,
    UDP_LEN_OFF, csum_off, l4_hdr_len, put_be_u16,
  },
};

/// Splits the GSO packet `pkt` into segments appended to `out` with the
/// default buffer geometry; a queue that promised a different reservation
/// calls [`gso_split_with`] instead.
///
/// `pkt` keeps the headers of the super-packet and `meta.gso_size` payload
/// bytes per segment; the last segment takes the remainder. Every segment
/// carries the source packet's `net_id` and `flow_hash`, and clears the GSO
/// descriptor because it is a normal wire-ready packet.
///
/// # Errors
///
/// Returns [`PktError::NotGso`] when the descriptor names no offload,
/// [`PktError::BadGsoSize`] for a zero segment size, [`PktError::NotIpv6`] or
/// [`PktError::BadProto`] when the headers disagree with the descriptor, and a
/// length error when a field cannot be rebuilt. A pool failure is forwarded
/// from [`TunBatch::alloc_one`].
pub fn gso_split(pkt: &PktBuf, out: &mut PktBatch) -> Result<usize> {
  gso_split_with(pkt, out, DEF_HEADROOM, DEF_TAILROOM)
}

/// Segments one super-packet may expand to.
///
/// Kernel TSO stays below this (64 KiB over the 48-byte MSS floor is about
/// 1365 segments) and so does the kernel's UDP GSO cap, while a descriptor
/// with a tiny `gso_size` would otherwise expand one input packet into tens of
/// thousands of allocations.
pub const GSO_SEG_MAX: usize = 2048;

/// Splits the GSO packet `pkt` into segments appended to `out`, reserving
/// `headroom` bytes before and `tailroom` bytes after every segment payload.
///
/// A caller passes the geometry its queue promised, so downstream code can
/// prepend headers up to the configured reservation without hitting a segment
/// whose headroom is smaller than the contract.
///
/// # Errors
///
/// The same errors as [`gso_split`]. Segments already appended to `out` before
/// a failure stay there: the caller must roll them back (or drop the batch)
/// before retrying, so a failed split never puts a partial segmentation on the
/// wire twice.
pub fn gso_split_with(
  pkt: &PktBuf,
  out: &mut PktBatch,
  headroom: usize,
  tailroom: usize,
) -> Result<usize> {
  let meta = pkt.meta();
  let proto = match meta.gso_kind {
    GsoKind::TcpV6 => PROTO_TCP,
    GsoKind::UdpV6 => PROTO_UDP,
    GsoKind::None => return Err(PktError::NotGso),
  };
  let csum_off = csum_off(proto).ok_or(PktError::BadProto(proto))?;
  let gso_size = usize::from(meta.gso_size);
  if gso_size == 0 {
    return Err(PktError::BadGsoSize);
  }
  let payload = pkt.payload();
  let view = Ipv6View::parse(payload).ok_or(PktError::NotIpv6)?;
  if view.next_hdr() != proto {
    return Err(PktError::BadProto(view.next_hdr()));
  }
  if view.as_bytes().len() != payload.len() {
    return Err(PktError::BadLen);
  }
  let hdr_l4 =
    l4_hdr_len(payload, usize::from(view.payload_len()), proto).ok_or(PktError::BadLen)?;
  let hdr_len = IPV6_HDR_LEN + hdr_l4;
  let data_len = payload.len() - hdr_len;
  // A super-packet without payload is a header-only segment (a pure ACK or an
  // empty UDP datagram). It still has to reach the wire, so it becomes one
  // ordinary packet instead of no segment at all.
  let seg_cnt = data_len.div_ceil(gso_size).max(1);
  if seg_cnt > GSO_SEG_MAX {
    return Err(PktError::TooMany);
  }
  let first_seq = if proto == PROTO_TCP {
    let seq = payload
      .get(IPV6_HDR_LEN + TCP_SEQ_OFF..IPV6_HDR_LEN + TCP_SEQ_OFF + 4)
      .ok_or(PktError::BadLen)?;
    u32::from_be_bytes([seq[0], seq[1], seq[2], seq[3]])
  } else {
    0
  };
  let addr_ne = inet_csum_ne(&payload[SRC_OFF..IPV6_HDR_LEN]);
  let csum_at = IPV6_HDR_LEN + csum_off;

  let mut data_at = hdr_len;
  for idx in 0..seg_cnt {
    let seg_data = gso_size.min(payload.len() - data_at);
    let l4_len = u16::try_from(hdr_l4 + seg_data).map_err(|_| PktError::BadLen)?;
    let total = hdr_len + seg_data;
    let mut seg = out.alloc_one(headroom, tailroom, total)?;
    if !seg.put_payload(&payload[..hdr_len]) {
      return Err(PktError::BadLen);
    }
    let hdr_ne = {
      let seg_hdr = seg.payload_mut();
      put_be_u16(seg_hdr, PAYLOAD_LEN_OFF, l4_len);
      match proto {
        PROTO_TCP => {
          let seq = first_seq.wrapping_add((idx * gso_size) as u32);
          seg_hdr[IPV6_HDR_LEN + TCP_SEQ_OFF..IPV6_HDR_LEN + TCP_SEQ_OFF + 4]
            .copy_from_slice(&seq.to_be_bytes());
          let flags = &mut seg_hdr[IPV6_HDR_LEN + TCP_FLAGS_OFF];
          if idx > 0 {
            *flags &= !TCP_FLAG_CWR;
          }
          if idx + 1 != seg_cnt {
            *flags &= !(TCP_FLAG_FIN | TCP_FLAG_PSH);
          }
        }
        _ => put_be_u16(seg_hdr, IPV6_HDR_LEN + UDP_LEN_OFF, l4_len),
      }
      put_be_u16(seg_hdr, csum_at, 0);
      inet_csum_ne(&seg_hdr[IPV6_HDR_LEN..hdr_len])
    };
    let seg_slice = &payload[data_at..data_at + seg_data];
    // SAFETY: `copy_and_csum_ne` writes all `seg_slice.len()` (= `seg_data`)
    // bytes to `dst` before returning.
    let data_ne = unsafe { seg.put_payload_with(seg_data, |dst| copy_and_csum_ne(dst, seg_slice)) }
      .ok_or(PktError::BadLen)?;
    let csum = finish_csum_be(addr_ne + hdr_ne + data_ne, l4_len, proto);
    put_be_u16(seg.payload_mut(), csum_at, csum);
    seg.set_meta(PktMeta {
      net_id: meta.net_id,
      flow_hash: meta.flow_hash,
      ..PktMeta::default()
    });
    out.push(seg);
    data_at += seg_data;
  }
  Ok(seg_cnt)
}

/// Rewrites `batch` into packets a wire without offload can carry as they are.
///
/// Every GSO super-packet is replaced, in place and in order, by the segments
/// [`gso_split_with`] builds for it, and every partial checksum described by
/// the packet metadata is completed in the payload. A backend without
/// segmentation or checksum offload calls this once before it frames anything,
/// so the loop that follows only moves ordinary packets.
///
/// A batch that holds no offloaded packet costs one descriptor check per
/// packet and is left untouched, which keeps the common case free.
///
/// A packet that cannot be made wire-ready leaves the batch instead of failing
/// the whole turn: a super-packet whose headers contradict its descriptor or
/// whose segments do not fit a pool block, and a partial checksum this crate
/// cannot complete because the packet is not fixed IPv6 TCP or UDP. Keeping any
/// of them would break the one guarantee the caller relies on, that every packet
/// still in the batch can go out as it is.
pub fn wire_ready(batch: &mut PktBatch, headroom: usize, tailroom: usize) {
  let offloaded = batch.slice().iter().any(|pkt| {
    let meta = pkt.meta();
    meta.gso_kind != GsoKind::None || meta.needs_csum
  });
  if !offloaded {
    return;
  }
  let mut out = PktBatch::with_capacity(batch.pool().clone(), batch.len());
  for mut pkt in take_all(batch) {
    let meta = pkt.meta();
    if meta.gso_kind != GsoKind::None {
      let base = out.len();
      if gso_split_with(&pkt, &mut out, headroom, tailroom).is_err() {
        // A partial split must not reach the wire, and the super-packet itself
        // cannot either: it still carries a GSO descriptor, so keeping it would
        // hand the next layer a packet that is not wire-ready.
        while out.len() > base {
          out.pop();
        }
      }
    } else if !meta.needs_csum || complete_csum(&mut pkt) {
      out.push(pkt);
    }
  }
  for pkt in take_all(&mut out) {
    batch.push(pkt);
  }
}

/// Completes a partial checksum and clears the descriptor that asked for it.
///
/// Returns `false` when the packet is not fixed IPv6 TCP or UDP, or when the
/// descriptor points somewhere other than the transport header this crate
/// rewrites; writing a checksum at the wrong offset would be worse than
/// dropping the packet.
fn complete_csum(pkt: &mut PktBuf) -> bool {
  let start = usize::from(pkt.meta().csum_start);
  if start != 0 && start != IPV6_HDR_LEN {
    return false;
  }
  if !fill_l4_csum(pkt.payload_mut()) {
    return false;
  }
  let mut meta = pkt.meta();
  meta.needs_csum = false;
  meta.csum_start = 0;
  meta.csum_offset = 0;
  pkt.set_meta(meta);
  true
}

/// Empties `batch` into a vector in arrival order.
fn take_all(batch: &mut PktBatch) -> Vec<PktBuf> {
  let mut out_li = Vec::with_capacity(batch.len());
  while let Some(pkt) = batch.pop() {
    out_li.push(pkt);
  }
  out_li.reverse();
  out_li
}

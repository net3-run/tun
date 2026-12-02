//! TCP half of the coalescer: adjacency, flag and checksum validation, then an
//! in-place append of the tail segment's payload.

use itun_trait::{GsoKind, TunPkt};

use super::{Candidate, FlowEntry, can_merge, commit_merge, set_merged_meta};
use crate::{
  PktBuf, PktPool, Result,
  gso::GSO_SEG_MAX,
  ipv6::{IPV6_HDR_LEN, PROTO_TCP},
  wire::{
    TCP_ACK_SEQ_OFF, TCP_DATA_OFF_OFF, TCP_FLAG_FIN, TCP_FLAG_PSH, TCP_FLAGS_OFF, TCP_MIN_HDR,
    TCP_WINDOW_OFF,
  },
};

/// Appends the payload of `new` to `head` when the two belong to one TCP stream.
pub(super) fn try_tcp(
  head: &mut PktBuf,
  new: &PktBuf,
  entry: &mut FlowEntry,
  cand: &Candidate,
  pool: &PktPool,
) -> Result<bool> {
  let head_hdr_len = usize::from(entry.hdr_len);
  let head_payload_len = usize::from(entry.total_payload_len);
  let new_hdr_len = usize::from(cand.hdr_len);
  if !can_merge(head, new, entry, cand, GSO_SEG_MAX) {
    return Ok(false);
  }
  let head_byte_li = head.payload();
  let new_byte_li = new.payload();
  let word_at = IPV6_HDR_LEN + TCP_DATA_OFF_OFF;
  let ack_at = IPV6_HDR_LEN + TCP_ACK_SEQ_OFF;
  let window_at = IPV6_HDR_LEN + TCP_WINDOW_OFF;
  // Linux `tcp_gro_receive` flushes unless the whole flag word outside
  // CWR|FIN|PSH matches and `ack_seq` is equal. CWR and FIN candidates are
  // already rejected at admission, so only PSH stays in the mask; a tail
  // carrying a newer acknowledgement or window would otherwise silently
  // lose that update on delivery and on re-segmentation.
  if head_byte_li[word_at] != new_byte_li[word_at]
    || (head_byte_li[word_at + 1] ^ new_byte_li[word_at + 1]) & !(TCP_FLAG_FIN | TCP_FLAG_PSH) != 0
    || head_byte_li[ack_at..ack_at + 4] != new_byte_li[ack_at..ack_at + 4]
    || head_byte_li[window_at..window_at + 2] != new_byte_li[window_at..window_at + 2]
    || cand.seq != entry.seq.wrapping_add(head_payload_len as u32)
  {
    return Ok(false);
  }
  // TCP options live between the fixed header and the payload, so the head
  // cannot extend its own option list with a tail that spells a different one.
  let opt_at = IPV6_HDR_LEN + TCP_MIN_HDR;
  if head_byte_li[opt_at..IPV6_HDR_LEN + head_hdr_len]
    != new_byte_li[opt_at..IPV6_HDR_LEN + new_hdr_len]
  {
    return Ok(false);
  }
  if !commit_merge(head, new, entry, cand, PROTO_TCP, pool)? {
    return Ok(false);
  }
  if cand.flags & TCP_FLAG_PSH != 0 {
    head.payload_mut()[IPV6_HDR_LEN + TCP_FLAGS_OFF] |= TCP_FLAG_PSH;
  }
  set_merged_meta(head, GsoKind::TcpV6, entry.gso_size);
  Ok(true)
}

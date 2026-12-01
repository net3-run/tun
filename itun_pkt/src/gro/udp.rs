//! UDP half of the coalescer: datagram-size validation, then an in-place
//! append that rewrites both the IPv6 and UDP length fields.

use itun_trait::{GsoKind, TunPkt};

use super::{Candidate, FlowEntry, UDP_GSO_SEG_MAX, can_merge, commit_merge, set_merged_meta};
use crate::{
  PktBuf, PktPool, Result,
  ipv6::{IPV6_HDR_LEN, PROTO_UDP},
  wire::{UDP_LEN_OFF, put_be_u16},
};

/// Appends the payload of `new` to `head` when the two belong to one UDP
/// datagram stream.
pub(super) fn try_udp(
  head: &mut PktBuf,
  new: &PktBuf,
  entry: &mut FlowEntry,
  cand: &Candidate,
  pool: &PktPool,
) -> Result<bool> {
  if !can_merge(head, new, entry, cand, UDP_GSO_SEG_MAX) {
    return Ok(false);
  }
  if !commit_merge(head, new, entry, cand, PROTO_UDP, pool)? {
    return Ok(false);
  }
  // Both length fields of a UDP over IPv6 datagram count the transport header
  // and payload, and the aggregate is bounded to one IPv6 payload length.
  let l4_len = (head.payload().len() - IPV6_HDR_LEN) as u16;
  put_be_u16(head.payload_mut(), IPV6_HDR_LEN + UDP_LEN_OFF, l4_len);
  set_merged_meta(head, GsoKind::UdpV6, entry.gso_size);
  Ok(true)
}

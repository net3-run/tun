//! Transport-header wire constants and decodes shared by the checksum, GRO
//! and GSO paths.
//!
//! One definition per field keeps the three engines in lockstep: a change to
//! any offset or bound lands everywhere at once, and the shared decoders give
//! the receive and transmit sides identical header validation.

use crate::ipv6::{IPV6_HDR_LEN, PROTO_TCP, PROTO_UDP};

/// Offset of the payload-length field.
pub(crate) const PAYLOAD_LEN_OFF: usize = 4;

/// Offset of the next-header field.
pub(crate) const NEXT_HDR_OFF: usize = 6;

/// Offset of the traffic-class low nibble and flow label.
pub(crate) const TC_LOW_OFF: usize = 1;

/// Mask of the flow-label high nibble inside the traffic-class byte.
pub(crate) const TC_LOW_MASK: u8 = 0x0f;

/// Offset of the remaining flow-label bytes.
pub(crate) const FLOW_OFF: usize = 2;

/// Mask of the version nibble, the high nibble of the first byte.
pub(crate) const VERSION_MASK: u8 = 0xf0;

/// Value of the IPv6 version nibble.
pub(crate) const VERSION_6: u8 = 0x60;

/// Offset of the hop-limit field.
pub(crate) const HOP_LIMIT_OFF: usize = 7;

/// Offset of the source address inside the fixed IPv6 header.
pub(crate) const SRC_OFF: usize = 8;

/// Offset of the destination address inside the fixed IPv6 header.
pub(crate) const DST_OFF: usize = 24;

/// Offset of the sequence number inside a TCP header.
pub(crate) const TCP_SEQ_OFF: usize = 4;

/// Offset of the acknowledgment number inside a TCP header.
pub(crate) const TCP_ACK_SEQ_OFF: usize = 8;

/// Offset of the checksum field inside a TCP header.
pub(crate) const TCP_CSUM_OFF: usize = 16;

/// Offset of the data-offset nibble inside a TCP header.
pub(crate) const TCP_DATA_OFF_OFF: usize = 12;

/// Offset of the advertised window inside a TCP header.
pub(crate) const TCP_WINDOW_OFF: usize = 14;

/// Offset of the flags byte inside a TCP header.
pub(crate) const TCP_FLAGS_OFF: usize = 13;

/// TCP FIN flag.
pub(crate) const TCP_FLAG_FIN: u8 = 0x01;

/// TCP PSH flag.
pub(crate) const TCP_FLAG_PSH: u8 = 0x08;

/// TCP ACK flag.
pub(crate) const TCP_FLAG_ACK: u8 = 0x10;

/// TCP CWR flag, which only the first segment of an ECN GSO packet keeps.
pub(crate) const TCP_FLAG_CWR: u8 = 0x80;

/// Smallest TCP header, without options.
pub(crate) const TCP_MIN_HDR: usize = 20;

/// Largest TCP header, with the maximum option list.
pub(crate) const TCP_MAX_HDR: usize = 60;

/// UDP header length, without options.
pub(crate) const UDP_HDR: usize = 8;

/// Offset of the length field inside a UDP header.
pub(crate) const UDP_LEN_OFF: usize = 4;

/// Offset of the checksum field inside a UDP header.
pub(crate) const UDP_CSUM_OFF: usize = 6;

/// Checksum field offset inside the transport header of `proto`.
pub(crate) const fn csum_off(proto: u8) -> Option<usize> {
  match proto {
    PROTO_TCP => Some(TCP_CSUM_OFF),
    PROTO_UDP => Some(UDP_CSUM_OFF),
    _ => None,
  }
}

/// Writes a big-endian `u16` at `at`.
#[inline]
pub(crate) fn put_be_u16(buf: &mut [u8], at: usize, val: u16) {
  buf[at..at + 2].copy_from_slice(&val.to_be_bytes());
}

/// Transport header length of `proto` inside `payload`.
///
/// `l4_len` is the transport length the IPv6 header declares. TCP derives its
/// length from the data-offset nibble; UDP compares the length field with
/// `l4_len`, so a packet copied into a larger buffer is still valid and one
/// whose two length fields disagree is not.
#[inline]
pub(crate) fn l4_hdr_len(payload: &[u8], l4_len: usize, proto: u8) -> Option<usize> {
  match proto {
    PROTO_TCP => tcp_hdr_len(payload),
    PROTO_UDP => udp_hdr_len_in(payload, l4_len),
    _ => None,
  }
}

/// TCP header length decoded from the data-offset nibble.
///
/// Returns `None` when the nibble byte is missing, the decoded length leaves
/// the 20..=60 bound, or the packet is shorter than the declared header.
#[inline]
pub(crate) fn tcp_hdr_len(payload: &[u8]) -> Option<usize> {
  let off = *payload.get(IPV6_HDR_LEN + TCP_DATA_OFF_OFF)?;
  let hdr_len = usize::from(off >> 4) * 4;
  if !(TCP_MIN_HDR..=TCP_MAX_HDR).contains(&hdr_len) || payload.len() < IPV6_HDR_LEN + hdr_len {
    return None;
  }
  Some(hdr_len)
}

/// UDP header length, requiring the length field to equal `l4_len`.
///
/// A caller that parsed the IPv6 header compares against the length that header
/// declares, not against how many bytes the slice happens to hold: a packet
/// copied into a larger buffer is still valid, and one whose two length fields
/// disagree is not.
#[inline]
pub(crate) fn udp_hdr_len_in(payload: &[u8], l4_len: usize) -> Option<usize> {
  let at = IPV6_HDR_LEN + UDP_LEN_OFF;
  let slot = payload.get(at..at + 2)?;
  let udp_len = usize::from(u16::from_be_bytes([slot[0], slot[1]]));
  if udp_len != l4_len || udp_len < UDP_HDR {
    return None;
  }
  payload.get(IPV6_HDR_LEN..IPV6_HDR_LEN + udp_len)?;
  Some(UDP_HDR)
}

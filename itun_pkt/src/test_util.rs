//! Deterministic IPv6 packet construction and the echo transform shared by
//! tests, examples and the benchmark suite.
//!
//! Every builder writes a complete, checksum-correct packet so both the
//! generated inputs and the echoed outputs are wire-valid and reproducible.
//! The module ships behind the `test-util` feature so release builds carry
//! none of it.

use std::net::Ipv6Addr;

use crate::{
  IPV6_HDR_LEN, Ipv6View, PROTO_TCP, PROTO_UDP, fill_l4_csum,
  wire::{
    DST_OFF, FLOW_OFF, HOP_LIMIT_OFF, NEXT_HDR_OFF, PAYLOAD_LEN_OFF, SRC_OFF, TC_LOW_MASK,
    TCP_DATA_OFF_OFF, TCP_FLAGS_OFF, TCP_MIN_HDR, TCP_SEQ_OFF, TCP_WINDOW_OFF, UDP_HDR,
    UDP_LEN_OFF, VERSION_6, csum_off, put_be_u16,
  },
};

/// Hop limit written into generated packets and echoes.
const HOP_LIMIT: u8 = 64;

/// TCP data offset spelling a 20-byte header.
const TCP_DATA_OFF: u8 = 5 << 4;

/// Advertised TCP window.
const TCP_WINDOW: u16 = 65535;

/// Writes a common IPv6 header into `pkt`.
fn put_ipv6_hdr(pkt: &mut [u8], proto: u8, src: Ipv6Addr, dst: Ipv6Addr, l4_len: u16) {
  pkt[0] = VERSION_6;
  put_be_u16(pkt, PAYLOAD_LEN_OFF, l4_len);
  pkt[NEXT_HDR_OFF] = proto;
  pkt[HOP_LIMIT_OFF] = HOP_LIMIT;
  pkt[SRC_OFF..DST_OFF].copy_from_slice(&src.octets());
  pkt[DST_OFF..IPV6_HDR_LEN].copy_from_slice(&dst.octets());
}

/// Builds a checksum-correct IPv6/UDP packet with a zero flow label.
pub fn udp6(src: Ipv6Addr, dst: Ipv6Addr, sport: u16, dport: u16, payload: &[u8]) -> Vec<u8> {
  udp6_flow(src, dst, 0, sport, dport, payload)
}

/// Builds a checksum-correct IPv6/UDP packet with an explicit flow label.
pub fn udp6_flow(
  src: Ipv6Addr,
  dst: Ipv6Addr,
  flow: u32,
  sport: u16,
  dport: u16,
  payload: &[u8],
) -> Vec<u8> {
  let l4_len = u16::try_from(UDP_HDR + payload.len()).expect("UDP payload fits the length field");
  let mut pkt = vec![0_u8; IPV6_HDR_LEN + usize::from(l4_len)];
  put_ipv6_hdr(&mut pkt, PROTO_UDP, src, dst, l4_len);
  // Version and traffic class stay fixed; the caller's flow label takes over
  // the low 20 bits of the first word.
  pkt[1] = (pkt[1] & !TC_LOW_MASK) | ((flow >> 16) as u8 & TC_LOW_MASK);
  put_be_u16(&mut pkt, FLOW_OFF, flow as u16);
  let l4 = &mut pkt[IPV6_HDR_LEN..];
  l4[0..2].copy_from_slice(&sport.to_be_bytes());
  l4[2..4].copy_from_slice(&dport.to_be_bytes());
  put_be_u16(l4, UDP_LEN_OFF, l4_len);
  l4[UDP_HDR..].copy_from_slice(payload);
  fill_l4_csum(&mut pkt);
  pkt
}

/// Builds a checksum-correct IPv6/TCP packet.
#[expect(
  clippy::too_many_arguments,
  reason = "the builder mirrors the TCP header fields one argument at a time"
)]
pub fn tcp6(
  src: Ipv6Addr,
  dst: Ipv6Addr,
  sport: u16,
  dport: u16,
  seq: u32,
  flags: u8,
  payload: &[u8],
) -> Vec<u8> {
  let l4_len =
    u16::try_from(TCP_MIN_HDR + payload.len()).expect("TCP payload fits the length field");
  let mut pkt = vec![0_u8; IPV6_HDR_LEN + usize::from(l4_len)];
  put_ipv6_hdr(&mut pkt, PROTO_TCP, src, dst, l4_len);
  let l4 = &mut pkt[IPV6_HDR_LEN..];
  l4[0..2].copy_from_slice(&sport.to_be_bytes());
  l4[2..4].copy_from_slice(&dport.to_be_bytes());
  l4[TCP_SEQ_OFF..TCP_SEQ_OFF + 4].copy_from_slice(&seq.to_be_bytes());
  l4[TCP_DATA_OFF_OFF] = TCP_DATA_OFF;
  l4[TCP_FLAGS_OFF] = flags;
  put_be_u16(l4, TCP_WINDOW_OFF, TCP_WINDOW);
  l4[TCP_MIN_HDR..].copy_from_slice(payload);
  fill_l4_csum(&mut pkt);
  pkt
}

/// Swaps the addresses and transport ports of a TCP/UDP over IPv6 packet and
/// recomputes its checksum.
///
/// Returns `false` without touching the packet when it is not a well-formed
/// TCP/UDP packet that [`fill_l4_csum`] can rewrite.
pub fn echo_swap(pkt: &mut [u8]) -> bool {
  let Some(view) = Ipv6View::parse(pkt) else {
    return false;
  };
  let proto = view.next_hdr();
  if !matches!(proto, PROTO_TCP | PROTO_UDP) || pkt.len() < IPV6_HDR_LEN + 4 {
    return false;
  }
  // The checksum field must sit inside the declared transport bytes, so a
  // rejected echo really did leave the packet untouched.
  let Some(csum_off) = csum_off(proto) else {
    return false;
  };
  if usize::from(view.payload_len()) < csum_off + 2 {
    return false;
  }
  // The header region the swap touches is saved first, so a checksum that
  // cannot be rebuilt leaves the packet exactly as it arrived.
  let mut saved = [0_u8; DST_OFF + 16];
  saved.copy_from_slice(&pkt[..DST_OFF + 16]);
  let saved_port = [
    pkt[IPV6_HDR_LEN],
    pkt[IPV6_HDR_LEN + 1],
    pkt[IPV6_HDR_LEN + 2],
    pkt[IPV6_HDR_LEN + 3],
  ];
  {
    let (head, tail) = pkt.split_at_mut(DST_OFF);
    head[SRC_OFF..DST_OFF].swap_with_slice(&mut tail[..16]);
  }
  {
    let port_at = IPV6_HDR_LEN;
    let (left, right) = pkt.split_at_mut(port_at + 2);
    left[port_at..port_at + 2].swap_with_slice(&mut right[..2]);
  }
  pkt[HOP_LIMIT_OFF] = HOP_LIMIT;
  if fill_l4_csum(pkt) {
    return true;
  }
  pkt[..DST_OFF + 16].copy_from_slice(&saved);
  // Both ports, because the swap exchanged the pair and restoring only the
  // source would leave the destination holding the source's value.
  pkt[IPV6_HDR_LEN..IPV6_HDR_LEN + 4].copy_from_slice(&saved_port);
  false
}

//! Fixed IPv6 header parsing and operating-system noise filtering.
//!
//! The crate carries IPv6 packets without an Ethernet frame, so the fixed
//! header always starts at offset zero. Parsing is one bounds check over the
//! declared payload length; every field is then read in place from the borrowed
//! slice.

use core::hash::Hasher;

use ihash::IHasher;

use crate::wire::{
  DST_OFF, FLOW_OFF, NEXT_HDR_OFF, PAYLOAD_LEN_OFF, SRC_OFF, TC_LOW_MASK, TC_LOW_OFF, VERSION_6,
  VERSION_MASK,
};

/// Length of the fixed IPv6 header, in bytes.
pub const IPV6_HDR_LEN: usize = 40;

/// Next-header value of TCP.
pub const PROTO_TCP: u8 = 6;

/// Next-header value of UDP.
pub const PROTO_UDP: u8 = 17;

/// Next-header value of ICMPv6.
pub const PROTO_ICMPV6: u8 = 58;

/// Next-header value of SCTP.
const PROTO_SCTP: u8 = 132;

/// Bytes of a transport source/destination port pair.
const PORT_PAIR_LEN: usize = 4;

/// First byte of a multicast address (`ff00::/8`).
const MULTICAST_FIRST: u8 = 0xff;

/// First byte of a link-local address (`fe80::/10`).
const LINK_LOCAL_FIRST: u8 = 0xfe;

/// Second byte of `fe80::/10`, after the `/10` mask.
const LINK_LOCAL_SECOND: u8 = 0x80;

/// Mask of the `/10` half of the second link-local byte.
const LINK_LOCAL_MASK: u8 = 0xc0;

/// Zero-copy view of one fixed IPv6 packet.
///
/// [`Ipv6View::parse`] accepts a buffer whose bytes hold at least the declared
/// payload, and the view borrows exactly that prefix. A header with an
/// extension header leaves [`Ipv6View::src_port`] and [`Ipv6View::dst_port`] at
/// `None`, because reaching the transport header would need a header walk.
#[derive(Clone, Copy, Debug)]
pub struct Ipv6View<'a> {
  /// Fixed header plus the declared payload.
  buf: &'a [u8],
}

impl<'a> Ipv6View<'a> {
  /// Parses the fixed header and checks the declared payload length.
  ///
  /// Returns `None` for a buffer shorter than the fixed header, for a version
  /// other than 6, or when the declared payload runs past the buffer.
  #[inline]
  pub fn parse(buf: &'a [u8]) -> Option<Self> {
    if buf.len() < IPV6_HDR_LEN || buf[0] & VERSION_MASK != VERSION_6 {
      return None;
    }
    let payload_len = usize::from(u16::from_be_bytes([
      buf[PAYLOAD_LEN_OFF],
      buf[PAYLOAD_LEN_OFF + 1],
    ]));
    let end = IPV6_HDR_LEN.checked_add(payload_len)?;
    if end > buf.len() {
      return None;
    }
    Some(Self { buf: &buf[..end] })
  }

  /// Bytes of this packet: fixed header plus declared payload.
  #[inline]
  pub fn as_bytes(&self) -> &'a [u8] {
    self.buf
  }

  /// Source address.
  #[inline]
  pub fn src(&self) -> [u8; 16] {
    let mut addr = [0u8; 16];
    addr.copy_from_slice(&self.buf[SRC_OFF..DST_OFF]);
    addr
  }

  /// Destination address.
  #[inline]
  pub fn dst(&self) -> [u8; 16] {
    let mut addr = [0u8; 16];
    addr.copy_from_slice(&self.buf[DST_OFF..IPV6_HDR_LEN]);
    addr
  }

  /// Next-header value of the fixed header.
  #[inline]
  pub fn next_hdr(&self) -> u8 {
    self.buf[NEXT_HDR_OFF]
  }

  /// Payload length declared by the header.
  #[inline]
  pub fn payload_len(&self) -> u16 {
    u16::from_be_bytes([self.buf[PAYLOAD_LEN_OFF], self.buf[PAYLOAD_LEN_OFF + 1]])
  }

  /// Whether this packet passes `cfg` without copying the destination address.
  #[inline]
  pub fn should_keep(&self, cfg: FilterCfg) -> bool {
    let dst = &self.buf[DST_OFF..IPV6_HDR_LEN];
    if cfg.drop_link_local
      && dst[0] == LINK_LOCAL_FIRST
      && (dst[1] & LINK_LOCAL_MASK) == LINK_LOCAL_SECOND
    {
      return false;
    }
    if cfg.drop_multicast && dst[0] == MULTICAST_FIRST {
      return false;
    }
    true
  }

  /// Hash of the invariant flow tuple: flow label, addresses, next header, and
  /// transport ports when present.
  ///
  /// Excludes per-packet `payload_len`, traffic class, and `hop_limit`, so
  /// datagrams of one flow stay on the same queue regardless of packet size.
  #[inline]
  pub fn flow_hash(&self) -> u32 {
    let next_hdr = self.buf[NEXT_HDR_OFF];
    let port_word = if matches!(next_hdr, PROTO_TCP | PROTO_UDP | PROTO_SCTP) {
      self
        .buf
        .get(IPV6_HDR_LEN..IPV6_HDR_LEN + PORT_PAIR_LEN)
        .map_or(0_u32, |pair| {
          u32::from_ne_bytes([pair[0], pair[1], pair[2], pair[3]])
        })
    } else {
      0
    };
    // The flow label spans the low nibble of byte 1 and bytes 2..4.
    let meta_word = (u64::from(self.buf[TC_LOW_OFF] & TC_LOW_MASK) << 56)
      | (u64::from(self.buf[FLOW_OFF]) << 48)
      | (u64::from(self.buf[FLOW_OFF + 1]) << 40)
      | (u64::from(next_hdr) << 32)
      | u64::from(port_word);
    let mut hasher = IHasher::new();
    for chunk in self.buf[SRC_OFF..IPV6_HDR_LEN].as_chunks::<8>().0 {
      hasher.write_u64(u64::from_ne_bytes(*chunk));
    }
    hasher.write_u64(meta_word);
    hasher.finish() as u32
  }

  /// Source port, or `None` without a directly following TCP/UDP header.
  #[inline]
  pub fn src_port(&self) -> Option<u16> {
    self.port(0)
  }

  /// Destination port, or `None` without a directly following TCP/UDP header.
  #[inline]
  pub fn dst_port(&self) -> Option<u16> {
    self.port(2)
  }

  /// Reads the port at `off` inside a transport header that directly follows
  /// the fixed header.
  #[inline]
  fn port(&self, off: usize) -> Option<u16> {
    if !matches!(self.next_hdr(), PROTO_TCP | PROTO_UDP) {
      return None;
    }
    let at = IPV6_HDR_LEN + off;
    let port = self.buf.get(at..at + 2)?;
    Some(u16::from_be_bytes([port[0], port[1]]))
  }
}

/// Which categories of received noise to drop.
///
/// A packet that is not IPv6 is always dropped; the two flags only widen that
/// rule to link-local and multicast destinations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FilterCfg {
  /// Drop packets whose destination is in `fe80::/10`.
  pub drop_link_local: bool,
  /// Drop packets whose destination is in `ff00::/8`.
  pub drop_multicast: bool,
}

impl FilterCfg {
  /// Drops both link-local and multicast destinations.
  #[inline]
  pub const fn strict() -> Self {
    Self {
      drop_link_local: true,
      drop_multicast: true,
    }
  }
}

/// Whether a received packet should reach a virtual network.
///
/// Filters on the destination address, because that is what decides whether
/// the packet was meant for this host; a link-local source with a routable
/// destination is still useful traffic.
#[inline]
pub fn should_keep(pkt: &[u8], cfg: FilterCfg) -> bool {
  Ipv6View::parse(pkt).is_some_and(|view| view.should_keep(cfg))
}

//! `virtio_net_hdr` framing and GSO descriptor validation.
//!
//! The header is decoded from the queue's headroom on receive and built into a
//! scratch array on transmit, so a packet is never mutated to carry its own
//! framing. GSO metadata comes from a virtual network and is therefore checked
//! before it reaches the kernel.

use itun_pkt::{
  IPV6_HDR_LEN, Ipv6View, PROTO_TCP, PROTO_UDP, PktBuf, UDP_GSO_SEG_MAX, compute_partial_csum,
};
use itun_trait::{GsoKind, PktMeta, Result as TunResult, TunError, TunPkt};

/// Bytes of the Linux `virtio_net_hdr` without the mergeable receive extension.
pub(crate) const VIRTIO_NET_HDR_LEN: usize = 10;

/// The header asks the device to complete a partial layer-4 checksum.
pub(crate) const VIRTIO_NET_HDR_F_NEEDS_CSUM: u8 = 1;

/// GSO type of an IPv6 TCP segment.
const VIRTIO_NET_HDR_GSO_TCPV6: u8 = 4;

/// GSO type of an IPv4 or IPv6 UDP datagram.
pub(crate) const VIRTIO_NET_HDR_GSO_UDP_L4: u8 = 5;

/// Bit Linux ORs into a TCP GSO type when ECN is active.
const VIRTIO_NET_HDR_GSO_ECN: u8 = 0x80;

/// Offset of the datagram length inside a UDP header.
const UDP_LEN_OFF: usize = 4;

/// Offset of the checksum field inside a TCP header.
const TCP_CSUM_OFF: u16 = 16;

/// Offset of the checksum field inside a UDP header.
const UDP_CSUM_OFF: u16 = 6;

/// Offset of the data-offset nibble inside a TCP header.
const TCP_DATA_OFF: usize = 12;

/// Smallest TCP header, without options.
const TCP_MIN_HDR: usize = 20;

/// Largest TCP header, with the maximum option list.
const TCP_MAX_HDR: usize = 60;

/// UDP header length, without options.
const UDP_HDR_LEN: usize = 8;

/// Decoded `virtio_net_hdr`.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct VirtioHdr {
  /// Offload flags.
  pub(super) flags: u8,
  /// Segmentation type.
  pub(super) gso_type: u8,
  /// Header bytes before the first segment's payload.
  pub(super) hdr_len: u16,
  /// Payload bytes per segment.
  pub(super) gso_size: u16,
  /// Offset of the layer-4 header from the start of the IP packet.
  pub(super) csum_start: u16,
  /// Offset of the checksum field inside the layer-4 header.
  pub(super) csum_offset: u16,
}

impl VirtioHdr {
  /// Decodes the header at the start of `buf`.
  pub(super) fn decode(buf: &[u8]) -> Option<Self> {
    let raw: &[u8; VIRTIO_NET_HDR_LEN] = buf.get(..VIRTIO_NET_HDR_LEN)?.try_into().ok()?;
    Some(Self {
      flags: raw[0],
      gso_type: raw[1],
      hdr_len: u16::from_ne_bytes([raw[2], raw[3]]),
      gso_size: u16::from_ne_bytes([raw[4], raw[5]]),
      csum_start: u16::from_ne_bytes([raw[6], raw[7]]),
      csum_offset: u16::from_ne_bytes([raw[8], raw[9]]),
    })
  }

  /// Writes the header into `out`.
  fn encode(&self, out: &mut [u8; VIRTIO_NET_HDR_LEN]) {
    out[0] = self.flags;
    out[1] = self.gso_type;
    out[2..4].copy_from_slice(&self.hdr_len.to_ne_bytes());
    out[4..6].copy_from_slice(&self.gso_size.to_ne_bytes());
    out[6..8].copy_from_slice(&self.csum_start.to_ne_bytes());
    out[8..10].copy_from_slice(&self.csum_offset.to_ne_bytes());
  }
}

/// Maps a contract offload flavour onto its virtio value.
fn virtio_gso_type(kind: GsoKind) -> u8 {
  match kind {
    GsoKind::None => 0,
    GsoKind::TcpV6 => VIRTIO_NET_HDR_GSO_TCPV6,
    GsoKind::UdpV6 => VIRTIO_NET_HDR_GSO_UDP_L4,
  }
}

/// Maps a virtio segmentation type onto the contract flavour.
///
/// The ECN bit is masked off because it modifies the TCP flavour instead of
/// naming another one. An unknown type returns `None`, so the packet is dropped
/// rather than delivered with a wrong descriptor.
pub(super) fn contract_gso_kind(gso_type: u8) -> Option<GsoKind> {
  match gso_type & !VIRTIO_NET_HDR_GSO_ECN {
    0 => Some(GsoKind::None),
    VIRTIO_NET_HDR_GSO_TCPV6 => Some(GsoKind::TcpV6),
    VIRTIO_NET_HDR_GSO_UDP_L4 => Some(GsoKind::UdpV6),
    _ => None,
  }
}

/// Whether a GSO descriptor may be handed to the kernel as one write.
///
/// The aggregate path enforces the same UDP bound, but a descriptor can also
/// come from a virtual network, so the write boundary checks it again and
/// drops the packet instead of turning one bad descriptor into a failed turn.
pub(super) fn gso_kernel_ok(pkt: &PktBuf) -> bool {
  let meta = pkt.meta();
  if meta.gso_kind == GsoKind::None {
    return true;
  }
  // The kernel reserves this value for "segment by fragments" and rejects it.
  if meta.gso_size == 0 || meta.gso_size == u16::MAX {
    return false;
  }
  if meta.gso_kind != GsoKind::UdpV6 {
    return true;
  }
  let payload = pkt.payload();
  let Some(view) = Ipv6View::parse(payload) else {
    return false;
  };
  if view.next_hdr() != PROTO_UDP || view.as_bytes().len() != payload.len() {
    return false;
  }
  let Some(data_len) = payload.len().checked_sub(IPV6_HDR_LEN + UDP_HDR_LEN) else {
    return false;
  };
  if data_len > usize::from(meta.gso_size) * UDP_GSO_SEG_MAX {
    return false;
  }
  // The kernel derives each segment's length from this field; a disagreement
  // would produce correct-looking segments with wrong checksums.
  let udp_len = payload
    .get(IPV6_HDR_LEN + UDP_LEN_OFF..IPV6_HDR_LEN + UDP_LEN_OFF + 2)
    .and_then(|bytes| <[u8; 2]>::try_from(bytes).ok())
    .map(u16::from_be_bytes);
  udp_len == Some(view.payload_len())
}

/// Encodes the packet descriptor into the scratch header `writev` frames.
///
/// A GSO packet whose descriptor still holds a complete checksum is converted
/// to a partial one, because the kernel expects the checksum field to start
/// from the IPv6 pseudo-header sum for every segment it builds. The payload
/// may be patched in place with the pseudo-header sum, but the packet length
/// and head pointers never move.
pub(super) fn virtio_scratch(
  meta: PktMeta,
  payload: &mut [u8],
  out: &mut [u8; VIRTIO_NET_HDR_LEN],
) -> TunResult<()> {
  let gso = meta.gso_kind != GsoKind::None;
  let mut hdr = VirtioHdr {
    gso_type: virtio_gso_type(meta.gso_kind),
    gso_size: if gso { meta.gso_size } else { 0 },
    ..VirtioHdr::default()
  };
  if gso || meta.needs_csum {
    // The descriptor came from the peer's own virtio header, so it is checked
    // before it is trusted: a start that does not name the transport header
    // would make the kernel compute the checksum at an offset this code did not
    // seed, and the packet would arrive corrupted with no error anywhere.
    let csum_start = match meta.csum_start {
      0 => IPV6_HDR_LEN as u16,
      start if usize::from(start) == IPV6_HDR_LEN => start,
      _ => return Err(TunError::NotSupported),
    };
    let Some(view) = Ipv6View::parse(payload) else {
      return Err(TunError::NotSupported);
    };
    // The kernel segments by the header's declared length, so a packet whose
    // buffer is longer would get a pseudo-header sum for a length it does not
    // carry; the batch path rejects that case, so this one does too.
    if view.as_bytes().len() != payload.len() {
      return Err(TunError::NotSupported);
    }
    let proto = view.next_hdr();
    // The offload flavour and the header have to agree: the kernel segments by
    // the flavour, so a descriptor that names UDP for a TCP payload would make
    // it cut the packet in the middle of the TCP header.
    let want_proto = match meta.gso_kind {
      GsoKind::TcpV6 => PROTO_TCP,
      GsoKind::UdpV6 => PROTO_UDP,
      GsoKind::None => proto,
    };
    if proto != want_proto {
      return Err(TunError::NotSupported);
    }
    let csum_offset = match meta.gso_kind {
      // The kernel derives each segment's checksum slot from the offload
      // flavour, so the offset is taken from the flavour too; trusting a
      // descriptor that disagrees would write the checksum inside a header
      // field and corrupt every forwarded segment.
      GsoKind::TcpV6 => TCP_CSUM_OFF,
      GsoKind::UdpV6 => UDP_CSUM_OFF,
      // For plain checksum offload, one byte decides the default slot. A
      // non-zero hint is accepted only when it names the same slot: an
      // arbitrary offset would make the kernel write the checksum over some
      // other header field, which corrupts the packet with no error anywhere.
      GsoKind::None => {
        let derived = match proto {
          PROTO_TCP => TCP_CSUM_OFF,
          PROTO_UDP => UDP_CSUM_OFF,
          // Only the two offloaded transports have a checksum slot to frame;
          // anything else is noise the kernel would reject anyway.
          _ => return Err(TunError::NotSupported),
        };
        if meta.csum_offset != 0 && meta.csum_offset != derived {
          return Err(TunError::NotSupported);
        }
        derived
      }
    };
    // Copy the pseudo-header inputs out of the view first, so the immutable
    // borrow ends before the checksum field is patched in place.
    let src = view.src();
    let dst = view.dst();
    let l4_len = view.payload_len();
    let at = usize::from(csum_start) + usize::from(csum_offset);
    let Some(slot) = payload.get_mut(at..at + 2) else {
      return Err(TunError::NotSupported);
    };
    // `needs_csum` says the field does not hold a usable checksum, so the
    // pseudo-header sum is always rebuilt here instead of trusting whatever
    // the caller left in the two bytes.
    slot.copy_from_slice(&compute_partial_csum(&src, &dst, l4_len, proto).to_be_bytes());
    hdr.csum_start = csum_start;
    hdr.csum_offset = csum_offset;
    // The kernel only reads the checksum fields while this flag is set, for
    // plain checksum offload and for GSO segmentation alike.
    hdr.flags = VIRTIO_NET_HDR_F_NEEDS_CSUM;
    if gso {
      if meta.gso_size == 0 {
        return Err(TunError::NotSupported);
      }
      hdr.hdr_len =
        gso_hdr_len(payload, meta.gso_kind, csum_start).ok_or(TunError::NotSupported)?;
    }
  }
  hdr.encode(out);
  Ok(())
}

/// Layer-4 header length of a GSO super-packet, starting at `at`.
///
/// A malformed TCP data-offset nibble returns `None`; the caller drops the
/// packet rather than handing the kernel a header it would mis-segment.
fn l4_hdr_len(payload: &[u8], kind: GsoKind, at: usize) -> Option<usize> {
  match kind {
    GsoKind::TcpV6 => {
      let data_off = *payload.get(at + TCP_DATA_OFF)?;
      let len = usize::from(data_off >> 4) * 4;
      (TCP_MIN_HDR..=TCP_MAX_HDR).contains(&len).then_some(len)
    }
    GsoKind::UdpV6 => Some(UDP_HDR_LEN),
    GsoKind::None => Some(0),
  }
}

/// Header length the kernel must skip before segment payload begins.
fn gso_hdr_len(payload: &[u8], kind: GsoKind, csum_start: u16) -> Option<u16> {
  let at = usize::from(csum_start);
  let end = at.checked_add(l4_hdr_len(payload, kind, at)?)?;
  // A truncated header must not hand the kernel a header length past the end
  // of the packet it is about to segment.
  if end > payload.len() {
    return None;
  }
  u16::try_from(end).ok()
}

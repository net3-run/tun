//! Test-only surface for the integration tests of this crate.
//!
//! Thin wrappers over the private netlink wire-format helpers and the queue
//! scratch constants, so `tests/main.rs` can exercise encode and decode paths
//! without reaching into module internals. Ships behind the `test-util`
//! feature so release builds carry none of it.

use itun_trait::{Ipv6Cidr, Ipv6Route};

use crate::{
  Result,
  netlink::{
    AttrIter, FrameIter, IFA_F_NODAD, IFA_FLAGS, IFADDR_MSG_LEN, NLM_F_DUMP_INTR, NLMSG_DONE,
    NLMSG_HDR_LEN, NlSock, RTM_NEWADDR, RTM_NEWROUTE, addr_body, encode_msg,
    parse_addr as nl_parse_addr, parse_route as nl_parse_route, route_body,
  },
  queue::{VIRTIO_NET_HDR_F_NEEDS_CSUM, VIRTIO_NET_HDR_GSO_UDP_L4, VIRTIO_NET_HDR_LEN},
};

/// Message type of a dump terminator.
pub const DONE_MSG_TY: u16 = NLMSG_DONE;

/// `NLM_F_DUMP_INTR` flag a dump that had to restart carries.
pub const DUMP_INTR_FLAG: u16 = NLM_F_DUMP_INTR;

/// One netlink frame or attribute: kind paired with its payload.
pub type Tlv = (u16, Vec<u8>);

/// Builds one RTM_NEWADDR request frame with the body the control plane sends.
pub fn addr_frame(seq: u32, if_idx: u32, cidr: Ipv6Cidr, nodad: bool) -> Result<Vec<u8>> {
  let body = addr_body(if_idx, cidr, nodad)?;
  encode_msg(RTM_NEWADDR, 0, seq, &body)
}

/// Builds one RTM_NEWROUTE request frame with the body the control plane sends.
pub fn route_frame(seq: u32, if_idx: u32, route: &Ipv6Route) -> Result<Vec<u8>> {
  let body = route_body(if_idx, route)?;
  encode_msg(RTM_NEWROUTE, 0, seq, &body)
}

/// Builds one message of an arbitrary type and flags.
pub fn msg_frame(ty: u16, flags: u16, seq: u32, body: &[u8]) -> Result<Vec<u8>> {
  encode_msg(ty, flags, seq, body)
}

/// Decodes `(len, ty, seq, flags)` of the first frame in `raw`.
pub fn header_words(raw: &[u8]) -> Option<(u32, u16, u32, u16)> {
  let frame = FrameIter::new(raw).next()?.ok()?;
  Some((
    u32::try_from(frame.hdr.len()).ok()?,
    frame.ty,
    frame.seq(),
    frame.flags(),
  ))
}

/// Dumps the live IPv6 address table of `if_idx` over netlink.
///
/// The dump needs no privilege, so a test can prove the kernel answers at all
/// without opening a device.
pub fn dump_addr_live(if_idx: u32) -> Result<Vec<Ipv6Cidr>> {
  NlSock::new()?.addr_li(if_idx)
}

/// Dumps the live IPv6 route table of `if_idx` over netlink.
pub fn dump_route_live(if_idx: u32) -> Result<Vec<Ipv6Route>> {
  NlSock::new()?.route_li(if_idx)
}

/// Decodes the first frame of `raw`, returning `(type, payload)`.
///
/// `None` means no frame is present; `Some(Err(..))` means the frame is
/// malformed and the walk stopped.
pub fn first_frame(raw: &[u8]) -> Option<Result<Tlv>> {
  FrameIter::new(raw)
    .next()
    .map(|frame| frame.map(|frame| (frame.ty, frame.payload.to_vec())))
}

/// Walks every attribute of one frame payload as `(kind, value)` pairs.
///
/// A malformed attribute fails the whole walk, mirroring how the control plane
/// rejects a datagram with a damaged tail.
pub fn attr_li(payload: &[u8]) -> Result<Vec<Tlv>> {
  AttrIter::new(payload)
    .map(|attr| attr.map(|(kind, value)| (kind, value.to_vec())))
    .collect()
}

/// Parses the fixed header of one RTM_NEWADDR payload.
pub fn parse_addr(payload: &[u8]) -> Option<(u32, Ipv6Cidr)> {
  nl_parse_addr(payload)
}

/// Parses the fixed header of one RTM_NEWROUTE payload.
pub fn parse_route(payload: &[u8]) -> Option<(u32, Ipv6Route)> {
  nl_parse_route(payload)
}

/// Attribute kind carrying the interface address flags.
pub const ATTR_FLAGS: u16 = IFA_FLAGS;

/// Value of the duplicate-address-detection suppression flag.
pub const NODAD: u32 = IFA_F_NODAD;

/// Message type of an address request.
pub const ADDR_MSG_TY: u16 = RTM_NEWADDR;

/// Bytes of the fixed netlink message header.
pub const NLMSG_HDR_BYTE: usize = NLMSG_HDR_LEN;

/// Bytes of the fixed `ifaddrmsg` header.
pub const IFADDR_MSG_BYTE: usize = IFADDR_MSG_LEN;

/// Bytes of the ten-byte Linux `virtio_net_hdr`.
pub const VIRTIO_HDR_BYTE: usize = VIRTIO_NET_HDR_LEN;

/// Virtio flag asking the device to complete a partial checksum.
pub const NEEDS_CSUM_FLAG: u8 = VIRTIO_NET_HDR_F_NEEDS_CSUM;

/// Virtio segmentation type of a UDP datagram.
pub const GSO_UDP_L4: u8 = VIRTIO_NET_HDR_GSO_UDP_L4;

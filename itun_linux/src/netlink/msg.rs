//! `nlmsghdr`/`nlattr` framing codec shared by the request builders and the
//! dump parsers.

use std::{iter::repeat_n, net::Ipv6Addr};

use crate::{Error, Result};

/// Bytes of one `nlmsghdr`.
pub(crate) const NLMSG_HDR_LEN: usize = 16;

/// Bytes of one `nlattr` header.
const NLA_HDR_LEN: usize = 4;

/// Mask that strips the `NLA_F_*` flag bits from an attribute type.
const NLA_TYPE_MASK: u16 = 0x3fff;

/// Kernel acknowledgement or error reply.
pub(crate) const NLMSG_ERROR: u16 = 2;

/// End of a dump.
pub(crate) const NLMSG_DONE: u16 = 3;

/// Request flag.
pub(crate) const NLM_F_REQUEST: u16 = 0x01;

/// Ask the kernel to acknowledge the request.
pub(crate) const NLM_F_ACK: u16 = 0x04;

/// Fail when the object already exists.
pub(crate) const NLM_F_EXCL: u16 = 0x200;

/// Create the object if it is absent.
pub(crate) const NLM_F_CREATE: u16 = 0x400;

/// Dump the whole table.
pub(crate) const NLM_F_DUMP: u16 = 0x300;

/// `NLM_F_DUMP_INTR` of `netlink.h`, set on the messages a dump sent after it
/// had to restart; the terminator carries it too.
pub(crate) const NLM_F_DUMP_INTR: u16 = 0x10;

/// Absolute errno of a `nlmsgerr` status, which the kernel sends negated.
pub(crate) fn errno(code: i32) -> i32 {
  code.wrapping_abs()
}

/// Round `len` up to the four-byte netlink alignment.
fn align4(len: usize) -> Option<usize> {
  len.checked_add(3).map(|len| len & !3)
}

/// Reads a native-endian `u16`.
pub(crate) fn read_u16(raw: &[u8]) -> Option<u16> {
  raw.get(..2)?.try_into().ok().map(u16::from_ne_bytes)
}

/// Reads a native-endian `u32`.
pub(crate) fn read_u32(raw: &[u8]) -> Option<u32> {
  raw.get(..4)?.try_into().ok().map(u32::from_ne_bytes)
}

/// Reads a native-endian `i32`.
pub(crate) fn read_i32(raw: &[u8]) -> Option<i32> {
  raw.get(..4)?.try_into().ok().map(i32::from_ne_bytes)
}

/// Reads a 16-byte IPv6 address attribute.
pub(crate) fn read_v6(raw: &[u8]) -> Option<Ipv6Addr> {
  Some(Ipv6Addr::from(<[u8; 16]>::try_from(raw).ok()?))
}

/// Encodes one complete netlink message around `body`.
pub(crate) fn encode_msg(ty: u16, flags: u16, seq: u32, body: &[u8]) -> Result<Vec<u8>> {
  let len = NLMSG_HDR_LEN
    .checked_add(body.len())
    .ok_or(Error::Netlink)?;
  let len = u32::try_from(len).map_err(|_| Error::Netlink)?;
  let mut out = Vec::with_capacity(len as usize);
  out.extend_from_slice(&len.to_ne_bytes());
  out.extend_from_slice(&ty.to_ne_bytes());
  out.extend_from_slice(&flags.to_ne_bytes());
  out.extend_from_slice(&seq.to_ne_bytes());
  out.extend_from_slice(&0_u32.to_ne_bytes());
  out.extend_from_slice(body);
  Ok(out)
}

/// Appends one aligned attribute.
pub(crate) fn put_attr(out: &mut Vec<u8>, kind: u16, value: &[u8]) -> Result<()> {
  let len = NLA_HDR_LEN.checked_add(value.len()).ok_or(Error::Netlink)?;
  let len = u16::try_from(len).map_err(|_| Error::Netlink)?;
  out.extend_from_slice(&len.to_ne_bytes());
  out.extend_from_slice(&kind.to_ne_bytes());
  out.extend_from_slice(value);
  let pad = (4 - (len as usize & 3)) & 3;
  out.extend(repeat_n(0, pad));
  Ok(())
}

/// One decoded netlink message header.
pub(crate) struct Frame<'a> {
  /// Message header bytes, so sequence and flags stay readable.
  pub(crate) hdr: &'a [u8],
  /// Message type.
  pub(crate) ty: u16,
  /// Body after the fixed header.
  pub(crate) payload: &'a [u8],
}

/// Iterator over the messages of one received datagram.
pub(crate) struct FrameIter<'a> {
  /// Unread tail of the datagram.
  rest: &'a [u8],
}

impl<'a> FrameIter<'a> {
  /// Starts a walk over `raw`.
  pub(crate) fn new(raw: &'a [u8]) -> Self {
    Self { rest: raw }
  }
}

impl Frame<'_> {
  /// Sequence number the request carried.
  ///
  /// The field sits after the length, type and flags words of `nlmsghdr`. A
  /// header too short to hold it reads as zero instead of panicking, because a
  /// later builder could hand in a shorter slice.
  #[inline]
  pub(crate) fn seq(&self) -> u32 {
    self.hdr.get(8..).and_then(read_u32).unwrap_or(0)
  }

  /// Message flags, which carry `NLM_F_DUMP_INTR` on an interrupted dump.
  #[inline]
  pub(crate) fn flags(&self) -> u16 {
    self.hdr.get(6..).and_then(read_u16).unwrap_or(0)
  }
}

impl<'a> Iterator for FrameIter<'a> {
  type Item = Result<Frame<'a>>;

  fn next(&mut self) -> Option<Self::Item> {
    if self.rest.is_empty() {
      return None;
    }
    let Some(len) = read_u32(self.rest).map(|len| len as usize) else {
      self.rest = &[];
      return Some(Err(Error::Netlink));
    };
    if len < NLMSG_HDR_LEN || len > self.rest.len() {
      self.rest = &[];
      return Some(Err(Error::Netlink));
    }
    let Some(ty) = read_u16(&self.rest[4..]) else {
      self.rest = &[];
      return Some(Err(Error::Netlink));
    };
    let Some(aligned) = align4(len).filter(|&aligned| aligned <= self.rest.len()) else {
      self.rest = &[];
      return Some(Err(Error::Netlink));
    };
    let hdr = &self.rest[..NLMSG_HDR_LEN];
    let payload = &self.rest[NLMSG_HDR_LEN..len];
    self.rest = &self.rest[aligned..];
    Some(Ok(Frame { hdr, ty, payload }))
  }
}

/// Iterator over the attributes of one netlink message.
pub(crate) struct AttrIter<'a> {
  /// Unread tail of the attribute area.
  rest: &'a [u8],
}

impl<'a> AttrIter<'a> {
  /// Starts a walk over `raw`.
  pub(crate) fn new(raw: &'a [u8]) -> Self {
    Self { rest: raw }
  }
}

impl<'a> Iterator for AttrIter<'a> {
  type Item = Result<(u16, &'a [u8])>;

  fn next(&mut self) -> Option<Self::Item> {
    if self.rest.is_empty() {
      return None;
    }
    let Some(len) = read_u16(self.rest).map(|len| len as usize) else {
      self.rest = &[];
      return Some(Err(Error::Netlink));
    };
    if len < NLA_HDR_LEN || len > self.rest.len() {
      self.rest = &[];
      return Some(Err(Error::Netlink));
    }
    let Some(kind) = read_u16(&self.rest[2..]) else {
      self.rest = &[];
      return Some(Err(Error::Netlink));
    };
    // A trailing attribute may omit its padding inside one datagram.
    let aligned = align4(len).unwrap_or(len).min(self.rest.len());
    let value = &self.rest[NLA_HDR_LEN..len];
    self.rest = &self.rest[aligned..];
    Some(Ok((kind & NLA_TYPE_MASK, value)))
  }
}

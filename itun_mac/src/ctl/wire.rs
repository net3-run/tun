//! Byte layout of a Darwin `PF_ROUTE` IPv6 route message.
//!
//! The encoder compiles on every platform so its byte layout can be tested
//! without a Darwin host; every libc-backed assertion is Darwin-only.

use core::mem::{offset_of, size_of};

use itun_trait::Ipv6Route;

/// Length of the Darwin `rt_msghdr` prefix of a route message.
pub const RT_MSG_HDR_LEN: usize = size_of::<RtMsgHdr>();

/// Length of one encoded `sockaddr_in6`.
pub const SOCKADDR_IN6_LEN: usize = size_of::<SockAddrIn6>();

/// Length of one encoded `sockaddr_dl`.
pub const SOCKADDR_DL_LEN: usize = size_of::<SockAddrDl>();

/// `IFT_OTHER` of `net/if_types.h`, the link type XNU reports for utun.
const IFT_OTHER: u8 = 1;

/// Byte alignment of one sockaddr inside a `PF_ROUTE` message.
///
/// The kernel's `rt_xaddrs` walks the sockaddr list in 4-byte steps
/// (`ROUNDUP32`), so a 28-byte `sockaddr_in6` is followed by the next sockaddr
/// 28 bytes later; the natural pointer width must not leak into the wire
/// format.
const ROUTE_ADDR_ALIGN: usize = 4;

/// Darwin `AF_INET6`.
const AF_INET6: u8 = 30;

/// Darwin `AF_LINK`.
const AF_LINK: u8 = 18;

/// `RTM_VERSION` of `net/route.h`.
const RTM_VERSION: u8 = 5;

/// `RTF_UP` of `net/route.h`.
const RTF_UP: i32 = 0x1;

/// `RTF_STATIC` of `net/route.h`.
const RTF_STATIC: i32 = 0x800;

/// `RTA_DST` of `net/route.h`.
const RTA_DST: i32 = 0x1;

/// `RTA_GATEWAY` of `net/route.h`.
const RTA_GATEWAY: i32 = 0x2;

/// `RTA_IFA` of `net/route.h`, the address the route prefers as its source.
const RTA_IFA: i32 = 0x20;

/// `RTA_NETMASK` of `net/route.h`.
const RTA_NETMASK: i32 = 0x4;

/// Darwin `RTM_ADD`, the `rtm_type` of a route insertion.
const RTM_ADD: u8 = 1;

/// Darwin `RTM_DELETE`, the `rtm_type` of a route removal.
const RTM_DELETE: u8 = 2;

/// Route operation encoded by [`encode_route`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteOp {
  /// Install a route.
  Add,
  /// Remove a route.
  Del,
}

impl RouteOp {
  /// `rtm_type` value of this operation.
  #[inline]
  const fn rtm_type(self) -> u8 {
    match self {
      Self::Add => RTM_ADD,
      Self::Del => RTM_DELETE,
    }
  }
}

/// Darwin `struct rt_metrics`, carried zeroed by a route message.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RtMetrics {
  /// Locks on the metric fields.
  rmx_locks: u32,
  /// Path MTU.
  rmx_mtu: u32,
  /// Hop count.
  rmx_hopcount: u32,
  /// Expiry time.
  rmx_expire: i32,
  /// Receive pipe size.
  rmx_recvpipe: u32,
  /// Send pipe size.
  rmx_sendpipe: u32,
  /// Slow-start threshold.
  rmx_ssthresh: u32,
  /// Round-trip time.
  rmx_rtt: u32,
  /// Round-trip time variance.
  rmx_rttvar: u32,
  /// Packets sent.
  rmx_pksent: u32,
  /// Route state.
  rmx_state: u32,
  /// Reserved padding.
  rmx_filler: [u32; 3],
}

/// Darwin `struct rt_msghdr`, the header of a route message.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RtMsgHdr {
  /// Total message length.
  rtm_msglen: u16,
  /// `RTM_VERSION`.
  rtm_version: u8,
  /// Message type, `RTM_ADD` or `RTM_DELETE`.
  rtm_type: u8,
  /// Associated interface index.
  rtm_index: u16,
  /// Route flags.
  rtm_flags: i32,
  /// Bitmask of the addresses that follow.
  rtm_addrs: i32,
  /// Sending process id.
  rtm_pid: i32,
  /// Sequence number.
  rtm_seq: i32,
  /// Error reported for this request.
  rtm_errno: i32,
  /// Last use.
  rtm_use: i32,
  /// Metric fields that are initialized.
  rtm_inits: u32,
  /// Route metrics.
  rtm_rmx: RtMetrics,
}

/// Darwin `struct sockaddr_in6`.
#[repr(C)]
#[derive(Clone, Copy)]
struct SockAddrIn6 {
  /// Structure length.
  len: u8,
  /// Address family, [`AF_INET6`].
  family: u8,
  /// Transport port.
  port: u16,
  /// Flow information.
  flowinfo: u32,
  /// Address bytes.
  addr: [u8; 16],
  /// Scope identifier.
  scope_id: u32,
}

/// Darwin `struct sockaddr_dl`, used to name the outgoing interface.
#[repr(C)]
#[derive(Clone, Copy)]
struct SockAddrDl {
  /// Structure length.
  len: u8,
  /// Address family, [`AF_LINK`].
  family: u8,
  /// Interface index.
  index: u16,
  /// Link type.
  kind: u8,
  /// Name length.
  name_len: u8,
  /// Address length.
  addr_len: u8,
  /// Selector length.
  sel_len: u8,
  /// Link-layer data.
  data: [u8; 12],
}

/// Encodes one `RTM_ADD` or `RTM_DELETE` IPv6 route message.
///
/// The message always names the destination prefix, its netmask and the
/// outgoing interface as a link-level gateway, which is the BSD `-interface`
/// route shape `route(8)` uses; `RTM_ADD` without any gateway is rejected by
/// the kernel outright. A [`Ipv6Route::pref_src`] adds an `RTA_IFA` address,
/// the BSD way to pin a route's preferred source, matching the Linux
/// `RTA_PREFSRC` meaning. Unlike Linux, the kernel silently keeps the system
/// default when that address is not currently assigned to any interface
/// (`rt_setif` reports nothing), so a caller that needs a hard failure should
/// check [`itun_trait::TunCtl::addr_li`] first. The route metric has no macOS
/// wire field and is dropped, unlike the Linux `RTA_PRIORITY` encoding.
///
/// Addresses are written in route-header bit order, each padded to
/// `ROUTE_ADDR_ALIGN` bytes exactly as `rt_xaddrs` walks them. Returns the
/// written length, or `None` when `buf` is too short or the interface index
/// does not fit the header field.
#[expect(
  clippy::too_many_arguments,
  reason = "the encoder mirrors the Darwin route header fields one argument at a time"
)]
pub fn encode_route(
  buf: &mut [u8],
  op: RouteOp,
  route: &Ipv6Route,
  if_idx: u32,
  if_name: &str,
  pid: i32,
  seq: i32,
) -> Option<usize> {
  let if_idx = u16::try_from(if_idx).ok()?;
  let node_len = pad_addr(SOCKADDR_IN6_LEN);
  let dl_len = pad_addr(SOCKADDR_DL_LEN);
  // The gateway is always the interface itself, so the route never needs
  // `RTF_GATEWAY`; the preferred source rides in its own `RTA_IFA` slot.
  let gateway_len = dl_len;
  // `route(8)` proves the kernel accepts the shape without an `RTA_IFP`
  // sockaddr and with `rtm_index` left at zero: the link-level gateway alone
  // names the interface.
  let addr_mask =
    RTA_DST | RTA_GATEWAY | RTA_NETMASK | if route.pref_src.is_some() { RTA_IFA } else { 0 };
  let flags = RTF_UP | RTF_STATIC;
  // The netmask sockaddr carries only the meaningful mask bytes. `route(8)`
  // truncates a `/0` mask to a zero length, which makes `rt_xaddrs` stop
  // walking the address list; keeping the 8-byte header for `/0` lets a
  // preferred source follow the mask in the same message.
  let mask_byte = usize::from(route.dst.prefix().div_ceil(8));
  let mask_len = offsetof_sin6_addr() + mask_byte;
  let mask_advance = pad_addr(mask_len);
  let ifa_len = if route.pref_src.is_some() {
    node_len
  } else {
    0
  };
  let total = RT_MSG_HDR_LEN + node_len + gateway_len + mask_advance + ifa_len;
  if buf.len() < total {
    return None;
  }

  buf[..total].fill(0);
  put_u16(
    buf,
    offset_of!(RtMsgHdr, rtm_msglen),
    u16::try_from(total).ok()?,
  );
  buf[offset_of!(RtMsgHdr, rtm_version)] = RTM_VERSION;
  buf[offset_of!(RtMsgHdr, rtm_type)] = op.rtm_type();
  put_i32(buf, offset_of!(RtMsgHdr, rtm_flags), flags);
  put_i32(buf, offset_of!(RtMsgHdr, rtm_addrs), addr_mask);
  // The kernel overwrites `rtm_pid` with the writer's pid, so this only keeps
  // the field well-formed for tools that inspect the request.
  put_i32(buf, offset_of!(RtMsgHdr, rtm_pid), pid);
  put_i32(buf, offset_of!(RtMsgHdr, rtm_seq), seq);

  let mut at = RT_MSG_HDR_LEN;
  put_sockaddr_in6(buf, at, &route.dst.net_u128().to_be_bytes());
  at += node_len;
  put_sockaddr_dl(buf, at, if_idx, if_name);
  at += gateway_len;
  put_tiny_sockaddr_in6_mask(buf, at, &route.dst.mask_u128().to_be_bytes(), mask_byte);
  at += mask_advance;
  if let Some(pref_src) = route.pref_src {
    put_sockaddr_in6(buf, at, &pref_src.octets());
    at += ifa_len;
  }
  debug_assert_eq!(at, total);
  Some(total)
}

/// Rounds one address length up to the alignment route messages use.
#[inline]
pub const fn pad_addr(len: usize) -> usize {
  (len + ROUTE_ADDR_ALIGN - 1) & !(ROUTE_ADDR_ALIGN - 1)
}

/// Writes a native-order `u16` field.
#[inline]
fn put_u16(buf: &mut [u8], at: usize, val: u16) {
  buf[at..at + 2].copy_from_slice(&val.to_ne_bytes());
}

/// Writes a native-order `i32` field.
#[inline]
fn put_i32(buf: &mut [u8], at: usize, val: i32) {
  buf[at..at + 4].copy_from_slice(&val.to_ne_bytes());
}

/// Offset of `sockaddr_in6.sin6_addr`, the first byte a truncated IPv6 mask
/// sockaddr carries.
#[inline]
const fn offsetof_sin6_addr() -> usize {
  offset_of!(SockAddrIn6, addr)
}

/// Writes one truncated `sockaddr_in6` carrying only the first `mask_byte`
/// mask bytes, the shape `route(8)` sends its netmask in.
#[inline]
fn put_tiny_sockaddr_in6_mask(buf: &mut [u8], at: usize, mask: &[u8; 16], mask_byte: usize) {
  buf[at] = (offsetof_sin6_addr() + mask_byte) as u8;
  buf[at + 1] = AF_INET6;
  buf[at + 2..at + 8].fill(0);
  buf[at + 8..at + 8 + mask_byte].copy_from_slice(&mask[..mask_byte]);
}

/// Writes one `sockaddr_in6`.
#[inline]
fn put_sockaddr_in6(buf: &mut [u8], at: usize, addr: &[u8; 16]) {
  buf[at] = SOCKADDR_IN6_LEN as u8;
  buf[at + 1] = AF_INET6;
  buf[at + 2..at + 4].fill(0);
  buf[at + 4..at + 8].fill(0);
  buf[at + 8..at + 24].copy_from_slice(addr);
  buf[at + 24..at + SOCKADDR_IN6_LEN].fill(0);
}

/// Writes one `sockaddr_dl` naming `if_idx` and `if_name`, the way the
/// interface's own link-level ifaddr reads.
#[inline]
fn put_sockaddr_dl(buf: &mut [u8], at: usize, if_idx: u16, if_name: &str) {
  buf[at] = SOCKADDR_DL_LEN as u8;
  buf[at + 1] = AF_LINK;
  buf[at + 2..at + 4].copy_from_slice(&if_idx.to_ne_bytes());
  // `sdl_type` must match `ifnet.if_type`, which XNU reports as `IFT_OTHER`
  // for utun; `sdl_index` is what the kernel actually keys the lookup on.
  buf[at + 4] = IFT_OTHER;
  let data_off = offset_of!(SockAddrDl, data);
  let data_byte = SOCKADDR_DL_LEN - data_off;
  let nlen = if_name.len().min(data_byte);
  buf[at + 5] = nlen as u8; // sdl_nlen
  buf[at + 6] = 0; // sdl_alen
  buf[at + 7] = 0; // sdl_slen
  buf[at + data_off..at + data_off + nlen].copy_from_slice(&if_name.as_bytes()[..nlen]);
  buf[at + data_off + nlen..at + SOCKADDR_DL_LEN].fill(0);
}

#[cfg(target_os = "macos")]
const _: () = {
  use core::mem::{align_of, offset_of};

  assert!(size_of::<RtMsgHdr>() == size_of::<libc::rt_msghdr>());
  assert!(size_of::<RtMetrics>() == size_of::<libc::rt_metrics>());
  assert!(size_of::<SockAddrIn6>() == size_of::<libc::sockaddr_in6>());
  assert!(size_of::<SockAddrDl>() == size_of::<libc::sockaddr_dl>());
  assert!(align_of::<SockAddrIn6>() == align_of::<libc::sockaddr_in6>());
  assert!(offset_of!(RtMsgHdr, rtm_type) == offset_of!(libc::rt_msghdr, rtm_type));
  assert!(offset_of!(RtMsgHdr, rtm_index) == offset_of!(libc::rt_msghdr, rtm_index));
  assert!(offset_of!(RtMsgHdr, rtm_flags) == offset_of!(libc::rt_msghdr, rtm_flags));
  assert!(offset_of!(RtMsgHdr, rtm_addrs) == offset_of!(libc::rt_msghdr, rtm_addrs));
  assert!(offset_of!(RtMsgHdr, rtm_pid) == offset_of!(libc::rt_msghdr, rtm_pid));
  assert!(offset_of!(RtMsgHdr, rtm_rmx) == offset_of!(libc::rt_msghdr, rtm_rmx));
};

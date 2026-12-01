//! XNU `utun` wire header and batched-call message layout.
//!
//! The constants and the protocol-family helpers compile on every platform so
//! their byte layout can be tested without a Darwin host; the structures only
//! the macOS queue touches are gated to that target.

#[cfg(feature = "test-util")]
use core::mem::offset_of;
#[cfg(target_os = "macos")]
use core::ptr;
use core::{ffi::c_void, mem::size_of};

use itun_trait::{Result as TunResult, TunError};

/// Bytes of the per-packet protocol-family header a `utun` socket prepends.
pub const UTUN_HDR_LEN: usize = 4;

/// Address family a `utun` header carries for an IPv6 packet.
pub const UTUN_AF_INET6: u32 = 30;

/// Length of the control-name field of XNU `struct ctl_info`.
pub(super) const CTL_INFO_NAME_LEN: usize = 96;

/// Padded size of XNU `struct ctl_info`.
const CTL_INFO_BYTE: usize = size_of::<u32>() + CTL_INFO_NAME_LEN;

/// `CTLIOCGINFO` request of `sys/kern_control.h`, computed from the request
/// struct size the same way the C `_IOWR` macro does.
pub const CTLIOCGINFO: u64 = ctl_iocg_info(CTL_INFO_BYTE);

/// Padded size of one XNU `msghdr_x`.
#[cfg(feature = "test-util")]
pub const MSG_HDR_X_SIZE: usize = size_of::<MsgHdrX>();

/// Byte offsets of the eight XNU `msghdr_x` fields, in declaration order.
///
/// The values pin the layout the kernel reads: the first seven entries mirror
/// `struct msghdr`, and `datalen` follows it. A change here would silently
/// corrupt every batched receive.
#[cfg(feature = "test-util")]
pub const MSG_HDR_X_LAYOUT: [usize; 8] = [
  offset_of!(MsgHdrX, name),
  offset_of!(MsgHdrX, namelen),
  offset_of!(MsgHdrX, iov),
  offset_of!(MsgHdrX, iovlen),
  offset_of!(MsgHdrX, control),
  offset_of!(MsgHdrX, controllen),
  offset_of!(MsgHdrX, flags),
  offset_of!(MsgHdrX, datalen),
];

/// Packets one batched system call may move.
#[cfg(target_os = "macos")]
pub(super) const RECV_MAX: usize = 64;

/// Encodes the network-order protocol-family header written before a packet.
#[inline]
pub const fn utun_hdr_encode(af: u32) -> [u8; UTUN_HDR_LEN] {
  af.to_be_bytes()
}

/// Reads the protocol family from a `utun` header.
#[inline]
pub const fn utun_hdr_af(hdr: &[u8; UTUN_HDR_LEN]) -> u32 {
  u32::from_be_bytes(*hdr)
}

/// Kernel unit requested by an interface name.
///
/// An empty name or `utun` asks the kernel for the first free unit. `utun<N>`
/// selects unit `N + 1`, because the control socket numbers units from one.
///
/// # Errors
///
/// Returns [`itun_trait::TunError::InvalidName`] for a name that is neither
/// empty nor `utun` followed by decimal digits.
pub fn utun_unit(name: &str) -> TunResult<u32> {
  match name {
    "" | "utun" => Ok(0),
    _ => name
      .strip_prefix("utun")
      .and_then(|digit| digit.parse::<u32>().ok())
      .and_then(|unit| unit.checked_add(1))
      .ok_or(TunError::InvalidName),
  }
}

/// XNU `struct ctl_info`, the argument of [`CTLIOCGINFO`].
#[cfg(target_os = "macos")]
#[repr(C)]
pub(super) struct CtlInfo {
  /// Kernel-assigned control identifier.
  pub(super) ctl_id: u32,
  /// NUL-terminated control name.
  pub(super) ctl_name: [u8; CTL_INFO_NAME_LEN],
}

#[cfg(target_os = "macos")]
const _: () = assert!(size_of::<CtlInfo>() == CTL_INFO_BYTE);

/// Computes `_IOWR('N', 3, struct ctl_info)` at compile time.
const fn ctl_iocg_info(struct_byte: usize) -> u64 {
  /// Direction bits of a Darwin ioctl request.
  const IOC_INOUT: u64 = 0xC000_0000;
  /// Width mask of the size field.
  const IOCPARM_MASK: u64 = 0x1fff;
  IOC_INOUT | (((struct_byte as u64) & IOCPARM_MASK) << 16) | ((b'N' as u64) << 8) | 3
}

/// One XNU `iovec` entry.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Iovec {
  /// Start of the segment.
  pub(super) base: *mut c_void,
  /// Segment length in bytes.
  pub(super) len: usize,
}

/// Empty vector entry used to initialize the per-queue table.
#[cfg(target_os = "macos")]
pub(super) const IOV_NULL: Iovec = Iovec {
  base: ptr::null_mut(),
  len: 0,
};

/// Darwin `msghdr_x`: a `msghdr` followed by the received data length.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct MsgHdrX {
  /// Optional socket address.
  pub(super) name: *mut c_void,
  /// Length of the address in `name`.
  pub(super) namelen: u32,
  /// Vector entries describing this message.
  pub(super) iov: *mut Iovec,
  /// Number of vector entries.
  pub(super) iovlen: i32,
  /// Optional ancillary data.
  pub(super) control: *mut c_void,
  /// Length of the ancillary buffer.
  pub(super) controllen: u32,
  /// Kernel-reported message flags.
  pub(super) flags: i32,
  /// Bytes the kernel moved for this message.
  pub(super) datalen: usize,
}

#[cfg(target_os = "macos")]
impl MsgHdrX {
  /// Header with no address, no vector and no ancillary buffer.
  const fn empty() -> Self {
    Self {
      name: ptr::null_mut(),
      namelen: 0,
      iov: ptr::null_mut(),
      iovlen: 0,
      control: ptr::null_mut(),
      controllen: 0,
      flags: 0,
      datalen: 0,
    }
  }

  /// Header naming `iov` as a two-entry vector and nothing else.
  #[inline]
  pub(super) fn fill(iov: *mut Iovec) -> Self {
    Self {
      iov,
      iovlen: 2,
      ..Self::empty()
    }
  }
}

/// Empty message header used to initialize the per-queue table.
#[cfg(target_os = "macos")]
pub(super) const MSG_NULL: MsgHdrX = MsgHdrX::empty();

#[cfg(target_os = "macos")]
const _: () = {
  use core::mem::{align_of, offset_of};

  assert!(size_of::<Iovec>() == size_of::<libc::iovec>());
  assert!(align_of::<Iovec>() == align_of::<libc::iovec>());
  assert!(size_of::<MsgHdrX>() == size_of::<libc::msghdr>() + size_of::<usize>());
  assert!(offset_of!(MsgHdrX, name) == offset_of!(libc::msghdr, msg_name));
  assert!(offset_of!(MsgHdrX, namelen) == offset_of!(libc::msghdr, msg_namelen));
  assert!(offset_of!(MsgHdrX, iov) == offset_of!(libc::msghdr, msg_iov));
  assert!(offset_of!(MsgHdrX, iovlen) == offset_of!(libc::msghdr, msg_iovlen));
  assert!(offset_of!(MsgHdrX, control) == offset_of!(libc::msghdr, msg_control));
  assert!(offset_of!(MsgHdrX, controllen) == offset_of!(libc::msghdr, msg_controllen));
  assert!(offset_of!(MsgHdrX, flags) == offset_of!(libc::msghdr, msg_flags));
  assert!(offset_of!(MsgHdrX, datalen) == size_of::<libc::msghdr>());
};

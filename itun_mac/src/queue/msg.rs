//! XNU `utun` wire header and control ioctl constants.
//!
//! The constants and protocol-family helpers compile on every platform so
//! their wire layout can be tested without a Darwin host; the structures only
//! the macOS queue touches are gated to that target.

use core::mem::size_of;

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

//! XNU control socket of one `utun` queue.
//!
//! Opening resolves the utun kernel control, connects a control socket, tunes
//! its buffers and probes the private `recvmsg_x` / `sendmsg_x` symbols. When a
//! batch symbol is hidden by a sandbox the queue falls back to one system call
//! per datagram.

use std::{
  ffi::{CStr, c_int, c_uint, c_ulong, c_void},
  io::Error as IoError,
  mem::{align_of, size_of},
  os::fd::{AsRawFd, OwnedFd, RawFd},
};

use itun_trait::TunError;
use libc::{
  AF_SYS_CONTROL, AF_SYSTEM, F_GETFL, F_SETFL, O_NONBLOCK, RTLD_DEFAULT, SO_RCVBUF, SO_SNDBUF,
  SOCK_DGRAM, SOL_SOCKET, SYSPROTO_CONTROL, connect, dlsym, fcntl, getsockopt, ioctl, sockaddr,
  sockaddr_ctl, socklen_t,
};

use super::msg::{CTL_INFO_NAME_LEN, CTLIOCGINFO, CtlInfo, MsgHdrX};
use crate::sys::{open_socket, sock_opt_int};

/// Socket send and receive buffer requested at open time.
const SOCK_BUF_BYTE: c_int = 1 << 21;

/// Pending packets requested from the utun control.
const MAX_PENDING_PACKET: c_int = 1 << 10;

/// `UTUN_OPT_MAX_PENDING_PACKETS` of `net/if_utun.h`.
const UTUN_OPT_MAX_PENDING: c_int = 16;

/// `UTUN_OPT_IFNAME` of `net/if_utun.h`.
const UTUN_OPT_IFNAME: c_int = 2;

/// Bytes reserved for the interface name returned by `getsockopt`.
const UTUN_NAME_BYTE: usize = 64;

/// Control name of the utun kernel control.
const UTUN_CTL_NAME: &CStr = c"com.apple.net.utun_control";

/// Signature of XNU `recvmsg_x`, read as a signed pointer-sized value.
///
/// The kernel returns a message count, and the libsyscall stub reports a
/// failure as `-1` in the whole register, so the sign-extension is what
/// distinguishes an error from a count.
pub(super) type RecvX = unsafe extern "C" fn(c_int, *mut MsgHdrX, c_uint, c_int) -> isize;

/// Signature of XNU `sendmsg_x`.
pub(super) type SendX = unsafe extern "C" fn(c_int, *const MsgHdrX, c_uint, c_int) -> isize;

/// Looks up one private batched-call symbol at run time.
#[inline]
pub(super) fn probe_fn<T: Copy>(name: &CStr) -> Option<T> {
  // A symbol resolves to a plain code pointer, so a wider or stricter type
  // could not be read back from it.
  const {
    assert!(
      size_of::<T>() == size_of::<*mut c_void>() && align_of::<T>() <= align_of::<*mut c_void>()
    );
  }
  // SAFETY: `dlsym` only reads the symbol table of the global scope.
  let sym = unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) };
  if sym.is_null() {
    return None;
  }
  // SAFETY: the resolved symbol is the function `name` describes, and every
  // `T` here is a pointer-sized `extern "C"` function type.
  Some(unsafe { *(&raw const sym).cast::<T>() })
}

/// Creates and connects a `utun` control socket.
pub(super) fn open_utun(unit: u32) -> crate::Result<OwnedFd> {
  let fd = open_socket(AF_SYSTEM, SOCK_DGRAM, SYSPROTO_CONTROL)?;

  // The control name is a compile-time constant well below the 96-byte
  // field, checked here so a future edit cannot silently overflow it.
  const {
    assert!(UTUN_CTL_NAME.count_bytes() < CTL_INFO_NAME_LEN);
  }
  let mut info = CtlInfo {
    ctl_id: 0,
    ctl_name: [0u8; CTL_INFO_NAME_LEN],
  };
  let ctl_name = UTUN_CTL_NAME.to_bytes_with_nul();
  info.ctl_name[..ctl_name.len()].copy_from_slice(ctl_name);
  // SAFETY: `info` is a writable `ctl_info` and the request embeds its size.
  if unsafe {
    ioctl(
      fd.as_raw_fd(),
      CTLIOCGINFO as c_ulong,
      (&raw mut info).cast::<c_void>(),
    )
  } < 0
  {
    return Err(IoError::last_os_error().into());
  }

  let sc = sockaddr_ctl {
    sc_len: size_of::<sockaddr_ctl>() as u8,
    sc_family: AF_SYSTEM as u8,
    ss_sysaddr: AF_SYS_CONTROL as u16,
    sc_id: info.ctl_id,
    sc_unit: unit,
    sc_reserved: [0; 5],
  };
  // SAFETY: `sc` is an initialized control-socket address of the stated size.
  let rc = unsafe {
    connect(
      fd.as_raw_fd(),
      (&raw const sc).cast::<sockaddr>(),
      size_of::<sockaddr_ctl>() as socklen_t,
    )
  };
  if rc < 0 {
    return Err(IoError::last_os_error().into());
  }

  set_nonblock(fd.as_raw_fd())?;
  tune_socket(fd.as_raw_fd());
  Ok(fd)
}

/// Reads the interface name the kernel bound to the control socket.
pub(super) fn utun_name(fd: &OwnedFd) -> crate::Result<String> {
  let mut buf = [0u8; UTUN_NAME_BYTE];
  let mut len = buf.len() as socklen_t;
  // SAFETY: `buf` is a writable buffer whose length `len` states, and
  // `UTUN_OPT_IFNAME` fills it with a NUL-terminated interface name.
  let rc = unsafe {
    getsockopt(
      fd.as_raw_fd(),
      SYSPROTO_CONTROL,
      UTUN_OPT_IFNAME,
      buf.as_mut_ptr().cast(),
      &raw mut len,
    )
  };
  if rc < 0 {
    return Err(IoError::last_os_error().into());
  }
  let name = CStr::from_bytes_until_nul(&buf).map_err(|_| TunError::InvalidName)?;
  name
    .to_str()
    .map(str::to_owned)
    .map_err(|_| TunError::InvalidName.into())
}

/// Switches a fresh descriptor to non-blocking mode.
fn set_nonblock(fd: RawFd) -> crate::Result<()> {
  // SAFETY: `fcntl` reads the status flags of a live descriptor.
  let flags = unsafe { fcntl(fd, F_GETFL) };
  if flags < 0 {
    return Err(IoError::last_os_error().into());
  }
  // SAFETY: setting `O_NONBLOCK` is valid for a live descriptor.
  if unsafe { fcntl(fd, F_SETFL, flags | O_NONBLOCK) } < 0 {
    return Err(IoError::last_os_error().into());
  }
  Ok(())
}

/// Applies best-effort socket tuning; a kernel that rejects an option keeps
/// the queue usable.
fn tune_socket(fd: RawFd) {
  sock_opt_int(fd, SOL_SOCKET, SO_RCVBUF, SOCK_BUF_BYTE);
  sock_opt_int(fd, SOL_SOCKET, SO_SNDBUF, SOCK_BUF_BYTE);
  sock_opt_int(
    fd,
    SYSPROTO_CONTROL,
    UTUN_OPT_MAX_PENDING,
    MAX_PENDING_PACKET,
  );
}

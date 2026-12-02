//! Thin Darwin system-call wrappers shared by the queue and control plane.

use std::{
  io::Error as IoError,
  mem::size_of,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
};

use libc::{F_GETFD, F_SETFD, FD_CLOEXEC, c_int, fcntl, setsockopt, socket, socklen_t};

/// Creates one socket and marks it close-on-exec.
pub(crate) fn open_socket(domain: c_int, kind: c_int, proto: c_int) -> crate::Result<OwnedFd> {
  // SAFETY: `socket` takes no pointer argument.
  let raw = unsafe { socket(domain, kind, proto) };
  if raw < 0 {
    return Err(IoError::last_os_error().into());
  }
  // SAFETY: `raw` is a fresh descriptor owned by this function.
  let fd = unsafe { OwnedFd::from_raw_fd(raw) };
  set_cloexec(fd.as_raw_fd())?;
  Ok(fd)
}

/// Sets one integer socket option, discarding the result.
///
/// Every caller uses this for best-effort tuning where a kernel that rejects
/// the option keeps the descriptor usable.
pub(crate) fn sock_opt_int(fd: RawFd, level: c_int, name: c_int, val: c_int) {
  // SAFETY: `val` is a readable `c_int` and `fd` is a live socket.
  let _ = unsafe {
    setsockopt(
      fd,
      level,
      name,
      (&raw const val).cast(),
      size_of::<c_int>() as socklen_t,
    )
  };
}

/// Marks a fresh file descriptor close-on-exec.
fn set_cloexec(fd: RawFd) -> crate::Result<()> {
  // SAFETY: `fcntl` reads the descriptor flags of a live descriptor.
  let fd_flag = unsafe { fcntl(fd, F_GETFD) };
  if fd_flag < 0 {
    return Err(IoError::last_os_error().into());
  }
  // SAFETY: setting `FD_CLOEXEC` is valid for a live descriptor.
  if unsafe { fcntl(fd, F_SETFD, fd_flag | FD_CLOEXEC) } < 0 {
    return Err(IoError::last_os_error().into());
  }
  Ok(())
}

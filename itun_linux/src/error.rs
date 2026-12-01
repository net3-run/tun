//! Failures raised while opening the device, framing packets or talking to the
//! kernel control plane.

use std::{
  io::{Error as IoError, ErrorKind},
  result,
};

use itun_pkt::PktError;
use itun_trait::TunError;
use thiserror::Error;

/// Failure of the Linux backend.
///
/// The variant set is deliberately small: every operating-system failure keeps
/// its [`IoError`] intact, and a device or contract failure is forwarded through
/// the shared [`TunError`].
#[derive(Error, Debug)]
pub enum Error {
  /// Failure of the shared device contract.
  #[error(transparent)]
  Tun(#[from] TunError),
  /// Operating-system failure forwarded unchanged.
  #[error(transparent)]
  Io(#[from] IoError),
  /// Packet framing or segmentation failure raised by [`itun_pkt`].
  #[error(transparent)]
  Pkt(#[from] PktError),
  /// A netlink message or attribute could not be decoded.
  #[error("malformed netlink message")]
  Netlink,
  /// The kernel restarted the dump and kept doing so until the retry budget ran
  /// out, so the snapshot would be a partial one.
  #[error("netlink dump kept restarting")]
  DumpRestart,
  /// The requested packet geometry does not fit the largest pool block.
  #[error("packet geometry exceeds the largest pool block")]
  InvalidCfg,
  /// Headroom is too small to carry the virtio network header.
  #[error("headroom cannot hold the virtio net header")]
  Headroom,
}

/// Result whose error is [`enum@Error`].
pub type Result<T> = result::Result<T, Error>;

impl From<Error> for TunError {
  fn from(err: Error) -> Self {
    match err {
      Error::Tun(err) => err,
      Error::Io(err) => from_io(err),
      Error::Pkt(err) => TunError::Io(IoError::new(ErrorKind::InvalidData, err)),
      Error::Netlink => TunError::Io(IoError::new(
        ErrorKind::InvalidData,
        "malformed netlink message",
      )),
      Error::InvalidCfg => TunError::Io(IoError::new(
        ErrorKind::InvalidInput,
        "packet geometry exceeds the largest pool block",
      )),
      Error::DumpRestart => TunError::Io(IoError::new(
        ErrorKind::InvalidData,
        "netlink dump kept restarting",
      )),
      Error::Headroom => TunError::NoSpace,
    }
  }
}

/// Maps an operating-system failure onto the semantic contract variants.
///
/// The raw error is kept for every code that has no dedicated variant, so a
/// caller can still recover the errno.
fn from_io(err: IoError) -> TunError {
  match err.raw_os_error() {
    Some(libc::EPERM) | Some(libc::EACCES) => TunError::PermissionDenied,
    Some(libc::EEXIST) => TunError::AlreadyExists,
    Some(libc::ENOENT | libc::ESRCH) => TunError::NotFound,
    Some(libc::EOPNOTSUPP) => TunError::NotSupported,
    _ => TunError::Io(err),
  }
}

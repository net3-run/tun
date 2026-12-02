//! Failure type of the macOS backend.

use std::{
  io::{Error as IoError, ErrorKind},
  result,
};

use itun_trait::TunError;
use thiserror::Error;

/// `ESRCH` of the Darwin C library, reported when a route to remove is absent.
const ESRCH: i32 = 3;

/// `EADDRNOTAVAIL` of the Darwin C library, reported when an address to remove
/// is absent.
const EADDRNOTAVAIL: i32 = 49;

/// Failure raised while opening or driving a macOS `utun` device.
///
/// The backend keeps its own result type so a constructor can report both an
/// operating-system failure and a rejected configuration; the conversion into
/// [`TunError`] lets every trait method forward one error type to the caller.
#[derive(Error, Debug)]
pub enum Error {
  /// Operating-system call failed.
  #[error(transparent)]
  Io(#[from] IoError),
  /// Contract-level failure, such as an invalid interface name or MTU.
  #[error(transparent)]
  Tun(#[from] TunError),
}

#[cfg(target_os = "macos")]
impl Error {
  /// Whether this failure carries `code` as its raw errno.
  pub(crate) fn is_errno(&self, code: i32) -> bool {
    matches!(self, Self::Io(err) if err.raw_os_error() == Some(code))
  }

  /// Whether the address a delete named is already absent.
  ///
  /// The address ioctl reports `EADDRNOTAVAIL`; treating it as a failure would
  /// leave a snapshot entry that every later reconcile fails on.
  pub(crate) fn is_gone_addr(&self) -> bool {
    self.is_errno(EADDRNOTAVAIL)
  }

  /// Whether the route a delete named is already absent.
  ///
  /// The route socket reports `ESRCH`, and that end state already satisfies
  /// the request. `ENOENT` is deliberately not included: on a route socket it
  /// reports a malformed message, so folding it in would hide an encoder
  /// defect.
  pub(crate) fn is_gone_route(&self) -> bool {
    self.is_errno(ESRCH)
  }
}

impl From<Error> for TunError {
  #[inline]
  fn from(err: Error) -> Self {
    match err {
      // Translate the portable `io` categories the contract names, so a caller
      // never has to match an errno. `ErrorKind` maps the same Darwin errnos
      // the Linux backend handles explicitly, and keeps this module free of a
      // macOS-only `libc` dependency.
      Error::Io(err) => match err.kind() {
        ErrorKind::PermissionDenied => TunError::PermissionDenied,
        ErrorKind::NotFound => TunError::NotFound,
        ErrorKind::AlreadyExists => TunError::AlreadyExists,
        // Darwin reports a missing route as `ESRCH` and a missing address as
        // `EADDRNOTAVAIL`; `std` folds neither into `NotFound`.
        _ if err.raw_os_error() == Some(ESRCH) => TunError::NotFound,
        _ if err.raw_os_error() == Some(EADDRNOTAVAIL) => TunError::NotFound,
        // `std` folds both `ENOTSUP` and the Darwin `EOPNOTSUPP` into this kind.
        ErrorKind::Unsupported => TunError::NotSupported,
        _ => TunError::Io(err),
      },
      Error::Tun(err) => err,
    }
  }
}

/// Result whose error is [`enum@Error`].
pub type Result<T> = result::Result<T, Error>;

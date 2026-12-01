//! Failures raised while loading Wintun or calling a Win32 API.

use std::{io::Error as IoError, result};

use itun_trait::TunError;
use thiserror::Error;

// Raw Win32 codes the mapping below understands. They are spelled out as
// numbers because this file compiles on every host, where `windows-sys` is not
// a dependency.
const WIN32_FILE_NOT_FOUND: u32 = 2;
const WIN32_ACCESS_DENIED: u32 = 5;
const WIN32_ALREADY_EXISTS: u32 = 183;
pub(crate) const WIN32_NOT_FOUND: u32 = 1168;
pub(crate) const WIN32_OBJECT_ALREADY_EXISTS: u32 = 5010;

/// Whether a status code means the row a call named is already gone.
///
/// IP Helper reports the generic file-not-found code as well as its own, and a
/// Wintun adapter lookup reports the same pair; both back a delete or an open
/// that converges on success.
pub(crate) fn is_gone(code: u32) -> bool {
  matches!(code, WIN32_NOT_FOUND | WIN32_FILE_NOT_FOUND)
}

/// Why a Wintun or Win32 operation could not be completed.
///
/// The variants keep the failing call and its status code, so a caller reading
/// a log line knows which API rejected the request without re-running it.
#[derive(Error, Debug)]
pub enum Error {
  /// The interface configuration itself was rejected.
  #[error(transparent)]
  Tun(#[from] TunError),
  /// `wintun.dll` could not be loaded.
  #[error("cannot load wintun.dll (windows error {code})")]
  LibLoad { code: u32 },
  /// The loaded library does not export a required entry point.
  #[error("wintun.dll does not export `{name}`")]
  Symbol { name: &'static str },
  /// A Win32 call returned a non-zero status.
  #[error("windows call `{call}` failed with error {code}")]
  Win32 { call: &'static str, code: u32 },
  /// The adapter session was closed underneath the caller.
  #[error("wintun session is closed")]
  Closed,
}

/// Result whose error is [`enum@Error`].
pub type Result<T> = result::Result<T, Error>;

impl From<Error> for TunError {
  fn from(err: Error) -> Self {
    match err {
      Error::Tun(tun) => tun,
      Error::LibLoad { code } | Error::Win32 { code, .. } => status_error(code),
      Error::Symbol { .. } => TunError::NotSupported,
      Error::Closed => TunError::Closed,
    }
  }
}

/// Maps one Win32 status to the closest contract failure.
fn status_error(code: u32) -> TunError {
  if is_gone(code) {
    return TunError::NotFound;
  }
  match code {
    WIN32_ACCESS_DENIED => TunError::PermissionDenied,
    WIN32_ALREADY_EXISTS | WIN32_OBJECT_ALREADY_EXISTS => TunError::AlreadyExists,
    _ => TunError::Io(IoError::from_raw_os_error(code as i32)),
  }
}

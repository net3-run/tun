//! Failures raised while creating or driving the mock pair.

use std::result;

use itun_trait::TunError;
use thiserror::Error;

/// Why a mock device operation could not be carried out.
///
/// The pair has no operating system behind it, so every failure is a contract
/// decision: a rejected configuration, a link-local address the kernel would
/// own, or the buffer geometry the request needs.
#[derive(Error, Debug)]
pub enum Error {
  /// Contract decision forwarded unchanged.
  #[error(transparent)]
  Tun(#[from] TunError),
}

/// Result whose error is [`enum@Error`].
pub type Result<T> = result::Result<T, Error>;

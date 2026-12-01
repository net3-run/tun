//! Facade error and result alias.

use std::{io::Error as IoError, result};

use itun_trait::TunError;
use thiserror::Error;

/// Failure reported by the facade.
///
/// The device backends and the packet contract already speak [`TunError`], so
/// the facade adds only the operating-system and runtime failures from `hio`.
#[derive(Error, Debug)]
pub enum Error {
  /// Device, packet or control-plane failure forwarded from the contract.
  #[error(transparent)]
  Tun(#[from] TunError),
  /// Operating-system failure of the runtime or of the device.
  #[error(transparent)]
  Io(#[from] IoError),
}

/// Result whose error is [`enum@Error`].
pub type Result<T> = result::Result<T, Error>;

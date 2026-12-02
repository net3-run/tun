//! Failure reported while preparing a benchmark case.

use std::{io, result};

use itun::mock::Error as MockError;
use itun_pkt::PktError;
use itun_trait::TunError;
use thiserror::Error;

/// Setup failure of one benchmark case.
///
/// A measured path that cannot be prepared is published as a skipped row, so a
/// host without the required privilege or kernel facility still reports the
/// same case list instead of aborting the whole run.
#[derive(Error, Debug)]
pub(crate) enum Error {
  /// Operating-system failure while opening a device or socket.
  #[error(transparent)]
  Io(#[from] io::Error),
  /// Facade failure forwarded from the device or runtime.
  #[error(transparent)]
  Facade(#[from] itun::Error),
  /// Contract failure forwarded from a control or queue call.
  #[error(transparent)]
  Tun(#[from] TunError),
  /// Mock pair failure forwarded from the contract.
  #[error(transparent)]
  Mock(#[from] MockError),
  /// Packet construction failure.
  #[error(transparent)]
  Pkt(#[from] PktError),
}

/// Result whose error is [`Error`].
pub(crate) type Result<T> = result::Result<T, Error>;

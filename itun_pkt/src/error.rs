//! Failures raised while parsing, segmenting or coalescing a packet.

use std::{
  io::{Error as IoError, ErrorKind},
  result,
};

use itun_trait::TunError;
use thiserror::Error;

/// Why a packet operation could not be carried out.
///
/// The variants separate "not IPv6", "length field disagrees", "protocol not
/// handled" and "descriptor unusable", so a caller can drop the packet without
/// guessing which check rejected it.
#[derive(Error, Debug)]
pub enum PktError {
  /// The first nibble is not the IPv6 version.
  #[error("packet is not IPv6")]
  NotIpv6,
  /// A length field disagrees with the bytes actually present.
  #[error("packet length field does not match the buffer")]
  BadLen,
  /// The transport protocol is outside the TCP/UDP subset this crate handles.
  #[error("unsupported transport protocol {0}")]
  BadProto(u8),
  /// The descriptor does not mark the packet as a GSO candidate.
  #[error("packet is not a GSO segment")]
  NotGso,
  /// The descriptor carries a zero segment size.
  #[error("GSO segment size is zero")]
  BadGsoSize,
  /// The batch holds more packets than an index can address.
  #[error("batch holds too many packets")]
  TooMany,
  /// Pool or batch had no room left for the requested packet.
  #[error(transparent)]
  Tun(#[from] TunError),
}

/// Result whose error is [`PktError`].
pub(crate) type Result<T> = result::Result<T, PktError>;

impl From<PktError> for TunError {
  /// Collapses a packet failure into the contract error.
  ///
  /// A malformed packet is not an operating-system failure, so anything that
  /// is not already a [`TunError`] reports as invalid data.
  fn from(err: PktError) -> Self {
    match err {
      PktError::Tun(tun) => tun,
      _ => TunError::Io(IoError::from(ErrorKind::InvalidData)),
    }
  }
}

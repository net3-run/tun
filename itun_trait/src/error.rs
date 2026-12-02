//! Error type and result alias shared by every layer above the contract.

use std::{io::Error as IoError, net::AddrParseError, result};

use thiserror::Error;

/// Failure raised by the virtual NIC contract.
///
/// Backends translate their failures into these variants so a downstream
/// virtual network can match on the contract instead of an operating-system
/// error. Anything the contract does not name arrives as [`TunError::Io`].
#[derive(Error, Debug)]
pub enum TunError {
  /// Prefix length outside `0..=128`, or CIDR text whose prefix cannot be parsed.
  #[error("invalid IPv6 CIDR prefix, must be within 0..=128")]
  InvalidCidr,
  /// MTU below the IPv6 minimum carried by [`crate::MIN_MTU`].
  #[error("invalid MTU {0}, below the IPv6 minimum")]
  InvalidMtu(u32),
  /// Interface name is too long or holds a character the platform rejects.
  #[error("invalid interface name")]
  InvalidName,
  /// Not enough headroom, tailroom or capacity for the requested edit.
  #[error("no space in the packet buffer")]
  NoSpace,
  /// The backend cannot carry out the request.
  #[error("operation not supported")]
  NotSupported,
  /// The caller lacks the privilege the operation requires.
  #[error("permission denied")]
  PermissionDenied,
  /// The object to create is already present.
  #[error("object already exists")]
  AlreadyExists,
  /// The object to read or delete is absent.
  #[error("object not found")]
  NotFound,
  /// The device or queue was closed underneath the caller.
  #[error("device closed")]
  Closed,
  /// Two virtual networks claim the same IPv6 prefix.
  #[error("conflicting prefix claim")]
  Conflict,
  /// A control delta was computed before a newer claim change, so applying it
  /// would move the device away from the current table. The caller discards it
  /// and syncs the delta the newer change reported.
  #[error("claim delta was superseded by a newer claim")]
  Superseded,
  /// Queue count of zero, which leaves the device without a packet path.
  #[error("invalid queue count {0}, must be at least 1")]
  InvalidQueueCnt(u16),
  /// IPv6 address text failed to parse.
  #[error(transparent)]
  Addr(#[from] AddrParseError),
  /// Operating-system failure forwarded unchanged.
  #[error(transparent)]
  Io(#[from] IoError),
}

/// Result whose error is [`TunError`].
pub type Result<T> = result::Result<T, TunError>;

//! Flow identity shared by the GRO engine and the mux router.
//!
//! The GRO engine keys one coalescing aggregate by the full 6-tuple, while the
//! mux router keys its affinity cache by the address pair alone. Both use this
//! type so a flow can never be spelled two different ways, and each keeps its
//! own hash: [`FlowKey::hash64`] hashes the whole tuple and
//! [`FlowKey::addr_hash`] hashes only the addresses.

use core::hash::Hasher;

use ihash::IHasher;
use itun_trait::NetId;

/// Identity of one packet flow.
///
/// Addresses are big-endian integers so a lookup hashes whole words. Ports,
/// virtual network and protocol are zero on the mux path, which pins whole
/// prefixes rather than transport flows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlowKey {
  /// Source IPv6 address as a big-endian integer.
  pub(crate) src: u128,
  /// Destination IPv6 address as a big-endian integer.
  pub(crate) dst: u128,
  /// Source transport port; zero when ports are not part of the key.
  pub(crate) src_port: u16,
  /// Destination transport port; zero when ports are not part of the key.
  pub(crate) dst_port: u16,
  /// Virtual network, so two overlays never share an aggregate.
  pub(crate) net_id: NetId,
  /// Transport protocol; zero when the key covers only addresses.
  pub(crate) proto: u8,
}

impl FlowKey {
  /// Builds an address-only key, the form the mux router uses.
  pub const fn new(src: u128, dst: u128) -> Self {
    Self {
      src,
      dst,
      src_port: 0,
      dst_port: 0,
      net_id: NetId(0),
      proto: 0,
    }
  }

  /// Deterministic hash of the full 6-tuple.
  ///
  /// The address bytes are hashed exactly as they appear on the wire, so a key
  /// built from a parsed packet hashes the same whether it stores the address
  /// as bytes or as an integer; the big-endian round trip is free after
  /// optimization.
  #[inline]
  pub(crate) fn hash64(&self) -> u64 {
    let src = self.src.to_be_bytes();
    let dst = self.dst.to_be_bytes();
    let mut h = IHasher::new();
    for chunk in src.as_chunks::<8>().0 {
      h.write_u64(u64::from_ne_bytes(*chunk));
    }
    for chunk in dst.as_chunks::<8>().0 {
      h.write_u64(u64::from_ne_bytes(*chunk));
    }
    h.write_u32(self.net_id.0);
    let tail =
      (u64::from(self.src_port) << 24) | (u64::from(self.dst_port) << 8) | u64::from(self.proto);
    h.write_u64(tail);
    h.finish()
  }

  /// Hash of the address pair only, the form the mux flow cache buckets on.
  #[inline]
  pub fn addr_hash(&self) -> u64 {
    let mut hasher = IHasher::new();
    hasher.write_u128(self.src);
    hasher.write_u128(self.dst);
    hasher.finish()
  }
}

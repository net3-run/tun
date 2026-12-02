//! Pure IPv6 address, prefix and route value types.

use core::{
  fmt::{Display, Formatter, Result as FmtResult},
  str::FromStr,
};
use std::net::Ipv6Addr;

use crate::{Result, TunError};

/// Longest IPv6 prefix length, in bits.
const MAX_PREFIX: u8 = 128;

/// Identifier of one virtual network sharing a NIC.
///
/// Every packet carries the id of the network it belongs to, so a mux can keep
/// independent overlays on one device without inspecting the payload twice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NetId(pub u32);

/// IPv6 prefix: an address plus a prefix length in `0..=128`.
///
/// The address keeps the host bits it was built with, because an address claim
/// such as `2001:db8::42/64` must reach the kernel verbatim. Only
/// [`Ipv6Cidr::network`] and [`Ipv6Route::masked`] treat the masked network as
/// the identity, so two values that spell the same network differently compare
/// unequal while routing identically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ipv6Cidr {
  addr: Ipv6Addr,
  prefix: u8,
}

impl Ipv6Cidr {
  /// Builds a prefix, rejecting a length above 128.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::InvalidCidr`] when `prefix > 128`.
  pub const fn new(addr: Ipv6Addr, prefix: u8) -> Result<Self> {
    if prefix > MAX_PREFIX {
      return Err(TunError::InvalidCidr);
    }
    Ok(Self { addr, prefix })
  }

  /// Builds a single-host prefix (`/128`).
  pub const fn host(addr: Ipv6Addr) -> Self {
    Self {
      addr,
      prefix: MAX_PREFIX,
    }
  }

  /// Address as written, host bits included.
  pub const fn addr(&self) -> Ipv6Addr {
    self.addr
  }

  /// Prefix length in bits.
  pub const fn prefix(&self) -> u8 {
    self.prefix
  }

  /// 128-bit mask with the leading `prefix` bits set.
  pub const fn mask_u128(&self) -> u128 {
    // Shifting by the full width is undefined, and `/0` covers every address.
    if self.prefix == 0 {
      0
    } else {
      u128::MAX << (MAX_PREFIX - self.prefix)
    }
  }

  /// Address bits with the host bits cleared.
  pub const fn net_u128(&self) -> u128 {
    u128::from_be_bytes(self.addr.octets()) & self.mask_u128()
  }

  /// Network the prefix names, i.e. the address with host bits cleared.
  pub const fn network(&self) -> Self {
    Self {
      addr: Ipv6Addr::from_bits(self.net_u128()),
      prefix: self.prefix,
    }
  }

  /// Whether `ip` falls inside this prefix.
  ///
  /// Only the prefix tests use this predicate; the backends compare the masked
  /// network through [`Ipv6Cidr::net_u128`] and [`Ipv6Cidr::mask_u128`].
  #[cfg(feature = "test-util")]
  pub const fn contains(&self, ip: Ipv6Addr) -> bool {
    (u128::from_be_bytes(ip.octets()) & self.mask_u128()) == self.net_u128()
  }

  /// Whether the two prefixes share at least one address.
  ///
  /// Both are masked with the intersection of their masks, which is the mask of
  /// the shorter (wider) prefix. Only the prefix tests use this predicate.
  #[cfg(feature = "test-util")]
  pub const fn overlaps(&self, other: &Self) -> bool {
    let mask = self.mask_u128() & other.mask_u128();
    (self.net_u128() & mask) == (other.net_u128() & mask)
  }

  /// Whether `other` lies entirely inside this prefix.
  ///
  /// Only the prefix tests use this predicate.
  #[cfg(feature = "test-util")]
  pub const fn contains_cidr(&self, other: &Self) -> bool {
    self.prefix <= other.prefix && (other.net_u128() & self.mask_u128()) == self.net_u128()
  }

  /// Whether a virtual network may claim this address.
  ///
  /// Any address that is not multicast, loopback, unspecified or link-local can
  /// be claimed. Only the address is inspected: the prefix length is the
  /// caller's to judge, so `2001:db8::/0` is claimable while `::/0` is not
  /// (its address is unspecified). A link-local address (`fe80::/10`) belongs to the kernel's
  /// address configuration and is never listed in [`crate::TunCtl::addr_li`];
  /// the other three have no meaning as an interface address. All four are
  /// refused with [`crate::TunError::NotSupported`] by every backend.
  pub const fn is_claimable(&self) -> bool {
    !self.addr.is_multicast()
      && !self.addr.is_loopback()
      && !self.addr.is_unspecified()
      && !self.addr.is_unicast_link_local()
  }
}

impl Display for Ipv6Cidr {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    write!(f, "{}/{}", self.addr, self.prefix)
  }
}

impl FromStr for Ipv6Cidr {
  type Err = TunError;

  /// Parses `addr` or `addr/prefix`; a bare address means a host prefix.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::Addr`] for unparsable address text and
  /// [`TunError::InvalidCidr`] for a prefix that is present but unparsable or
  /// above 128. A bare address is not an error: it parses to a host prefix.
  fn from_str(s: &str) -> Result<Self> {
    let (addr, prefix) = match s.split_once('/') {
      Some((addr, prefix)) => (addr, Some(prefix)),
      None => (s, None),
    };
    let addr: Ipv6Addr = addr.trim().parse::<Ipv6Addr>()?;
    match prefix {
      None => Ok(Self::host(addr)),
      Some(prefix) => {
        // `u8` parsing rejects both non-digits and values above 255; `new`
        // rejects the remaining 129..=255 range.
        let prefix: u8 = prefix.trim().parse().map_err(|_| TunError::InvalidCidr)?;
        Self::new(addr, prefix)
      }
    }
  }
}

/// One routing entry installed on the virtual NIC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ipv6Route {
  /// Destination prefix.
  pub dst: Ipv6Cidr,
  /// Preferred source address, or `None` to let the system choose.
  ///
  /// Linux installs it as `RTA_PREFSRC` and macOS as `RTA_IFA`; macOS silently
  /// keeps the system default when the address is not assigned to an interface,
  /// so a caller that needs a hard failure checks [`crate::TunCtl::addr_li`]
  /// first. A Windows forward row has no such field, so there it only takes part
  /// in the cached diff.
  pub pref_src: Option<Ipv6Addr>,
  /// Ranking among matching routes; lower wins.
  ///
  /// Linux installs it as `RTA_PRIORITY` and Windows as the forward row metric; a
  /// macOS routing message has no metric field, so there it only takes part in
  /// the cached diff. Linux treats `0` as the kernel default and normalizes it
  /// to `1024` (see [`crate::TunCtl::norm_route`]), so read the installed value
  /// through that method rather than from the request.
  pub metric: u32,
}

impl Ipv6Route {
  /// Builds a route entry.
  pub const fn new(dst: Ipv6Cidr, pref_src: Option<Ipv6Addr>, metric: u32) -> Self {
    Self {
      dst,
      pref_src,
      metric,
    }
  }

  /// The same route with the destination masked to its network.
  ///
  /// A kernel stores a route by its network, so a backend that keeps a snapshot
  /// of what it installed has to compare and cache the masked form; a caller
  /// that spells `fd00::42/64` and one that spells `fd00::/64` then address the
  /// same entry instead of two.
  ///
  /// An unspecified preferred source becomes `None`: the kernel records `::` as
  /// "let the system choose" and its dump omits the attribute, so a wanted entry
  /// that kept `Some(::)` would mismatch the snapshot and cost a delete plus an
  /// add on every reconcile.
  pub const fn masked(self) -> Self {
    Self {
      dst: self.dst.network(),
      pref_src: match self.pref_src {
        Some(addr) if addr.is_unspecified() => None,
        other => other,
      },
      metric: self.metric,
    }
  }
}

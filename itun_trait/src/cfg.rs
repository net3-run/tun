//! Interface configuration and its validation.

use crate::{Result, TunError};

/// Minimum MTU an IPv6 interface may carry (RFC 8200 §5).
pub const MIN_MTU: u32 = 1280;

/// Default MTU of a virtual IPv6 NIC.
pub(crate) const DEF_MTU: u32 = 1500;

/// Default number of device queues.
const DEF_QUEUE_CNT: u16 = 1;

/// Default bytes reserved before the payload for link and overlay headers.
pub(crate) const DEF_HEADROOM: u16 = 128;

/// Default bytes reserved after the payload for an AEAD tag and trailer.
pub(crate) const DEF_TAILROOM: u16 = 32;

/// Longest interface name accepted on every platform (`IFNAMSIZ - 1`).
const MAX_NAME_LEN: usize = 15;

/// Device configuration requested by the host.
///
/// Every field has a working default, so `TunCfg::new()` already describes a
/// usable single-queue IPv6 NIC. Packets that are not IPv6 are always dropped,
/// whatever the two filter flags below say. A platform may reject a value this
/// type accepts, such as a name only one backend can resolve; that rejection
/// comes from the backend that opens the device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TunCfg {
  /// Interface name; an empty string lets the platform pick one: Linux and
  /// macOS ask the kernel for a free name, while Windows uses its shared `itun`
  /// adapter and reuses it when another process already created it. Wintun
  /// allows one session per adapter, so a second concurrent open of the same
  /// name reports [`crate::TunError::AlreadyExists`].
  pub name: String,
  /// Interface MTU, at least [`MIN_MTU`].
  pub mtu: u32,
  /// Number of queues to open, at least one.
  pub queue_cnt: u16,
  /// Whether to enable the Linux virtio-net header for GSO/GRO.
  ///
  /// Backends without the header ignore the flag; the contract keeps it so a
  /// test can pin the same configuration on every platform.
  pub vnet_hdr: bool,
  /// Bytes reserved before the payload of every packet.
  pub headroom: u16,
  /// Bytes reserved after the payload of every packet.
  pub tailroom: u16,
  /// Drop `fe80::/10` link-local packets arriving from the device.
  pub drop_link_local: bool,
  /// Drop `ff00::/8` multicast packets arriving from the device.
  pub drop_multicast: bool,
}

impl TunCfg {
  /// Default configuration: MTU 1500, one queue, 128 bytes of headroom and 32
  /// bytes of tailroom, link-local and multicast noise filtered out.
  pub fn new() -> Self {
    Self {
      name: String::new(),
      mtu: DEF_MTU,
      queue_cnt: DEF_QUEUE_CNT,
      vnet_hdr: true,
      headroom: DEF_HEADROOM,
      tailroom: DEF_TAILROOM,
      drop_link_local: true,
      drop_multicast: true,
    }
  }

  /// Sets the interface name.
  pub fn with_name(mut self, name: &str) -> Self {
    self.name = name.to_owned();
    self
  }

  /// Sets the MTU.
  pub fn with_mtu(mut self, mtu: u32) -> Self {
    self.mtu = mtu;
    self
  }

  /// Sets the queue count.
  pub fn with_queue_cnt(mut self, queue_cnt: u16) -> Self {
    self.queue_cnt = queue_cnt;
    self
  }

  /// Enables or disables the virtio-net header.
  pub fn with_vnet_hdr(mut self, vnet_hdr: bool) -> Self {
    self.vnet_hdr = vnet_hdr;
    self
  }

  /// Sets the headroom reserved before every payload.
  pub fn with_headroom(mut self, headroom: u16) -> Self {
    self.headroom = headroom;
    self
  }

  /// Sets the tailroom reserved after every payload.
  pub fn with_tailroom(mut self, tailroom: u16) -> Self {
    self.tailroom = tailroom;
    self
  }

  /// Enables or disables link-local filtering.
  pub fn with_drop_link_local(mut self, drop_link_local: bool) -> Self {
    self.drop_link_local = drop_link_local;
    self
  }

  /// Enables or disables multicast filtering.
  pub fn with_drop_multicast(mut self, drop_multicast: bool) -> Self {
    self.drop_multicast = drop_multicast;
    self
  }

  /// Checks the configuration before a backend tries to open the device.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::InvalidMtu`] below the IPv6 minimum,
  /// [`TunError::InvalidQueueCnt`] for a zero queue count and
  /// [`TunError::InvalidName`] for a name the platform cannot carry.
  pub fn validate(&self) -> Result<()> {
    if self.mtu < MIN_MTU {
      return Err(TunError::InvalidMtu(self.mtu));
    }
    if self.queue_cnt == 0 {
      return Err(TunError::InvalidQueueCnt(self.queue_cnt));
    }
    if !name_ok(&self.name) {
      return Err(TunError::InvalidName);
    }
    Ok(())
  }
}

impl Default for TunCfg {
  fn default() -> Self {
    Self::new()
  }
}

/// Whether `name` is a legal interface name; the empty name means "assign one".
///
/// The character set stays inside what Linux, macOS and Windows accept, and the
/// length stays below `IFNAMSIZ` so every backend receives the name unchanged.
fn name_ok(name: &str) -> bool {
  name.len() <= MAX_NAME_LEN
    && name
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    // Windows rejects adapter names ending in a dot or a space.
    && !name.ends_with(['.', ' '])
}

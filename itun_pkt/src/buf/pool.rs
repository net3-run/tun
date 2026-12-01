//! Arena pool narrowed to the size classes a packet needs.

use core::fmt::{self, Debug, Formatter};

use hio_buf::BufPool;
use itun_trait::{Result as TunResult, TunError};

use super::{PktBuf, class_for};

/// Single-core arena pool serving packet blocks.
///
/// The wrapper only narrows [`hio_buf::BufPool`] to the classes a packet needs
/// and turns a size request into one allocation; the pool itself owns the
/// mappings and the reclaim policy.
#[derive(Clone)]
pub struct PktPool {
  /// Shared arena state; cloning forks one handle, not the arenas.
  pool: BufPool,
}

impl PktPool {
  /// Creates a pool with the default reclaim policy.
  #[inline]
  pub fn new() -> Self {
    Self {
      pool: BufPool::new(),
    }
  }

  /// Allocates one empty packet.
  ///
  /// `cap` is the payload capacity reserved between the two reservations; the
  /// block may be larger, and the surplus joins the tailroom.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::NoSpace`] when the three sizes are all zero, overflow,
  /// or no class can hold their sum.
  pub fn alloc_one(&self, headroom: usize, tailroom: usize, cap: usize) -> TunResult<PktBuf> {
    let total = headroom
      .checked_add(tailroom)
      .and_then(|sum| sum.checked_add(cap))
      .filter(|&total| total != 0)
      .ok_or(TunError::NoSpace)?;
    let class = class_for(total).ok_or(TunError::NoSpace)?;
    PktBuf::from_pooled(self.pool.alloc(class), headroom).ok_or(TunError::NoSpace)
  }

  /// Drops resident pages of completely idle arenas and returns how many
  /// mappings were released.
  ///
  /// Optional knob for a long-running host that wants to give untouched pool
  /// arenas back to the kernel between bursts; nothing in the workspace calls
  /// it outside the pool tests, because the default reclaim policy already
  /// reuses freed blocks.
  #[cfg(feature = "test-util")]
  pub fn trim_idle_rss(&self, now_ns: u64) -> usize {
    self.pool.trim_idle_rss(now_ns)
  }
}

impl Default for PktPool {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Debug for PktPool {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("PktPool")
      .field("mapped_byte_cnt", &self.pool.mapped_byte_cnt())
      .finish()
  }
}

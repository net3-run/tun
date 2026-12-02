//! Minimal control operations that carry one claim change.

use core::cmp::Ordering;

use itun_trait::{CtlSink, Ipv6Cidr, Ipv6Route, Result, TunError};

/// Smallest set of control operations that carries a claim change.
///
/// An empty list means "nothing to do". `effective_mtu` holds the new minimum
/// when that minimum changed to a concrete value, and `mtu_released` marks the
/// other change: the last network that asked for an MTU left, so the device has
/// to go back to the baseline the caller passes to [`crate::ClaimTable::sync_ctl`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use = "a delta carries the device operations; dropping it leaves the device behind the claim table"]
pub struct MuxDelta {
  /// Addresses to install.
  pub add_addr_li: Vec<Ipv6Cidr>,
  /// Addresses to remove.
  pub del_addr_li: Vec<Ipv6Cidr>,
  /// Routes to install.
  pub add_route_li: Vec<Ipv6Route>,
  /// Routes to remove.
  pub del_route_li: Vec<Ipv6Route>,
  /// New minimum MTU across all networks, when it changed and exists.
  pub effective_mtu: Option<u32>,
  /// The last MTU claimant left, so the device returns to its own MTU.
  pub mtu_released: bool,
  /// Table generation this delta was computed from.
  ///
  /// Only the generation the table currently holds may be applied; it is set by
  /// the table and is not part of the caller-facing API.
  pub(super) seq: u64,
  /// This delta was built after a failed one and re-offers its repair.
  pub(super) repair: bool,
}

impl MuxDelta {
  /// Whether the delta asks for no control operation at all.
  pub fn is_empty(&self) -> bool {
    self.add_addr_li.is_empty()
      && self.del_addr_li.is_empty()
      && self.add_route_li.is_empty()
      && self.del_route_li.is_empty()
      && self.effective_mtu.is_none()
      && !self.mtu_released
  }

  /// Applies the delta through an asynchronous control sink.
  ///
  /// Unlike [`crate::ClaimTable::sync_ctl`] this cannot compare against a device
  /// snapshot or verify that the delta is still current. Prefer
  /// [`crate::ClaimTable::submit`], which runs the same freshness check and
  /// failure bookkeeping over a [`CtlSink`]; use this method only where no table
  /// is available. Every changed item is submitted
  /// in order: removals first, then additions, then the MTU. Replaying a
  /// finished delta repeats some idempotent calls but leaves the same end
  /// state. `base_mtu` is the MTU the device was opened with.
  ///
  /// # Errors
  ///
  /// Stops at the first failing submission and returns its error. A rejected
  /// MTU is reported after the addresses and routes, so it does not keep them
  /// from landing.
  pub async fn submit<S: CtlSink + ?Sized>(&self, sink: &S, base_mtu: u32) -> Result<()> {
    // Every removal is submitted even when the same entry is re-added: a
    // backend may have changed the installed shape in between (Linux drops a
    // route's pinned source when its address is replaced), and only a real
    // delete lets the add restore it.
    for cidr in &self.del_addr_li {
      sink.del_addr(*cidr).await?;
    }
    for route in &self.del_route_li {
      sink.del_route(*route).await?;
    }
    for cidr in &self.add_addr_li {
      sink.add_addr(*cidr).await?;
    }
    for route in &self.add_route_li {
      sink.add_route(*route).await?;
    }
    if let Some(mtu) = self.effective_mtu {
      if mtu > base_mtu {
        return Err(TunError::NoSpace);
      }
      sink.set_mtu(mtu).await?;
    } else if self.mtu_released {
      sink.set_mtu(base_mtu).await?;
    }
    Ok(())
  }
}

/// Computes `(added, removed)` over two sorted, deduplicated slices in `O(N + M)`.
///
/// Deliberately separate from the contract's private `sync_diff` helper: that
/// one reconciles a device toward one wanted list, while a mux must merge the
/// deltas of every network into one shared device, so it needs the added and
/// removed halves as data instead of immediate edits.
pub(super) fn sorted_diff<T: Ord + Copy>(old_li: &[T], new_li: &[T]) -> (Vec<T>, Vec<T>) {
  let mut add_li = Vec::new();
  let mut del_li = Vec::new();
  let (mut oi, mut ni) = (0_usize, 0_usize);
  while oi < old_li.len() && ni < new_li.len() {
    match old_li[oi].cmp(&new_li[ni]) {
      Ordering::Less => {
        del_li.push(old_li[oi]);
        oi += 1;
      }
      Ordering::Greater => {
        add_li.push(new_li[ni]);
        ni += 1;
      }
      Ordering::Equal => {
        oi += 1;
        ni += 1;
      }
    }
  }
  del_li.extend_from_slice(&old_li[oi..]);
  add_li.extend_from_slice(&new_li[ni..]);
  (add_li, del_li)
}

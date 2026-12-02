#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(unreachable_pub)]
//! Zero-lock IPv6 multiplexer for several virtual networks sharing one NIC.
//!
//! [`ClaimTable`] owns the control plane. It keeps the addresses, routes and
//! MTU of every `NetId` disjoint, and turns each change into a minimal
//! [`MuxDelta`] that [`ClaimTable::sync_ctl`] replays onto a device with one
//! system call per changed item.
//!
//! [`MuxRouter`] owns the data plane. Receive packets are routed by destination
//! longest-prefix match, their source is checked against the matched network,
//! and the flow is pinned in a bounded [`FlowCache`]. Transmit packets are
//! accepted only when their destination belongs to the sending network. Neither
//! path takes a lock, touches an atomic, allocates per packet, or stages
//! batches through an intermediate scratch vector.
//!
//! [`Mux`] owns both halves and updates them together: one claim change updates
//! the table, the router and the delta in a single call, so the data plane
//! cannot keep routing to a network the control plane already removed.

use itun_trait::NetId;

mod claim;
mod router;

pub use claim::{ClaimTable, MuxClaim, MuxDelta};
pub use router::{FLOW_CACHE_LIMIT, FLOW_TTL_SEC, FlowCache, MuxRouter};

/// Claim table and router kept in step by one owner.
///
/// The two objects are independent so a caller can drive them from different
/// threads; this facade is for the common case where one control task owns
/// both. Every claim change updates the table, the routing prefixes and the
/// reported delta together.
#[derive(Default)]
pub struct Mux {
  table: ClaimTable,
  router: MuxRouter,
}

impl Mux {
  /// Creates a mux with no attached network.
  pub fn new() -> Self {
    Self::default()
  }

  /// Data-plane router.
  pub fn router_mut(&mut self) -> &mut MuxRouter {
    &mut self.router
  }

  /// Replaces the claim of `net` and updates the router prefixes.
  ///
  /// # Errors
  ///
  /// Forwards every [`ClaimTable::upsert`] rejection and leaves both halves
  /// untouched in that case.
  pub fn upsert(&mut self, net: NetId, claim: MuxClaim) -> itun_trait::Result<MuxDelta> {
    let delta = self.table.upsert(net, claim)?;
    self.rebuild_router(net);
    Ok(delta)
  }

  /// Removes `net` and reports the device change.
  pub fn remove(&mut self, net: NetId) -> MuxDelta {
    let delta = self.table.remove(net);
    self.router.remove(net);
    delta
  }

  /// Replaces the router's prefixes with the claim the table now holds.
  fn rebuild_router(&mut self, net: NetId) {
    match self.table.claim(net) {
      Some(claim) => self.router.upsert(net, claim),
      None => self.router.remove(net),
    }
  }
}

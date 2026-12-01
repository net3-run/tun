//! Disjoint network claims and the minimal control deltas they produce.
//!
//! A [`ClaimTable`] owns the control-plane view of every virtual network that
//! shares the NIC. Adding or replacing a claim first proves that no address or
//! route overlaps another network, then reports only the addresses and routes
//! that actually changed. [`ClaimTable::sync_ctl`] replays such a delta onto a
//! device with one system call per changed item.

mod delta;
mod table;

use core::net::Ipv6Addr;

pub use delta::MuxDelta;
use itun_trait::{Ipv6Cidr, Ipv6Route};
pub use table::ClaimTable;

/// What one virtual network asks the shared NIC to carry.
///
/// Both lists are treated as sets: [`ClaimTable`] sorts and deduplicates them
/// before comparing, so the order a caller supplies never affects the delta.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MuxClaim {
  /// Local IPv6 addresses, each with the prefix the network owns.
  pub addr_li: Vec<Ipv6Cidr>,
  /// Routes the network wants installed for its own address space.
  pub route_li: Vec<Ipv6Route>,
  /// Preferred MTU, or `None` to accept whatever the other networks need.
  pub mtu: Option<u32>,
}

impl MuxClaim {
  /// Every destination prefix this claim owns, addresses before routes.
  pub(crate) fn dst_li(&self) -> impl Iterator<Item = &Ipv6Cidr> {
    self
      .addr_li
      .iter()
      .chain(self.route_li.iter().map(|route| &route.dst))
  }

  /// Installs `cidr`, replacing the entry with the same address.
  ///
  /// Returns `false` when `cidr` was already the entry, so a repeat call
  /// reports no change.
  fn put_addr(&mut self, cidr: Ipv6Cidr) -> bool {
    if self.addr_li.contains(&cidr) {
      return false;
    }
    self.addr_li.retain(|have| have.addr() != cidr.addr());
    self.addr_li.push(cidr);
    true
  }

  /// Whether the claim holds an entry with `addr`.
  fn has_addr(&self, addr: Ipv6Addr) -> bool {
    self.addr_li.iter().any(|have| have.addr() == addr)
  }

  /// Drops the entry with `addr`.
  fn drop_addr(&mut self, addr: Ipv6Addr) {
    self.addr_li.retain(|have| have.addr() != addr);
  }

  /// Installs `route` in its network form, replacing the destination's entry.
  ///
  /// Returns `false` when the exact masked entry was already present.
  fn put_route(&mut self, route: Ipv6Route) -> bool {
    let route = route.masked();
    if self.route_li.contains(&route) {
      return false;
    }
    self.route_li.retain(|have| have.dst != route.dst);
    self.route_li.push(route);
    true
  }

  /// Whether the claim holds an entry with `dst`.
  fn has_route(&self, dst: Ipv6Cidr) -> bool {
    self.route_li.iter().any(|have| have.dst == dst)
  }

  /// Drops the entry with `dst`.
  fn drop_route(&mut self, dst: Ipv6Cidr) {
    self.route_li.retain(|have| have.dst != dst);
  }

  /// Puts both lists into canonical order so set comparisons are exact.
  ///
  /// A route is masked to its network here: a kernel stores it that way and every
  /// backend caches the masked form, so an unmasked claim would never match the
  /// device and its deletes would be skipped forever.
  ///
  /// Both lists collapse to the identity the device keeps: one prefix per
  /// address and one route per destination. Keeping two spellings would let a
  /// later delta delete the device entry the other spelling still claims.
  fn normalize(&mut self) {
    self.addr_li.sort_unstable();
    self.addr_li.dedup_by(|a, b| a.addr() == b.addr());
    for route in &mut self.route_li {
      *route = route.masked();
    }
    // One route per destination; the lowest metric wins, which is the entry the
    // kernel would prefer, so the claim matches what the device forwards.
    self
      .route_li
      .sort_unstable_by_key(|route| (route.dst, route.metric, route.pref_src));
    self.route_li.dedup_by(|a, b| a.dst == b.dst);
  }

  /// Whether the claim asks for nothing at all.
  fn is_empty(&self) -> bool {
    self.addr_li.is_empty() && self.route_li.is_empty() && self.mtu.is_none()
  }
}

/// Appends `item` unless an equal one is already present.
fn push_unique<T: PartialEq>(li: &mut Vec<T>, item: T) {
  if !li.contains(&item) {
    li.push(item);
  }
}

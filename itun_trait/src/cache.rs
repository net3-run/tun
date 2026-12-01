//! In-memory snapshots of the addresses and routes a backend owns.
//!
//! A backend has to answer [`crate::TunCtl::addr_li`] and
//! [`crate::TunCtl::route_li`] without a system call, so it keeps what its own
//! calls installed. Every platform repeats the same identity rules: a device
//! holds one prefix per address, a managed route is named by its destination,
//! and Linux additionally keys a route by destination and metric. [`CtlCache`]
//! owns those lists and the identity rules only; the system calls, their errno
//! handling and the platform-specific normal form stay in the backend.

use std::net::Ipv6Addr;

use crate::{Ipv6Cidr, Ipv6Route};

/// Sorted snapshots of one device's IPv6 addresses and routes.
///
/// Every list is ordered by whole value. [`CtlCache::record_addr`] keeps one
/// prefix per address and [`CtlCache::record_route`] one route per destination;
/// a dump fed to [`CtlCache::replace_addr_li`] or
/// [`CtlCache::replace_route_li`] only has its exact duplicates dropped, so a
/// kernel table that lists two metrics for one destination stays visible until
/// the backend removes the stale row.
#[derive(Debug, Default)]
pub struct CtlCache {
  /// Local addresses, one prefix per address.
  addr_li: Vec<Ipv6Cidr>,
  /// Managed routes, sorted by their whole value.
  route_li: Vec<Ipv6Route>,
}

impl CtlCache {
  /// Builds an empty snapshot.
  pub const fn new() -> Self {
    Self {
      addr_li: Vec::new(),
      route_li: Vec::new(),
    }
  }

  /// Current addresses, sorted and deduplicated.
  pub fn addr_li(&self) -> &[Ipv6Cidr] {
    &self.addr_li
  }

  /// Current routes, sorted and deduplicated.
  pub fn route_li(&self) -> &[Ipv6Route] {
    &self.route_li
  }

  /// Replaces the address snapshot with a kernel dump.
  ///
  /// The dump order is the kernel's, so the list is sorted and exact duplicates
  /// are dropped, which is what the membership checks of
  /// [`crate::TunCtl::sync_addr_li`] expect.
  pub fn replace_addr_li(&mut self, addr_li: impl IntoIterator<Item = Ipv6Cidr>) {
    self.addr_li.clear();
    self.addr_li.extend(addr_li);
    self.addr_li.sort_unstable();
    self.addr_li.dedup();
  }

  /// Replaces the route snapshot with a kernel dump, sorted and deduplicated.
  pub fn replace_route_li(&mut self, route_li: impl IntoIterator<Item = Ipv6Route>) {
    self.route_li.clear();
    self.route_li.extend(route_li);
    self.route_li.sort_unstable();
    self.route_li.dedup();
  }

  /// Records a successfully added address.
  ///
  /// A device keeps one prefix per address, so another shape of the same
  /// address replaces the installed one instead of joining it.
  pub fn record_addr(&mut self, cidr: Ipv6Cidr) {
    self.addr_li.retain(|have| have.addr() != cidr.addr());
    insert_sorted(&mut self.addr_li, cidr);
  }

  /// Forgets every shape of `addr`.
  ///
  /// A kernel delete names the address alone, so every shape of it leaves the
  /// snapshot.
  pub fn forget_addr(&mut self, addr: Ipv6Addr) {
    self.addr_li.retain(|have| have.addr() != addr);
  }

  /// The cached shape of `addr`, if any.
  ///
  /// A kernel dump can hold several prefixes for one address, so this returns
  /// the first shape in sorted order rather than promising the only one; use
  /// [`CtlCache::contains_addr`] when an exact shape has to be present.
  pub fn addr(&self, addr: Ipv6Addr) -> Option<&Ipv6Cidr> {
    self.addr_li.iter().find(|have| have.addr() == addr)
  }

  /// Whether the exact shape `cidr` is cached.
  pub fn contains_addr(&self, cidr: Ipv6Cidr) -> bool {
    self.addr_li.binary_search(&cidr).is_ok()
  }

  /// Records a successfully added route.
  ///
  /// A managed route is named by its destination, so another spelling of the
  /// same destination replaces the cached row instead of adding a second one.
  pub fn record_route(&mut self, route: Ipv6Route) {
    self.route_li.retain(|have| have.dst != route.dst);
    insert_sorted(&mut self.route_li, route);
  }

  /// Forgets the route cached for `dst`.
  pub fn forget_route(&mut self, dst: Ipv6Cidr) {
    self.route_li.retain(|have| have.dst != dst);
  }

  /// Records a successfully added route keyed by destination and metric.
  ///
  /// Linux keys a managed row that way, so an add replaces only the row it
  /// matched and leaves another metric of the same destination visible.
  pub fn record_route_at(&mut self, route: Ipv6Route) {
    self
      .route_li
      .retain(|have| !(have.dst == route.dst && have.metric == route.metric));
    insert_sorted(&mut self.route_li, route);
  }

  /// Forgets the route cached for `dst` with `metric`.
  ///
  /// Linux keys a managed row by destination and metric, so the snapshot uses
  /// the same key when a dump can carry two metrics for one destination.
  pub fn forget_route_at(&mut self, dst: Ipv6Cidr, metric: u32) {
    self
      .route_li
      .retain(|have| !(have.dst == dst && have.metric == metric));
  }

  /// The cached route for `dst`, if any.
  pub fn route(&self, dst: Ipv6Cidr) -> Option<&Ipv6Route> {
    self.route_li.iter().find(|have| have.dst == dst)
  }

  /// The cached route for `dst` with `metric`, if any.
  pub fn route_at(&self, dst: Ipv6Cidr, metric: u32) -> Option<&Ipv6Route> {
    self
      .route_li
      .iter()
      .find(|have| have.dst == dst && have.metric == metric)
  }

  /// The first cached route for `dst` whose metric is not `metric`.
  ///
  /// Linux replaces the row it is about to retune with another metric of the
  /// same destination, and a dump can carry several such rows, so this walks
  /// the whole snapshot instead of looking only at [`CtlCache::route`]'s first
  /// entry.
  pub fn route_other_metric(&self, dst: Ipv6Cidr, metric: u32) -> Option<&Ipv6Route> {
    self
      .route_li
      .iter()
      .find(|have| have.dst == dst && have.metric != metric)
  }

  /// Clears the preferred source of every route that named `addr`.
  ///
  /// A kernel that drops an address also drops the source a route pinned to it,
  /// but keeps the route; the snapshot then has to say the same without a
  /// system call. Clearing the source can change the sort key, so the list is
  /// reordered.
  pub fn clear_pref_src(&mut self, addr: Ipv6Addr) {
    if !self
      .route_li
      .iter()
      .any(|route| route.pref_src == Some(addr))
    {
      return;
    }
    for route in &mut self.route_li {
      if route.pref_src == Some(addr) {
        route.pref_src = None;
      }
    }
    self.route_li.sort_unstable();
  }
}

/// Inserts `item` into an already sorted list, replacing an equal one.
fn insert_sorted<T: Ord>(li: &mut Vec<T>, item: T) {
  match li.binary_search(&item) {
    Ok(at) => li[at] = item,
    Err(at) => li.insert(at, item),
  }
}

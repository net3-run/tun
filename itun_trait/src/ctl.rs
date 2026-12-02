//! Control plane: configuration commands, the synchronous device handle and
//! the asynchronous submission sink.

use core::future::Future;

use crate::{Ipv6Cidr, Ipv6Route, Result};

/// One control-plane request.
///
/// The `Sync*List` variants replace a whole set in one submission, which lets a
/// caller reconcile after a reconnect without replaying every add and remove.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CtlCmd {
  /// Change the interface MTU.
  SetMtu(u32),
  /// Add a local IPv6 address.
  AddAddr(Ipv6Cidr),
  /// Remove a local IPv6 address.
  DelAddr(Ipv6Cidr),
  /// Replace the local IPv6 address set.
  SyncAddrList(Vec<Ipv6Cidr>),
  /// Add a route.
  AddRoute(Ipv6Route),
  /// Remove a route.
  DelRoute(Ipv6Route),
  /// Replace the route set.
  SyncRouteList(Vec<Ipv6Route>),
}

/// Device handle used by the core thread that owns the queues.
///
/// Every method is synchronous because the caller already runs on the device
/// core and holds exclusive access: a control change costs one device call on
/// the fast path, not a round trip through another thread.
pub trait TunCtl {
  /// Interface name this device carries.
  fn name(&self) -> &str;

  /// System interface index.
  fn if_idx(&self) -> u32;

  /// Current MTU.
  fn mtu(&self) -> u32;

  /// Changes the MTU.
  ///
  /// The device geometry is fixed when it opens, so an MTU above what the
  /// receive block holds is refused with [`crate::TunError::NoSpace`] instead of
  /// letting the kernel hand over frames the queue cannot read.
  fn set_mtu(&mut self, mtu: u32) -> Result<()>;

  /// Adds a local IPv6 address.
  ///
  /// A device holds at most one prefix per address, so a second add for the
  /// same address replaces the prefix of the live entry. Linux implements the
  /// replacement as a delete followed by an add, which clears the preferred
  /// source of the routes that pinned the old shape; macOS and Windows keep it.
  ///
  /// An address [`Ipv6Cidr::is_claimable`] rejects (link-local, multicast,
  /// loopback or unspecified) is refused with
  /// [`crate::TunError::NotSupported`]: link-local belongs to the kernel's own
  /// address configuration and never appears in [`TunCtl::addr_li`], and the
  /// rest have no meaning as an interface address.
  fn add_addr(&mut self, cidr: Ipv6Cidr) -> Result<()>;

  /// Removes a local IPv6 address.
  ///
  /// The address alone names the entry, so any prefix it carries is removed. An
  /// address that is already absent succeeds; an address
  /// [`Ipv6Cidr::is_claimable`] rejects is refused like an add.
  ///
  /// A route that named this address as its preferred source loses that source
  /// on devices that carry one (Linux and macOS): the kernel clears it, so a
  /// caller that still needs the source re-issues the route. An add with the
  /// same metric is answered as already routed and does not rewrite the row, so
  /// [`TunCtl::sync_route_li`] (one delete plus one add) is the way back.
  fn del_addr(&mut self, cidr: Ipv6Cidr) -> Result<()>;

  /// Current local IPv6 addresses.
  ///
  /// The order is unspecified, so a caller compares by membership rather than
  /// by slice.
  fn addr_li(&self) -> &[Ipv6Cidr];

  /// Adds a route.
  ///
  /// A destination the kernel already routes satisfies the request and reports
  /// success. The snapshot only holds entries this backend's protocol label owns
  /// or successfully installed, so a route the system put in place for itself,
  /// such as the on-link route of an interface address, is never recorded and a
  /// later [`TunCtl::sync_route_li`] never removes it. A row another process
  /// installs under the backend's own protocol label looks like a managed row
  /// to a dump and is adopted; the label is shared, not exclusive. A plain add does not
  /// reconcile attributes: Linux replaces its managed row only when the metric
  /// differs (the kernel keys a row by destination and metric), Windows
  /// rewrites the metric of its own row, and macOS keeps whatever it holds.
  /// Changing a preferred source or metric is what [`TunCtl::sync_route_li`]
  /// does, as one delete plus one add.
  /// macOS routes by prefix
  /// alone and cannot report the owning interface, so a prefix another
  /// interface already routes answers success there as well. Windows keys a
  /// forward row by interface, destination and next hop, so a row with a real
  /// next hop does not block the on-link row this call installs.
  fn add_route(&mut self, route: Ipv6Route) -> Result<()>;

  /// Removes a route.
  ///
  /// A route that is already absent succeeds. A row the system installed for
  /// itself is left in place and also succeeds, because no managed route is
  /// left for that destination: the backends delete from their snapshot, so a
  /// shape that only matches a kernel row is not issued to the kernel.
  ///
  /// macOS and Windows name the entry by destination, so a different preferred
  /// source or metric still removes it. Linux matches destination, interface and
  /// metric, and rewrites metric `0` to the kernel default before the match, so
  /// `0` names that default row instead of acting as a wildcard.
  fn del_route(&mut self, route: Ipv6Route) -> Result<()>;

  /// Current routes.
  ///
  /// Mirrors [`TunCtl::addr_li`] so the default [`TunCtl::sync_route_li`] can
  /// compute a minimal diff. The order is unspecified, and an entry is stored in
  /// the form [`TunCtl::norm_route`] returns, so a caller compares through that
  /// method rather than by slice or by a raw request.
  fn route_li(&self) -> &[Ipv6Route];

  /// The form a route takes on this device.
  ///
  /// The default masks the destination to its network and folds an unspecified
  /// preferred source, which is what every kernel stores. A backend whose
  /// kernel rewrites another field before returning it overrides this, so the
  /// wanted list, the request and the snapshot compare equal instead of
  /// differing on a value the caller cannot set.
  ///
  /// An implementation must be idempotent and must return the same form
  /// [`TunCtl::add_route`], [`TunCtl::del_route`] and [`TunCtl::route_li`] use:
  /// [`TunCtl::sync_route_li`] feeds the result back into those calls.
  fn norm_route(&self, route: Ipv6Route) -> Ipv6Route {
    route.masked()
  }

  /// Applies one control command.
  ///
  /// # Errors
  ///
  /// Forwards the failure of the underlying operation.
  fn apply_cmd(&mut self, cmd: CtlCmd) -> Result<()> {
    match cmd {
      CtlCmd::SetMtu(mtu) => self.set_mtu(mtu),
      CtlCmd::AddAddr(cidr) => self.add_addr(cidr),
      CtlCmd::DelAddr(cidr) => self.del_addr(cidr),
      CtlCmd::SyncAddrList(addr_li) => self.sync_addr_li(&addr_li),
      CtlCmd::AddRoute(route) => self.add_route(route),
      CtlCmd::DelRoute(route) => self.del_route(route),
      CtlCmd::SyncRouteList(route_li) => self.sync_route_li(&route_li),
    }
  }

  /// Reconciles the local IPv6 addresses with `want` using minimal edits.
  ///
  /// Removes stale addresses first, then adds missing ones, and skips both
  /// sides of the work for an entry already present with the same prefix, so a
  /// repeated sync issues no system call. The same address with another prefix
  /// is one delete plus one add.
  ///
  /// A device holds one prefix per address, so a `want` that repeats an address
  /// keeps the last spelling: applying them in order would leave only that one,
  /// and comparing both would flip the prefix on every call. Changing the
  /// prefix is a delete plus an add, so a route pinned to that address loses
  /// its source exactly as [`TunCtl::del_addr`] describes; re-issue the route
  /// through [`TunCtl::sync_route_li`] to restore it.
  ///
  /// This reconciles the whole device: on a device shared by several virtual
  /// networks it removes the addresses the other networks claimed, so a shared
  /// device changes addresses with [`TunCtl::add_addr`] and
  /// [`TunCtl::del_addr`] instead.
  ///
  /// # Errors
  ///
  /// Stops at the first failing add or remove and returns its error.
  fn sync_addr_li(&mut self, want: &[Ipv6Cidr]) -> Result<()> {
    // Snapshot first: the loop below needs `&mut self` while it still reads
    // the current set. The control path is cold, so one small allocation is
    // cheaper than an index dance that re-borrows the device.
    let have = self.addr_li().to_vec();
    // One spelling per address, and the last one wins: that is what applying
    // the list in order would leave on the device.
    let mut want_li: Vec<Ipv6Cidr> = Vec::with_capacity(want.len());
    for cidr in want {
      want_li.retain(|kept| kept.addr() != cidr.addr());
      want_li.push(*cidr);
    }
    sync_diff(
      self,
      &have,
      &want_li,
      |this, cidr| this.del_addr(cidr),
      |this, cidr| this.add_addr(cidr),
    )
  }

  /// Reconciles the routes with `want`, mirroring [`TunCtl::sync_addr_li`].
  ///
  /// This reconciles the whole device: on a device shared by several virtual
  /// networks it removes the routes the other networks claimed, so a shared
  /// device changes routes with [`TunCtl::add_route`] and
  /// [`TunCtl::del_route`] instead.
  ///
  /// A route is compared by its masked destination, its preferred source and its
  /// metric, both sides through [`TunCtl::norm_route`]: a repeated sync issues no
  /// system call for an entry this backend installed and a changed attribute
  /// produces one delete plus one add. A prefix the system owns is re-offered
  /// every sync and answers success, because the snapshot must not adopt it. A
  /// backend whose wire format cannot carry an attribute still reports the
  /// installed entry in the requested shape, so the difference is visible in
  /// [`TunCtl::route_li`] but never reaches the system routing table; see
  /// [`Ipv6Route::pref_src`] and [`Ipv6Route::metric`] for which platforms carry
  /// them. A caller that spells the same prefix with host bits set still matches
  /// what is installed, and a `want` that repeats a destination keeps the first
  /// entry, because the contract tracks one managed route per destination.
  ///
  /// # Errors
  ///
  /// Stops at the first failing add or remove and returns its error.
  fn sync_route_li(&mut self, want: &[Ipv6Route]) -> Result<()> {
    let mut want_li: Vec<Ipv6Route> = Vec::with_capacity(want.len());
    for route in want.iter().map(|route| self.norm_route(*route)) {
      if !want_li.iter().any(|kept| kept.dst == route.dst) {
        want_li.push(route);
      }
    }
    // Snapshot first: the loops below need `&mut self` while they still read the
    // current set, the same reason `sync_addr_li` copies its list. Removals run
    // first, so a destination is never present twice on the device.
    let have_li: Vec<Ipv6Route> = self
      .route_li()
      .iter()
      .map(|route| self.norm_route(*route))
      .collect();
    // A destination is removed when it is absent from `want` or carries another
    // preferred source or metric, and added when it is missing or differs; both
    // directions key on the destination so a repeated sync settles instead of
    // flipping between two spellings.
    let stale_li: Vec<Ipv6Route> = have_li
      .iter()
      .filter(|have| {
        want_li
          .iter()
          .find(|want| want.dst == have.dst)
          .is_none_or(|want| want != *have)
      })
      .copied()
      .collect();
    let missing_li: Vec<Ipv6Route> = want_li
      .iter()
      .filter(|want| {
        have_li
          .iter()
          .find(|have| have.dst == want.dst)
          .is_none_or(|have| have != *want)
      })
      .copied()
      .collect();
    // Removals first, so a destination is never present twice: the device holds
    // one route per prefix.
    for stale in &stale_li {
      self.del_route(*stale)?;
    }
    for route in &missing_li {
      self.add_route(*route)?;
    }
    Ok(())
  }
}

/// Asynchronous control handle handed to downstream tasks.
///
/// An implementation may live on another core, so every method takes `&self`
/// and returns a bare future: no `Send` bound, no boxed future, no lock in the
/// signature. The shortcut methods mirror [`TunCtl`] so a task writes the same
/// call whether it holds the device or a handle to it.
pub trait CtlSink {
  /// Submits one command and resolves once the device has applied it.
  fn submit<'a>(&'a self, cmd: CtlCmd) -> impl Future<Output = Result<()>> + use<'a, Self>;

  /// Changes the MTU.
  fn set_mtu<'a>(&'a self, mtu: u32) -> impl Future<Output = Result<()>> + use<'a, Self> {
    self.submit(CtlCmd::SetMtu(mtu))
  }

  /// Adds a local IPv6 address.
  fn add_addr<'a>(&'a self, cidr: Ipv6Cidr) -> impl Future<Output = Result<()>> + use<'a, Self> {
    self.submit(CtlCmd::AddAddr(cidr))
  }

  /// Removes a local IPv6 address.
  fn del_addr<'a>(&'a self, cidr: Ipv6Cidr) -> impl Future<Output = Result<()>> + use<'a, Self> {
    self.submit(CtlCmd::DelAddr(cidr))
  }

  /// Replaces the local IPv6 address set.
  ///
  /// Like [`TunCtl::sync_addr_li`] this reconciles the whole device, so a
  /// device shared by several networks uses [`CtlSink::add_addr`] and
  /// [`CtlSink::del_addr`] instead.
  fn sync_addr_li<'a>(
    &'a self,
    addr_li: Vec<Ipv6Cidr>,
  ) -> impl Future<Output = Result<()>> + use<'a, Self> {
    self.submit(CtlCmd::SyncAddrList(addr_li))
  }

  /// Adds a route.
  fn add_route<'a>(&'a self, route: Ipv6Route) -> impl Future<Output = Result<()>> + use<'a, Self> {
    self.submit(CtlCmd::AddRoute(route))
  }

  /// Removes a route.
  fn del_route<'a>(&'a self, route: Ipv6Route) -> impl Future<Output = Result<()>> + use<'a, Self> {
    self.submit(CtlCmd::DelRoute(route))
  }

  /// Replaces the route set, reconciling the whole device like
  /// [`CtlSink::sync_addr_li`].
  fn sync_route_li<'a>(
    &'a self,
    route_li: Vec<Ipv6Route>,
  ) -> impl Future<Output = Result<()>> + use<'a, Self> {
    self.submit(CtlCmd::SyncRouteList(route_li))
  }
}

/// Minimal-diff walk of `TunCtl::sync_addr_li`.
///
/// Deletes everything `have` holds that `want` dropped, then adds everything
/// `want` holds that `have` misses, skipping duplicates inside `want`.
fn sync_diff<C: TunCtl + ?Sized, T: PartialEq + Copy>(
  ctl: &mut C,
  have: &[T],
  want: &[T],
  mut del: impl FnMut(&mut C, T) -> Result<()>,
  mut add: impl FnMut(&mut C, T) -> Result<()>,
) -> Result<()> {
  for stale in have.iter().filter(|item| !want.contains(item)) {
    del(ctl, *stale)?;
  }
  for (idx, item) in want.iter().enumerate() {
    if !have.contains(item) && !want[..idx].contains(item) {
      add(ctl, *item)?;
    }
  }
  Ok(())
}

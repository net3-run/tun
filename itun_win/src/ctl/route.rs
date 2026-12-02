//! On-link IPv6 forward rows.

use std::net::Ipv6Addr;

use itun_trait::{Ipv6Cidr, Ipv6Route, Result as TunResult, TunCtl, TunError};
use windows_sys::Win32::{
  Foundation::NO_ERROR,
  NetworkManagement::IpHelper::{
    CreateIpForwardEntry2, DeleteIpForwardEntry2, GetIpForwardEntry2, GetIpForwardTable2,
    InitializeIpForwardEntry, MIB_IPFORWARD_ROW2, MIB_IPFORWARD_TABLE2, SetIpForwardEntry2,
  },
  Networking::WinSock::MIB_IPPROTO_NETMGMT,
};

use super::{MibTable, WinTunCtl, luid_value, query_table, sockaddr_v6, v6_addr};
use crate::{
  Error, Result,
  error::{WIN32_NOT_FOUND, WIN32_OBJECT_ALREADY_EXISTS, is_gone},
};

impl MibTable for MIB_IPFORWARD_TABLE2 {
  type Row = MIB_IPFORWARD_ROW2;

  fn count(&self) -> usize {
    self.NumEntries as usize
  }

  fn rows(&self) -> *const Self::Row {
    self.Table.as_ptr()
  }
}

impl WinTunCtl {
  /// Reads the IPv6 routes this backend's protocol owns on the interface.
  ///
  /// Mirrors [`super::WinTunCtl::query_addr_li`]: a reopened adapter keeps the
  /// routes of earlier runs, so seeding the cache lets [`TunCtl::sync_route_li`]
  /// skip them instead of failing with `ERROR_OBJECT_ALREADY_EXISTS`.
  pub(super) fn query_route_li(&self) -> Result<Vec<Ipv6Route>> {
    let want = luid_value(&self.adapter.luid);
    query_table::<MIB_IPFORWARD_TABLE2, _>("GetIpForwardTable2", GetIpForwardTable2, |row| {
      if luid_value(&row.InterfaceLuid) != want || row.Protocol != MIB_IPPROTO_NETMGMT {
        return None;
      }
      // This backend installs on-link routes only, so an entry with a real
      // next hop is not one it could delete or recreate; keeping it in the
      // snapshot would make a reconcile act on a route it cannot address.
      if v6_addr(&row.NextHop) != Some(Ipv6Addr::UNSPECIFIED) {
        return None;
      }
      let addr = v6_addr(&row.DestinationPrefix.Prefix)?;
      // The system installs the link-local and multicast prefixes on every
      // interface itself, so they are not this backend's to claim or release;
      // a snapshot that held them would delete them on the next reconcile.
      if addr.is_unicast_link_local() || addr.is_multicast() {
        return None;
      }
      let dst = Ipv6Cidr::new(addr, row.DestinationPrefix.PrefixLength).ok()?;
      // The snapshot keeps the masked form, like the write path. A forward row
      // has no preferred-source column, so a route installed with one reads
      // back as `None` and the next reconcile rewrites it once.
      Some(Ipv6Route::new(dst.network(), None, row.Metric))
    })
  }

  /// Builds the identity fields `GetIpForwardEntry2` matches a route on.
  fn route_key(&self, route: &Ipv6Route) -> MIB_IPFORWARD_ROW2 {
    let mut row = MIB_IPFORWARD_ROW2::default();
    // SAFETY: `row` is writable storage that the call initializes with the
    // documented defaults.
    unsafe { InitializeIpForwardEntry(&raw mut row) };
    // The initializer marks the row as a loopback, auto-configured and
    // published route; a static on-link route for a tunnel is none of those.
    row.Loopback = false;
    row.AutoconfigureAddress = false;
    row.Publish = false;
    row.InterfaceLuid = self.adapter.luid;
    row.DestinationPrefix.Prefix = sockaddr_v6(route.dst.network().addr());
    row.DestinationPrefix.PrefixLength = route.dst.prefix();
    // A layer-3 TUN has no next hop: the destination is on-link.
    row.NextHop = sockaddr_v6(Ipv6Addr::UNSPECIFIED);
    // `InitializeIpForwardEntry` leaves an illegal placeholder here, and the
    // create call rejects one above the prefix length.
    row.SitePrefixLength = 0;
    row
  }

  /// Builds the forward row `CreateIpForwardEntry2` installs.
  fn route_row(&self, route: &Ipv6Route) -> MIB_IPFORWARD_ROW2 {
    let mut row = self.route_key(route);
    row.Metric = route.metric;
    row.Protocol = MIB_IPPROTO_NETMGMT;
    row.ValidLifetime = u32::MAX;
    row.PreferredLifetime = u32::MAX;
    row.Immortal = true;
    // Windows has no preferred-source field on a forward row, so
    // `Ipv6Route::pref_src` only participates in the cached diff.
    row
  }
}

impl WinTunCtl {
  /// Adds one on-link route and refreshes the snapshot.
  pub(super) fn route_add(&mut self, route: Ipv6Route) -> TunResult<()> {
    // The kernel stores a route by its network, and a reopened device seeds the
    // snapshot from the kernel, so the request and the cache both use the masked
    // form; a caller that spells the same network with host bits set lands on
    // one entry instead of failing the duplicate check.
    let route = self.norm_route(route);
    let row = self.route_row(&route);
    // SAFETY: `row` is fully initialized and describes one on-link IPv6 route.
    let code = unsafe { CreateIpForwardEntry2(&raw const row) };
    if code != NO_ERROR {
      // A forward row has no preferred-source column, and the identity
      // `GetIpForwardEntry2` matches on is the destination prefix plus the next
      // hop (always `::` here) and the interface. An entry an earlier session
      // installed therefore matches whatever metric it still carries; it is
      // treated as success so a reopen `sync_route_li` stays idempotent instead
      // of failing the whole diff with `AlreadyExists`.
      if code == WIN32_OBJECT_ALREADY_EXISTS {
        // The entry exists but with whatever metric it was created with;
        // `CreateIpForwardEntry2` never updates one. Writing the requested
        // metric back makes the claim take effect instead of silently keeping
        // the old value.
        let mut installed = self.route_key(&route);
        // SAFETY: `installed` names the entry by destination, next hop and
        // interface, and the call fills the rest of the row.
        let got = unsafe { GetIpForwardEntry2(&raw mut installed) };
        if got != NO_ERROR {
          // Win32 keys a forward row by interface, destination and next hop,
          // so the create above normally reports a duplicate only for this
          // exact row. `GetIpForwardEntry2` can still miss it if the row moved
          // between the two calls; reporting `NOT_FOUND` there would hide the
          // duplicate the create already named, hence the fallback.
          return Err(if got == WIN32_NOT_FOUND {
            TunError::AlreadyExists
          } else {
            Error::Win32 {
              call: "GetIpForwardEntry2",
              code: got,
            }
            .into()
          });
        }
        // Only a row this backend wrote belongs to us. Windows installs an
        // on-link row for every address the interface owns, and
        // `CreateIpForwardEntry2` reports that row as a duplicate too; changing
        // its metric or caching it would let a later delete remove the system's
        // own route, which the address still needs.
        if installed.Protocol != MIB_IPPROTO_NETMGMT {
          // The system owns this destination, so a cached entry for it is stale
          // and must not be reported or deleted later.
          self.cache.forget_route(route.dst);
          return Ok(());
        }
        if installed.Metric != route.metric {
          installed.Metric = route.metric;
          // `CreateIpForwardEntry2` refuses a site prefix longer than the
          // destination, and `SetIpForwardEntry2` has no such check; the row
          // read back can carry a stale site length, so it is cleared.
          installed.SitePrefixLength = 0;
          // SAFETY: `installed` was filled by `GetIpForwardEntry2` and only the
          // metric and site length, which `SetIpForwardEntry2` accepts, were
          // edited.
          let set = unsafe { SetIpForwardEntry2(&raw const installed) };
          if set != NO_ERROR {
            return Err(
              Error::Win32 {
                call: "SetIpForwardEntry2",
                code: set,
              }
              .into(),
            );
          }
        }
        // One route per destination: the entry the kernel holds replaces
        // whatever the snapshot had for the same network, in the requested
        // form the diff compares.
        self.cache.record_route(route);
        return Ok(());
      }
      return Err(
        Error::Win32 {
          call: "CreateIpForwardEntry2",
          code,
        }
        .into(),
      );
    }
    // A create can succeed while the snapshot still holds a stale entry for the
    // same network, for instance after an external delete; keeping one entry per
    // destination is what the kernel guarantees.
    self.cache.record_route(route);
    Ok(())
  }

  /// Removes one on-link route and forgets it in the snapshot.
  pub(super) fn route_del(&mut self, route: Ipv6Route) -> TunResult<()> {
    let route = self.norm_route(route);
    // Only a destination this handle recorded names a managed row. A shape
    // that happens to match a kernel or host row (for example a NETMGMT route
    // another process added after `open`) is left in place.
    if self.cache.route(route.dst).is_none() {
      return Ok(());
    }
    let mut row = self.route_key(&route);
    // `DeleteIpForwardEntry2` expects the row an entry was read into, so fetch
    // it first; a row an external change removed answers `ERROR_NOT_FOUND` and
    // converges below instead of deleting a different route.
    // SAFETY: `row` names the route by destination, next hop and interface.
    let code = unsafe { GetIpForwardEntry2(&raw mut row) };
    if code != NO_ERROR {
      if is_gone(code) {
        // The entry is gone, so the snapshot forgets it as well; leaving it there
        // would make every later reconcile fail on the same missing route. A
        // delete of an absent route reaches the state the caller asked for.
        self.cache.forget_route(route.dst);
        return Ok(());
      }
      return Err(
        Error::Win32 {
          call: "GetIpForwardEntry2",
          code,
        }
        .into(),
      );
    }
    // A row the kernel installed on its own, such as the on-link route of an
    // address this interface owns, is not ours to remove; the snapshot forgets
    // it and the request succeeds because no managed route is left.
    if row.Protocol != MIB_IPPROTO_NETMGMT {
      self.cache.forget_route(route.dst);
      return Ok(());
    }
    // SAFETY: `row` now holds the entry returned by `GetIpForwardEntry2`.
    let code = unsafe { DeleteIpForwardEntry2(&raw const row) };
    if code != NO_ERROR {
      if is_gone(code) {
        // The row disappeared between the read and the delete, which is the
        // state the caller asked for.
        self.cache.forget_route(route.dst);
        return Ok(());
      }
      return Err(
        Error::Win32 {
          call: "DeleteIpForwardEntry2",
          code,
        }
        .into(),
      );
    }
    // The delete matched on the destination prefix, so the cache entry is
    // forgotten by the same key; comparing every field would strand an entry
    // whose metric differs from the one the kernel held, and the next
    // reconcile would then try to delete it again.
    self.cache.forget_route(route.dst);
    Ok(())
  }
}

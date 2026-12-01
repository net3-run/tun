//! IPv6 address snapshot of a `utun` interface.
//!
//! Addresses are applied with `SIOCAIFADDR_IN6` and `SIOCDIFADDR_IN6` and
//! re-read from `getifaddrs`; the snapshot keeps one shape per address and
//! neutralizes the preferred source of routes that named a removed address.

use std::{
  ffi::{CStr, c_void},
  io::Error as IoError,
  mem::size_of,
  net::Ipv6Addr,
  os::fd::AsRawFd,
  ptr,
};

use itun_trait::{Ipv6Cidr, Ipv6Route, TunError};
use libc::{
  AF_INET6, IN6_IFF_NODAD, SIOCAIFADDR_IN6, SIOCDIFADDR_IN6, freeifaddrs, getifaddrs, ifaddrs,
  in6_addr, in6_aliasreq, in6_ifreq, sockaddr_in6,
};

use super::{MacTunCtl, copy_ifname, ioctl_ok, zeroed};

impl MacTunCtl {
  /// Re-reads the local IPv6 addresses from `getifaddrs`.
  ///
  /// Link-local addresses are skipped: the kernel adds one to every interface
  /// and the sync helpers must never try to remove it.
  ///
  /// # Errors
  ///
  /// Returns the `getifaddrs` failure.
  pub fn refresh_addr_li(&mut self) -> crate::Result<()> {
    let addr_li = query_addr_li(&self.name)?;
    self.cache.replace_addr_li(addr_li);
    Ok(())
  }

  /// Adds one IPv6 address with duplicate-address detection disabled.
  ///
  /// Another prefix of the same address is removed first, so a failure on the
  /// add leaves the address absent instead of half-reshaped: the replacement
  /// is not atomic. Removing an address makes the kernel drop the binding of
  /// every route that preferred it, so those routes are written again once the
  /// address is back.
  pub(super) fn add_addr_impl(&mut self, cidr: Ipv6Cidr) -> crate::Result<()> {
    // The kernel owns the link-local address of the interface, and the
    // snapshot never lists it; accepting the claim would leave an entry that
    // can never be reconciled, so the request fails where the caller can see
    // it.
    if !cidr.is_claimable() {
      return Err(TunError::NotSupported.into());
    }
    // Darwin keeps the prefix of an address that already exists: the alias
    // ioctl answers success and leaves the old mask in place. The contract
    // says one prefix per address, so another shape is removed first, which
    // also makes the add below create a fresh entry.
    let stale_li: Vec<Ipv6Cidr> = self
      .cache
      .addr_li()
      .iter()
      .filter(|have| have.addr() == cidr.addr() && **have != cidr)
      .copied()
      .collect();
    // The routes that preferred this address are captured before the removal:
    // it rewrites them without a source, and they carry the source again once
    // the address is back. A fresh install needs the same pass, because a
    // route added while the address was absent was recorded with the source
    // and the kernel silently ignored it. A plain repeat add has no work.
    let installed = self.cache.addr(cidr.addr()).is_some();
    let pinned_li = if stale_li.is_empty() && installed {
      Vec::new()
    } else {
      self.pinned_route_li(cidr.addr())
    };
    for stale in stale_li {
      self.del_addr_impl(stale)?;
    }
    let mut req: in6_aliasreq = zeroed();
    copy_ifname(&mut req.ifra_name, &self.name)?;
    fill_sin6(&mut req.ifra_addr, cidr.addr().octets());
    fill_sin6(&mut req.ifra_prefixmask, cidr.mask_u128().to_be_bytes());
    req.ifra_flags = IN6_IFF_NODAD;
    req.ifra_lifetime.ia6t_vltime = u32::MAX;
    req.ifra_lifetime.ia6t_pltime = u32::MAX;
    match ioctl_ok(
      self.ctl_fd.as_raw_fd(),
      SIOCAIFADDR_IN6,
      (&raw mut req).cast::<c_void>(),
    ) {
      Ok(()) => {}
      // Darwin reports a duplicate address from this ioctl as success after
      // updating it in place, so this arm is defensive: the read-back below
      // decides instead of caching a shape the device may not hold.
      Err(err) if err.is_errno(libc::EEXIST) => {}
      Err(err) => return Err(err),
    }
    // The alias ioctl can accept the request without changing the mask, so
    // the snapshot is re-read instead of assuming the requested shape.
    if self.refresh_addr_li().is_err() {
      // The ioctl already took effect. Leaving the entry out of the snapshot
      // would let the whole-device reconcile miss it, so a later teardown could
      // never remove the address. The recorded shape is the requested one and
      // may lag the kernel until the next successful read-back.
      self.cache.record_addr(cidr);
      // The removal above recorded the pinned routes without a source, and the
      // address is back, so they are restored even though the snapshot could
      // not be read.
      self.restore_pinned_route_li(&pinned_li)?;
      return Ok(());
    }
    if !self.cache.contains_addr(cidr) {
      return Err(TunError::AlreadyExists.into());
    }
    // The address is installed again, so the routes that pinned it can carry
    // their preferred source once more.
    self.restore_pinned_route_li(&pinned_li)?;
    Ok(())
  }

  /// Removes one IPv6 address.
  pub(super) fn del_addr_impl(&mut self, cidr: Ipv6Cidr) -> crate::Result<()> {
    if !cidr.is_claimable() {
      return Err(TunError::NotSupported.into());
    }
    let mut req: in6_ifreq = zeroed();
    copy_ifname(&mut req.ifr_name, &self.name)?;
    let mut sa: sockaddr_in6 = zeroed();
    fill_sin6(&mut sa, cidr.addr().octets());
    req.ifr_ifru.ifru_addr = sa;
    match ioctl_ok(
      self.ctl_fd.as_raw_fd(),
      SIOCDIFADDR_IN6,
      (&raw mut req).cast::<c_void>(),
    ) {
      Ok(()) => {}
      // An address that is already absent satisfies the request; treating it
      // as a failure would leave a snapshot entry every later reconcile
      // fails on.
      Err(err) if err.is_gone_addr() => {}
      Err(err) => return Err(err),
    }
    // The kernel deletes by address and ignores the prefix, so the snapshot
    // drops every shape of this address. A route that preferred this address
    // can no longer name it: the kernel keeps the row and lets the system
    // choose a source, so the snapshot says the same without a system call.
    self.cache.forget_addr(cidr.addr());
    self.cache.clear_pref_src(cidr.addr());
    Ok(())
  }

  /// Reinstalls the routes captured before an address was replaced.
  ///
  /// Every route is attempted, so one failure does not keep the others without
  /// their preferred source; the first error is returned after the pass. The
  /// row is written again from scratch because the destination already exists
  /// without a source and an add would be answered with `EEXIST`.
  ///
  /// The snapshot follows the delete, not the add: once the delete succeeded
  /// the kernel no longer holds the row, so recording it (even without a
  /// source) would report a route that is not there and let a later delete
  /// remove a row owned by someone else. Only a failed delete leaves the row,
  /// which is then recorded without its source.
  fn restore_pinned_route_li(&mut self, pinned_li: &[Ipv6Route]) -> crate::Result<()> {
    let mut first = None;
    for route in pinned_li {
      if let Err(err) = self.del_route_impl(*route) {
        self.neutralize_route(*route);
        first.get_or_insert(err);
        continue;
      }
      if let Err(err) = self.add_route_impl(*route) {
        // The kernel row is gone now. Put the destination back without the
        // source before giving up: losing the source is recoverable, while
        // black-holing the destination is not, and the transient failure
        // that lost the source may not repeat for a second add. The snapshot
        // follows whichever shape the kernel accepted.
        if self
          .add_route_impl(Ipv6Route::new(route.dst, None, route.metric))
          .is_err()
        {
          self.cache.forget_route(route.dst);
        }
        first.get_or_insert(err);
      }
    }
    match first {
      Some(err) => Err(err),
      None => Ok(()),
    }
  }

  /// Records that `route` holds no preferred source.
  fn neutralize_route(&mut self, route: Ipv6Route) {
    self
      .cache
      .record_route(Ipv6Route::new(route.dst, None, route.metric));
  }

  /// The routes whose preferred source is `addr`, in snapshot order.
  fn pinned_route_li(&self, addr: Ipv6Addr) -> Vec<Ipv6Route> {
    self
      .cache
      .route_li()
      .iter()
      .filter(|route| route.pref_src == Some(addr))
      .copied()
      .collect()
  }
}

/// Fills one Darwin `sockaddr_in6` with an IPv6 address.
fn fill_sin6(sa: &mut sockaddr_in6, addr: [u8; 16]) {
  sa.sin6_len = size_of::<sockaddr_in6>() as u8;
  sa.sin6_family = AF_INET6 as u8;
  sa.sin6_port = 0;
  sa.sin6_flowinfo = 0;
  sa.sin6_addr = in6_addr { s6_addr: addr };
  sa.sin6_scope_id = 0;
}

/// Collects the global IPv6 addresses of `name`.
fn query_addr_li(name: &str) -> crate::Result<Vec<Ipv6Cidr>> {
  let mut head: *mut ifaddrs = ptr::null_mut();
  // SAFETY: `head` is a writable pointer that `getifaddrs` fills with either
  // null or a list it owns.
  if unsafe { getifaddrs(&raw mut head) } != 0 {
    return Err(IoError::last_os_error().into());
  }
  let mut addr_li = Vec::new();
  let mut cur = head;
  while !cur.is_null() {
    // SAFETY: `cur` is a node of the list `getifaddrs` just returned.
    let ifa = unsafe { &*cur };
    if !ifa.ifa_addr.is_null() && !ifa.ifa_name.is_null() {
      // SAFETY: `ifa_addr` belongs to the node and starts with a family tag.
      let family = unsafe { (*ifa.ifa_addr).sa_family };
      // SAFETY: `ifa_name` is a NUL-terminated string owned by the node.
      let ifname = unsafe { CStr::from_ptr(ifa.ifa_name) };
      if family == AF_INET6 as u8 && ifname.to_bytes() == name.as_bytes() {
        // SAFETY: the family byte said the address is a `sockaddr_in6`.
        let sin6 = unsafe { &*ifa.ifa_addr.cast::<sockaddr_in6>() };
        let prefix = if ifa.ifa_netmask.is_null() {
          128
        } else {
          // SAFETY: a non-null netmask of an IPv6 address is a `sockaddr_in6`.
          let mask = unsafe { &*ifa.ifa_netmask.cast::<sockaddr_in6>() };
          u128::from_be_bytes(mask.sin6_addr.s6_addr).leading_ones() as u8
        };
        let addr = Ipv6Addr::from(sin6.sin6_addr.s6_addr);
        if !addr.is_unicast_link_local()
          && let Ok(cidr) = Ipv6Cidr::new(addr, prefix)
        {
          addr_li.push(cidr);
        }
      }
    }
    cur = ifa.ifa_next;
  }
  if !head.is_null() {
    // SAFETY: `head` is the list `getifaddrs` returned, released only here.
    unsafe { freeifaddrs(head) };
  }
  Ok(addr_li)
}

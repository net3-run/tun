//! Synchronous control plane: interface flags, MTU, IPv6 addresses and routes.

use std::{
  ffi::CString,
  io, mem,
  os::fd::{AsRawFd, FromRawFd, OwnedFd},
  ptr,
};

use itun_trait::{
  CtlCache, Ipv6Cidr, Ipv6Route, MIN_MTU, Result as TunResult, TunCfg, TunCtl, TunError,
};
use libc::{c_char, c_int};

use crate::{
  Error, Result,
  netlink::{IP6_RT_PRIO_USER, NlSock},
};

/// Linux control handle for one TUN interface.
///
/// The struct caches the interface name, index and MTU because every queue
/// already knows the device. The address and route sets record what this
/// handle installed (or adopted from a dump at open and on a conflicting add),
/// so [`TunCtl`]'s default diffing helpers issue a minimal number of netlink
/// requests; an edit made by another process is not observed until a later
/// refresh point, and a no-op sync cannot repair it.
pub struct LinuxTunCtl {
  /// Interface name assigned by the kernel.
  name: String,
  /// Interface index, used as `RTA_OIF` and the address dump filter.
  if_idx: u32,
  /// Current MTU.
  mtu: u32,
  /// Largest MTU the queue geometry opened with can receive.
  max_mtu: u32,
  /// Socket used for the `SIOCSIF*` ioctls.
  io_fd: OwnedFd,
  /// Netlink route socket.
  nl: NlSock,
  /// Address and route snapshots this handle owns.
  cache: CtlCache,
  /// Whether `TUN_F_USO6` was accepted by the kernel.
  udp_gso: bool,
}

impl LinuxTunCtl {
  /// Builds the control handle for a freshly created interface.
  ///
  /// Applies the configured MTU and snapshots the address and route tables, so
  /// the first [`TunCtl::sync_addr_li`] or [`TunCtl::sync_route_li`] call knows
  /// what the kernel already holds.
  pub(crate) fn new(name: String, cfg: &TunCfg, udp_gso: bool) -> Result<Self> {
    let if_idx = if_index(&name)?;
    // SAFETY: `socket(2)` returns a fresh descriptor or -1; the descriptor is
    // owned by the returned handle.
    let io_fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if io_fd < 0 {
      return Err(Error::Io(io::Error::last_os_error()));
    }
    // SAFETY: `io_fd` is a fresh descriptor returned by `socket(2)`.
    let io_fd = unsafe { OwnedFd::from_raw_fd(io_fd) };
    let mut ctl = Self {
      name,
      if_idx,
      mtu: cfg.mtu,
      max_mtu: cfg.mtu,
      io_fd,
      nl: NlSock::new()?,
      cache: CtlCache::new(),
      udp_gso,
    };
    ctl.apply_mtu(cfg.mtu)?;
    ctl.refresh_addr_li()?;
    ctl.refresh_route_li()?;
    Ok(ctl)
  }

  /// Caps the largest GSO aggregate the device may hand over.
  pub(crate) fn limit_gso_max(&mut self, byte: u32) -> Result<()> {
    self.nl.limit_gso_max(self.if_idx, byte)
  }

  /// Brings the interface up or down.
  ///
  /// Uses `SIOCGIFFLAGS` followed by `SIOCSIFFLAGS` so every unrelated flag
  /// stays untouched. Both directions refresh the address and route snapshots:
  /// coming up adds an address and the routes that follow it, and going down
  /// clears both.
  ///
  /// # Errors
  ///
  /// Forwards an operating-system failure, or [`TunError::PermissionDenied`]
  /// when the caller is not allowed to change interface flags.
  pub fn set_up(&mut self, up: bool) -> TunResult<()> {
    self.set_up_impl(up)?;
    Ok(())
  }

  /// Returns whether UDP segmentation offload was enabled on the device.
  ///
  /// The backend requests `TUN_F_USO6` and falls back to TCP-only offload on
  /// kernels older than 6.2, so a caller that emits [`itun_trait::GsoKind::UdpV6`]
  /// packets can check this first.
  pub fn udp_gso(&self) -> bool {
    self.udp_gso
  }

  /// Applies `mtu` through `SIOCSIFMTU`.
  ///
  /// A larger MTU than the queue was opened with makes the kernel hand over
  /// frames the receive block cannot hold, so it is refused: the geometry is
  /// fixed at open time and only a reopen can widen it.
  fn apply_mtu(&mut self, mtu: u32) -> Result<()> {
    if mtu < MIN_MTU {
      return Err(Error::Tun(TunError::InvalidMtu(mtu)));
    }
    if mtu > self.max_mtu {
      return Err(Error::Tun(TunError::NoSpace));
    }
    let value = c_int::try_from(mtu).map_err(|_| Error::Tun(TunError::InvalidMtu(mtu)))?;
    let mut req = ifreq(&self.name);
    // Writing a `Copy` union field needs no `unsafe`; only reading it would.
    req.ifr_ifru.ifru_mtu = value;
    ifreq_ioctl(self.io_fd.as_raw_fd(), libc::SIOCSIFMTU, &mut req)?;
    self.mtu = mtu;
    Ok(())
  }

  /// Implements [`LinuxTunCtl::set_up`].
  fn set_up_impl(&mut self, up: bool) -> Result<()> {
    let mut req = ifreq(&self.name);
    ifreq_ioctl(self.io_fd.as_raw_fd(), libc::SIOCGIFFLAGS, &mut req)?;
    let up_flag = libc::IFF_UP as libc::c_short;
    // SAFETY: `ifr_ifru` is the union `SIOCSIFFLAGS` reads; the field was
    // filled by the `SIOCGIFFLAGS` call above.
    unsafe {
      if up {
        req.ifr_ifru.ifru_flags |= up_flag;
      } else {
        req.ifr_ifru.ifru_flags &= !up_flag;
      }
    }
    ifreq_ioctl(self.io_fd.as_raw_fd(), libc::SIOCSIFFLAGS, &mut req)?;
    // Bringing the link down makes the kernel drop every address and route on the
    // interface, and bringing it up adds the link-local address back; either way
    // the snapshots have to follow, or a later reconcile believes entries are
    // installed that the kernel already forgot.
    self.refresh_addr_li()?;
    self.refresh_route_li()?;
    Ok(())
  }

  /// Re-reads the IPv6 address set from the kernel.
  ///
  /// The dump order is the kernel's, not ours; [`CtlCache`] sorts and
  /// deduplicates it, so the membership checks of the sync helpers stay valid.
  fn refresh_addr_li(&mut self) -> Result<()> {
    let addr_li = self.nl.addr_li(self.if_idx)?;
    self.cache.replace_addr_li(addr_li);
    Ok(())
  }

  /// Re-reads the managed IPv6 route set from the kernel.
  fn refresh_route_li(&mut self) -> Result<()> {
    let route_li = self.nl.route_li(self.if_idx)?;
    self.cache.replace_route_li(route_li);
    Ok(())
  }
}

impl TunCtl for LinuxTunCtl {
  fn name(&self) -> &str {
    &self.name
  }

  fn if_idx(&self) -> u32 {
    self.if_idx
  }

  fn mtu(&self) -> u32 {
    self.mtu
  }

  /// Resizes the interface MTU in place.
  ///
  /// The receive window is fixed at open time, so only an MTU at or below the
  /// configured one is accepted; anything larger would have the kernel hand over
  /// frames the queue cannot read, and is refused with [`TunError::NoSpace`].
  fn set_mtu(&mut self, mtu: u32) -> TunResult<()> {
    self.apply_mtu(mtu)?;
    Ok(())
  }

  fn add_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    // The kernel owns the link-local address of every interface through
    // addrconf, and the snapshots never list it. Accepting the claim would make
    // it permanent: `EEXIST` on the first add, and the read-back that adopts a
    // kernel shape can never find it, so every reconcile would fail.
    if !cidr.is_claimable() {
      return Err(TunError::NotSupported);
    }
    match self.nl.add_addr(self.if_idx, cidr) {
      Ok(()) => {}
      // `EEXIST` says the host address is already assigned, not that it carries
      // this prefix length: `fd00::1/48` over an installed `fd00::1/64` reports
      // the same errno. The contract says one prefix per address, so another
      // shape of the same address is replaced; a shape the kernel already holds
      // is a no-op.
      Err(Error::Io(err)) if err.raw_os_error() == Some(libc::EEXIST) => {
        self.refresh_addr_li()?;
        if self.cache.contains_addr(cidr) {
          return Ok(());
        }
        let stale_li: Vec<Ipv6Cidr> = self
          .cache
          .addr_li()
          .iter()
          .filter(|have| have.addr() == cidr.addr())
          .copied()
          .collect();
        if stale_li.is_empty() {
          return Err(Error::Io(err).into());
        }
        for stale in stale_li {
          match self.nl.del_addr(self.if_idx, stale) {
            Ok(()) => {}
            // The shape vanished between the read and this call, which is the
            // state the replacement needs.
            Err(Error::Io(err)) if addr_gone(err.raw_os_error()) => {}
            Err(err) => return Err(err.into()),
          }
          self.cache.forget_addr(stale.addr());
        }
        // A delete clears the preferred source of the routes that pinned the
        // old shape, so the route snapshot is re-read before the new address.
        // The address snapshot is re-read as well: the old shape is gone from
        // the kernel, and a later retry must not treat it as still installed.
        self.refresh_route_li()?;
        self.refresh_addr_li()?;
        self.nl.add_addr(self.if_idx, cidr)?;
      }
      Err(err) => return Err(err.into()),
    }
    self.cache.record_addr(cidr);
    Ok(())
  }

  fn del_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    // The link-local address is never in the snapshot and belongs to addrconf,
    // so a request to remove it is rejected for the same reason as an add.
    if !cidr.is_claimable() {
      return Err(TunError::NotSupported);
    }
    match self.nl.del_addr(self.if_idx, cidr) {
      Ok(()) => {
        // The kernel already deleted the address, so the snapshot stops naming
        // it even if the route re-read below fails; a ghost address would make
        // a later reconcile skip the add it needs.
        self.cache.forget_addr(cidr.addr());
        // The kernel drops the preferred source of every route that pinned the
        // address, so the route snapshot is re-read. A failed read leaves the
        // routes as they were, and any later delete or `set_up` repairs them.
        self.refresh_route_li()?;
      }
      // The kernel matches a delete on address and prefix, so `EADDRNOTAVAIL`
      // can also mean another shape of this address is what is installed. The
      // contract names the address alone, so the installed shape is read back
      // and removed; when nothing is left, the delete already reached the end
      // state the caller asked for.
      Err(Error::Io(err)) if addr_gone(err.raw_os_error()) => {
        self.refresh_addr_li()?;
        let stale_li: Vec<Ipv6Cidr> = self
          .cache
          .addr_li()
          .iter()
          .filter(|have| have.addr() == cidr.addr())
          .copied()
          .collect();
        for stale in stale_li {
          match self.nl.del_addr(self.if_idx, stale) {
            Ok(()) => {}
            // Two shapes cannot coexist, so a shape that vanished between the
            // read and this call is the end state the caller asked for.
            Err(Error::Io(err)) if addr_gone(err.raw_os_error()) => {}
            Err(err) => return Err(err.into()),
          }
          self.cache.forget_addr(stale.addr());
        }
        // Unconditional: an earlier attempt may have deleted the address and
        // failed only to refresh the routes that pinned it, and this retry is
        // the only place left to repair them.
        self.refresh_route_li()?;
      }
      Err(err) => return Err(err.into()),
    }
    Ok(())
  }

  fn addr_li(&self) -> &[Ipv6Cidr] {
    self.cache.addr_li()
  }

  fn add_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    // A device keeps one managed route per destination and metric, so a request
    // with another metric replaces the installed row instead of being added
    // beside it. Another preferred source for the same metric is answered by
    // the kernel as already routed and leaves the row as it is.
    let route = self.norm_route(route);
    let replaced = self
      .cache
      .route_other_metric(route.dst, route.metric)
      .copied();
    if let Some(old) = replaced {
      match self.nl.del_route(self.if_idx, old) {
        Ok(()) => {}
        // A row that vanished between the snapshot and this call is already at
        // the end state the replacement needs.
        Err(Error::Io(err)) if route_gone(err.raw_os_error()) => {}
        Err(err) => return Err(err.into()),
      }
      self.cache.forget_route_at(old.dst, old.metric);
    }
    match self.nl.add_route(self.if_idx, route) {
      Ok(()) => {}
      // `EEXIST` says the destination and metric are already routed, which the
      // contract treats as success; the row may live on another interface or
      // under a protocol this snapshot filters out, so it is not adopted and
      // one `RTM_NEWROUTE` is re-sent per reconcile.
      Err(Error::Io(err)) if err.raw_os_error() == Some(libc::EEXIST) => {
        self.refresh_route_li()?;
        return Ok(());
      }
      Err(err) => return Err(err.into()),
    }
    self.cache.record_route_at(route);
    Ok(())
  }

  fn del_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    // The requested metric has to take the kernel's own form here as well,
    // otherwise a zero would delete the row as a wildcard while the cache keeps
    // a key the kernel never stored.
    let route = self.norm_route(route);
    // Only a row this backend recorded is handed to the kernel: the request
    // alone could name a kernel or host row by destination, interface and
    // metric, and those are left in place.
    if self.cache.route_at(route.dst, route.metric).is_none() {
      return Ok(());
    }
    match self.nl.del_route(self.if_idx, route) {
      Ok(()) => {}
      // Same as `del_addr`: an entry that is already absent satisfies the
      // request, and the snapshot has to forget it either way.
      Err(Error::Io(err)) if route_gone(err.raw_os_error()) => {}
      Err(err) => return Err(err.into()),
    }
    self.cache.forget_route_at(route.dst, route.metric);
    Ok(())
  }

  fn route_li(&self) -> &[Ipv6Route] {
    self.cache.route_li()
  }

  /// Linux stores metric `0` as its own user priority, so the wanted form and
  /// the snapshot both use that value. Masking and the preferred-source fold
  /// from the default implementation still apply first.
  fn norm_route(&self, route: Ipv6Route) -> Ipv6Route {
    let route = route.masked();
    Ipv6Route::new(
      route.dst,
      route.pref_src,
      if route.metric == 0 {
        IP6_RT_PRIO_USER
      } else {
        route.metric
      },
    )
  }
}

/// Whether an address delete reported that the address is absent. The kernel
/// answers `EADDRNOTAVAIL` when no installed shape matches the request.
fn addr_gone(code: Option<i32>) -> bool {
  matches!(code, Some(libc::EADDRNOTAVAIL))
}

/// Whether a route delete reported that the route is absent. The kernel
/// answers `ESRCH` when no installed route matches the request; an extreme
/// sibling-delete path reports `ENOENT` for the same outcome.
fn route_gone(code: Option<i32>) -> bool {
  matches!(code, Some(libc::ESRCH) | Some(libc::ENOENT))
}

/// Resolves an interface name to its kernel index.
fn if_index(name: &str) -> Result<u32> {
  let name = CString::new(name).map_err(|_| Error::Tun(TunError::InvalidName))?;
  // SAFETY: `name` is NUL-terminated and only read by the call.
  let idx = unsafe { libc::if_nametoindex(name.as_ptr()) };
  if idx == 0 {
    return Err(Error::Io(io::Error::last_os_error()));
  }
  Ok(idx)
}

/// Builds an `ifreq` carrying `name`.
///
/// The configuration layer already bounds the name to `IFNAMSIZ - 1` ASCII
/// bytes, so the copy cannot truncate a valid name.
pub(crate) fn ifreq(name: &str) -> libc::ifreq {
  // SAFETY: `ifreq` is plain C storage and all-zero is a valid initial value.
  let mut req: libc::ifreq = unsafe { mem::zeroed() };
  for (dst, src) in req
    .ifr_name
    .iter_mut()
    .zip(name.bytes().take(libc::IFNAMSIZ - 1))
  {
    *dst = c_char::from_ne_bytes([src]);
  }
  req
}

/// Runs one `SIOCG*`/`SIOCS*` ioctl against `req`.
fn ifreq_ioctl(fd: libc::c_int, request: libc::c_ulong, req: &mut libc::ifreq) -> Result<()> {
  // SAFETY: `req` is writable `ifreq` storage and `fd` is an open socket.
  let rc = unsafe { libc::ioctl(fd, request as libc::Ioctl, ptr::from_mut(req)) };
  if rc < 0 {
    return Err(Error::Io(io::Error::last_os_error()));
  }
  Ok(())
}

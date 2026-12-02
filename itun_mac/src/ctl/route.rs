//! IPv6 route snapshot of a `utun` interface.
//!
//! Routes are written as `RTM_ADD` / `RTM_DELETE` messages on the `PF_ROUTE`
//! socket. The snapshot keeps one entry per destination, because the route
//! socket names an entry by destination alone.

use std::{
  io::{Error as IoError, ErrorKind},
  os::fd::AsRawFd,
};

use itun_trait::{Ipv6Route, TunCtl, TunError};
use libc::{EIO, write};

use super::{
  MacTunCtl,
  wire::{RouteOp, encode_route},
};

/// Bytes reserved for one encoded route message.
const ROUTE_BUF_BYTE: usize = 256;

impl MacTunCtl {
  /// Installs one route.
  pub(super) fn add_route_impl(&mut self, route: Ipv6Route) -> crate::Result<()> {
    // The encoder writes the network, so the cache keeps the same form and a
    // caller that spells the prefix with host bits still matches one entry.
    let route = self.norm_route(route);
    match self.write_route(RouteOp::Add, &route) {
      Ok(()) => {}
      // `EEXIST` reports that *some* route already owns this prefix, with no
      // guarantee that it is ours or that it carries the requested source
      // and metric. The route socket deletes by destination alone, so
      // recording it would let a later reconcile remove the host's own
      // route; the request still converges, and the snapshot only holds
      // entries this handle installed. Such a prefix re-sends one `RTM_ADD`
      // per reconcile, which is the price of never deleting a foreign route.
      Err(err) if err.is_errno(libc::EEXIST) => return Ok(()),
      Err(err) => return Err(err),
    }
    self.cache.record_route(route);
    Ok(())
  }

  /// Removes one route.
  pub(super) fn del_route_impl(&mut self, route: Ipv6Route) -> crate::Result<()> {
    let route = self.norm_route(route);
    // The route socket matches a delete on destination and netmask alone, so
    // it would remove a route this handle never installed, such as the host's
    // default route or the on-link route of an interface address. Only a
    // destination the snapshot holds names a route that belongs here, and the
    // kernel names it by that destination, not by its metric or source.
    if self.cache.route(route.dst).is_none() {
      return Ok(());
    }
    match self.write_route(RouteOp::Del, &route) {
      Ok(()) => {}
      Err(err) if err.is_gone_route() => {}
      Err(err) => return Err(err),
    }
    self.cache.forget_route(route.dst);
    Ok(())
  }

  /// Sends one encoded route message on the `PF_ROUTE` socket.
  fn write_route(&mut self, op: RouteOp, route: &Ipv6Route) -> crate::Result<()> {
    let mut buf = [0u8; ROUTE_BUF_BYTE];
    let len = encode_route(
      &mut buf,
      op,
      route,
      self.if_idx,
      &self.name,
      self.pid,
      self.seq,
    )
    .ok_or(TunError::NoSpace)?;
    self.seq = self.seq.wrapping_add(1);
    loop {
      // SAFETY: `buf` holds `len` initialized bytes and `route_fd` is a live
      // `PF_ROUTE` socket.
      let n = unsafe { write(self.route_fd.as_raw_fd(), buf.as_ptr().cast(), len) };
      if n >= 0 {
        if n as usize != len {
          return Err(IoError::from_raw_os_error(EIO).into());
        }
        return Ok(());
      }
      let err = IoError::last_os_error();
      if err.kind() == ErrorKind::Interrupted {
        continue;
      }
      return Err(err.into());
    }
  }
}

//! Native BSD control plane of the macOS `utun` backend.
//!
//! Link flags and MTU go through `SIOCSIFFLAGS` and `SIOCSIFMTU`, IPv6
//! addresses through `SIOCAIFADDR_IN6` and `SIOCDIFADDR_IN6`, and routes through
//! `RTM_ADD` and `RTM_DELETE` messages on a `PF_ROUTE` socket. No `ifconfig` or
//! `route` process is involved.
//!
//! This module owns the handle and the socket/ioctl scaffolding; `addr` keeps
//! the address snapshot and `route` the route snapshot. `wire` encodes the
//! route message on every platform.

#[cfg(any(target_os = "macos", feature = "test-util"))]
mod wire;

#[cfg(target_os = "macos")]
mod addr;
#[cfg(target_os = "macos")]
mod route;

#[cfg(target_os = "macos")]
use std::{
  ffi::{CString, c_char, c_int, c_ulong, c_void},
  io::Error as IoError,
  mem,
  os::fd::{AsRawFd, OwnedFd, RawFd},
};

#[cfg(target_os = "macos")]
use itun_trait::{CtlCache, Ipv6Cidr, Ipv6Route, MIN_MTU, Result as TunResult, TunCtl, TunError};
#[cfg(target_os = "macos")]
use libc::{
  AF_INET6, AF_UNSPEC, IFF_RUNNING, IFF_UP, PF_ROUTE, SIOCGIFFLAGS, SIOCSIFFLAGS, SIOCSIFMTU,
  SO_RCVBUF, SO_USELOOPBACK, SOCK_DGRAM, SOCK_RAW, SOL_SOCKET, c_short, getpid, if_nametoindex,
  ifreq, ioctl,
};
#[cfg(feature = "test-util")]
pub use wire::{
  RT_MSG_HDR_LEN, RouteOp, SOCKADDR_DL_LEN, SOCKADDR_IN6_LEN, encode_route, pad_addr,
};

#[cfg(target_os = "macos")]
use crate::sys::{open_socket, sock_opt_int};

/// Receive buffer of the routing socket, in bytes.
///
/// Nothing here reads route messages, so a small buffer only keeps other
/// interfaces' announcements from costing memory; the kernel drops the excess.
#[cfg(target_os = "macos")]
const ROUTE_RCV_BUF_BYTE: c_int = 16 << 10;

/// `SO_USELOOPBACK` value that stops the routing socket from queueing copies
/// of its own messages.
#[cfg(target_os = "macos")]
const ROUTE_NO_LOOPBACK: c_int = 0;

/// Native BSD control plane of one `utun` interface.
#[cfg(target_os = "macos")]
pub struct MacTunCtl {
  /// Interface name.
  name: String,
  /// System interface index.
  if_idx: u32,
  /// Current MTU.
  mtu: u32,
  /// Largest MTU the paired queue can receive.
  max_mtu: u32,
  /// Socket used for the interface ioctls.
  ctl_fd: OwnedFd,
  /// Route socket.
  route_fd: OwnedFd,
  /// Address and route snapshots this handle owns.
  cache: CtlCache,
  /// Next route sequence number.
  seq: i32,
  /// Process id written into every route message.
  pid: i32,
}

#[cfg(target_os = "macos")]
impl MacTunCtl {
  /// Opens the control plane of interface `name` and brings it up.
  ///
  /// # Errors
  ///
  /// Returns the interface lookup failure, the socket or ioctl failure,
  /// [`TunError::InvalidMtu`] when `mtu` is below the IPv6 minimum, or
  /// [`TunError::NoSpace`] when it exceeds `max_mtu`.
  pub fn open(name: &str, mtu: u32, max_mtu: u32) -> crate::Result<Self> {
    let if_idx = if_index(name)?;
    let ctl_fd = open_socket(AF_INET6, SOCK_DGRAM, 0)?;
    let route_fd = open_socket(PF_ROUTE, SOCK_RAW, AF_UNSPEC)?;
    sock_opt_int(
      route_fd.as_raw_fd(),
      SOL_SOCKET,
      SO_RCVBUF,
      ROUTE_RCV_BUF_BYTE,
    );
    sock_opt_int(
      route_fd.as_raw_fd(),
      SOL_SOCKET,
      SO_USELOOPBACK,
      ROUTE_NO_LOOPBACK,
    );
    // SAFETY: `getpid` has no preconditions.
    let pid = unsafe { getpid() };
    let mut ctl = Self {
      name: name.to_owned(),
      if_idx,
      mtu: 0,
      max_mtu,
      ctl_fd,
      route_fd,
      cache: CtlCache::new(),
      seq: 0,
      pid,
    };
    ctl.set_mtu_impl(mtu)?;
    ctl.set_up_impl()?;
    ctl.refresh_addr_li()?;
    Ok(ctl)
  }

  /// Applies the MTU to the interface.
  fn set_mtu_impl(&mut self, mtu: u32) -> crate::Result<()> {
    if mtu < MIN_MTU {
      return Err(TunError::InvalidMtu(mtu).into());
    }
    // A larger frame than the slot's reserved data area would run into the
    // tailroom the pipeline keeps for whatever it appends, so the queue's
    // capacity bounds the MTU. `NoSpace` is the code the Linux and Windows
    // backends use for the same refusal, so a caller can match one variant
    // across platforms.
    if mtu > self.max_mtu {
      return Err(TunError::NoSpace.into());
    }
    let mtu_i = c_int::try_from(mtu).map_err(|_| TunError::InvalidMtu(mtu))?;
    let mut req = make_ifreq(&self.name)?;
    req.ifr_ifru.ifru_mtu = mtu_i;
    ioctl_ok(
      self.ctl_fd.as_raw_fd(),
      SIOCSIFMTU,
      (&raw mut req).cast::<c_void>(),
    )?;
    self.mtu = mtu;
    Ok(())
  }

  /// Raises `IFF_UP` and `IFF_RUNNING`.
  fn set_up_impl(&mut self) -> crate::Result<()> {
    let mut req = make_ifreq(&self.name)?;
    ioctl_ok(
      self.ctl_fd.as_raw_fd(),
      SIOCGIFFLAGS,
      (&raw mut req).cast::<c_void>(),
    )?;
    // SAFETY: `SIOCGIFFLAGS` filled `ifru_flags`, the union member this
    // request reads.
    let flags = unsafe { req.ifr_ifru.ifru_flags };
    req.ifr_ifru.ifru_flags = flags | (IFF_UP | IFF_RUNNING) as c_short;
    ioctl_ok(
      self.ctl_fd.as_raw_fd(),
      SIOCSIFFLAGS,
      (&raw mut req).cast::<c_void>(),
    )
  }
}

#[cfg(target_os = "macos")]
impl TunCtl for MacTunCtl {
  #[inline]
  fn name(&self) -> &str {
    &self.name
  }

  #[inline]
  fn if_idx(&self) -> u32 {
    self.if_idx
  }

  #[inline]
  fn mtu(&self) -> u32 {
    self.mtu
  }

  fn set_mtu(&mut self, mtu: u32) -> TunResult<()> {
    self.set_mtu_impl(mtu)?;
    Ok(())
  }

  fn add_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    self.add_addr_impl(cidr)?;
    Ok(())
  }

  fn del_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    self.del_addr_impl(cidr)?;
    Ok(())
  }

  #[inline]
  fn addr_li(&self) -> &[Ipv6Cidr] {
    self.cache.addr_li()
  }

  fn add_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    self.add_route_impl(route)?;
    Ok(())
  }

  fn del_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    self.del_route_impl(route)?;
    Ok(())
  }

  #[inline]
  fn route_li(&self) -> &[Ipv6Route] {
    self.cache.route_li()
  }
}

/// Allocates a zeroed value of a plain C structure.
#[cfg(target_os = "macos")]
#[inline]
fn zeroed<T>() -> T {
  // SAFETY: every caller names a C structure whose all-zero bit pattern is a
  // valid value.
  unsafe { mem::zeroed() }
}

/// Resolves the interface index of `name`.
#[cfg(target_os = "macos")]
fn if_index(name: &str) -> crate::Result<u32> {
  let cname = CString::new(name).map_err(|_| TunError::InvalidName)?;
  // SAFETY: `cname` is a NUL-terminated string.
  let idx = unsafe { if_nametoindex(cname.as_ptr()) };
  if idx == 0 {
    return Err(TunError::NotFound.into());
  }
  Ok(idx)
}

/// Builds an `ifreq` naming this interface.
#[cfg(target_os = "macos")]
fn make_ifreq(name: &str) -> crate::Result<ifreq> {
  let mut req: ifreq = zeroed();
  copy_ifname(&mut req.ifr_name, name)?;
  Ok(req)
}

/// Copies `name` into a NUL-terminated C interface-name field.
#[cfg(target_os = "macos")]
fn copy_ifname(dst: &mut [c_char], name: &str) -> crate::Result<()> {
  let byte_li = name.as_bytes();
  if byte_li.len() >= dst.len() {
    return Err(TunError::InvalidName.into());
  }
  for (slot, byte) in dst.iter_mut().zip(byte_li.iter().copied()) {
    *slot = byte as c_char;
  }
  Ok(())
}

/// Runs one ioctl and maps a negative return to the current OS error.
#[cfg(target_os = "macos")]
fn ioctl_ok(fd: RawFd, request: c_ulong, arg: *mut c_void) -> crate::Result<()> {
  // SAFETY: `arg` points at the request structure `request` describes.
  if unsafe { ioctl(fd, request, arg) } < 0 {
    return Err(IoError::last_os_error().into());
  }
  Ok(())
}

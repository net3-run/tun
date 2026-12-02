//! IPv6 control plane over the Windows IP Helper API.
//!
//! Every operation addresses the adapter by its LUID instead of its alias, so a
//! rename cannot redirect a command to another interface. Address creation
//! turns DAD off at the interface, which makes a freshly claimed address usable
//! immediately instead of after the usual one to two seconds of duplicate
//! detection, and keeps router advertisements from adding unmanaged addresses.

mod addr;
mod route;

use std::{net::Ipv6Addr, ptr, rc::Rc, slice};

use itun_trait::{
  CtlCache, Ipv6Cidr, Ipv6Route, MIN_MTU, Result as TunResult, TunCfg, TunCtl, TunError,
};
use windows_sys::Win32::{
  Foundation::{NO_ERROR, WIN32_ERROR},
  NetworkManagement::{
    IpHelper::{FreeMibTable, GetIpInterfaceEntry, MIB_IPINTERFACE_ROW, SetIpInterfaceEntry},
    Ndis::NET_LUID_LH,
  },
  Networking::WinSock::{
    ADDRESS_FAMILY, AF_INET6, IN6_ADDR, IN6_ADDR_0, RouterDiscoveryDisabled, SOCKADDR_IN6,
    SOCKADDR_IN6_0, SOCKADDR_INET,
  },
};

use crate::{Error, Result, wintun::Adapter};

/// Control handle for one Wintun adapter.
pub struct WinTunCtl {
  adapter: Rc<Adapter>,
  mtu: u32,
  /// MTU the device was opened with, which is the largest `set_mtu` accepts.
  max_mtu: u32,
  /// Address and route snapshots this handle owns.
  cache: CtlCache,
}

impl WinTunCtl {
  /// Builds the control handle, applies the interface settings and seeds both
  /// snapshots from the kernel.
  ///
  /// The interface settings turn duplicate detection off, keep router
  /// advertisements and managed configuration from adding addresses the tunnel
  /// would then remove, and apply `mtu`.
  pub(crate) fn new(adapter: Rc<Adapter>, cfg: &TunCfg) -> Result<Self> {
    let mut ctl = Self {
      adapter,
      mtu: cfg.mtu,
      max_mtu: cfg.mtu,
      cache: CtlCache::new(),
    };
    ctl.set_iface(|row| {
      // Duplicate detection off makes a claimed address usable at once. Router
      // advertisements and managed configuration stay off because the tunnel
      // owns its address table: either would inject addresses the reconcile
      // then removes as unmanaged.
      row.DadTransmits = 0;
      row.RouterDiscoveryBehavior = RouterDiscoveryDisabled;
      row.ManagedAddressConfigurationSupported = false;
      row.OtherStatefulConfigurationSupported = false;
      row.NlMtu = cfg.mtu;
    })?;
    let addr_li = ctl.query_addr_li()?;
    ctl.cache.replace_addr_li(addr_li);
    let route_li = ctl.query_route_li()?;
    ctl.cache.replace_route_li(route_li);
    Ok(ctl)
  }

  /// Reads the IPv6 interface row, applies `edit` and writes it back.
  fn set_iface(&self, edit: impl FnOnce(&mut MIB_IPINTERFACE_ROW)) -> Result<()> {
    let mut row = MIB_IPINTERFACE_ROW {
      Family: AF_INET6,
      InterfaceLuid: self.adapter.luid,
      ..MIB_IPINTERFACE_ROW::default()
    };
    // SAFETY: `row` names the interface by family and LUID and is writable
    // storage for the fields the call fills in.
    let code = unsafe { GetIpInterfaceEntry(&raw mut row) };
    if code != NO_ERROR {
      return Err(Error::Win32 {
        call: "GetIpInterfaceEntry",
        code,
      });
    }
    edit(&mut row);
    row.Family = AF_INET6;
    row.InterfaceLuid = self.adapter.luid;
    // The site prefix length is IPv4-only, so clearing it is a no-op for this
    // IPv6 row; it stays cleared because some builds validate it anyway.
    row.SitePrefixLength = 0;
    // SAFETY: `row` was filled by `GetIpInterfaceEntry` and only fields the
    // caller is allowed to change were edited.
    let code = unsafe { SetIpInterfaceEntry(&raw mut row) };
    if code != NO_ERROR {
      return Err(Error::Win32 {
        call: "SetIpInterfaceEntry",
        code,
      });
    }
    Ok(())
  }
}

impl TunCtl for WinTunCtl {
  fn name(&self) -> &str {
    &self.adapter.name
  }

  fn if_idx(&self) -> u32 {
    self.adapter.if_idx
  }

  fn mtu(&self) -> u32 {
    self.mtu
  }

  /// Resizes the interface MTU in place.
  ///
  /// The receive geometry is fixed at open time, so an MTU the open block can
  /// hold is accepted and anything larger is refused: the kernel would hand
  /// over frames the queue cannot copy out.
  fn set_mtu(&mut self, mtu: u32) -> TunResult<()> {
    if mtu < MIN_MTU {
      return Err(TunError::InvalidMtu(mtu));
    }
    if mtu > self.max_mtu {
      return Err(TunError::NoSpace);
    }
    self.set_iface(|row| row.NlMtu = mtu)?;
    self.mtu = mtu;
    Ok(())
  }

  fn add_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    self.addr_add(cidr)
  }

  fn del_addr(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    self.addr_del(cidr)
  }

  fn addr_li(&self) -> &[Ipv6Cidr] {
    self.cache.addr_li()
  }

  fn add_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    self.route_add(route)
  }

  fn del_route(&mut self, route: Ipv6Route) -> TunResult<()> {
    self.route_del(route)
  }

  fn route_li(&self) -> &[Ipv6Route] {
    self.cache.route_li()
  }
}

/// Row view shared by the two IP Helper table layouts.
///
/// Both tables put `NumEntries` rows in a one-element `Table` array that the
/// allocator extends contiguously, so one helper can walk either of them.
trait MibTable {
  /// One row of the table.
  type Row;

  /// Number of live rows.
  fn count(&self) -> usize;

  /// Base pointer of the contiguous rows.
  fn rows(&self) -> *const Self::Row;
}

/// Runs one IP Helper table query, maps every row and frees the table.
///
/// A row `map` rejects is skipped. The table is freed once after every row has
/// been visited; `map` runs no fallible call that could unwind before that.
fn query_table<T: MibTable, Out>(
  call: &'static str,
  get: unsafe extern "system" fn(ADDRESS_FAMILY, *mut *mut T) -> WIN32_ERROR,
  map: impl Fn(&T::Row) -> Option<Out>,
) -> Result<Vec<Out>> {
  let mut table: *mut T = ptr::null_mut();
  // SAFETY: `AF_INET6` is a valid family and `table` is writable storage for
  // the allocated table the call returns.
  let code = unsafe { get(AF_INET6, &raw mut table) };
  if code != NO_ERROR {
    return Err(Error::Win32 { call, code });
  }
  if table.is_null() {
    return Ok(Vec::new());
  }
  // SAFETY: the call succeeded, so `table` points to a table whose `count`
  // rows start at `rows`; both accessors read initialized memory only.
  let (cnt, base) = unsafe { ((*table).count(), (*table).rows()) };
  // SAFETY: the allocator laid out `cnt` rows contiguously from `base`, and the
  // table is not freed until after this borrow ends.
  let rows = unsafe { slice::from_raw_parts(base, cnt) };
  let out = rows.iter().filter_map(map).collect();
  // SAFETY: `table` came from `get` and is freed exactly once after the rows
  // above were copied out.
  unsafe { FreeMibTable(table.cast_const().cast()) };
  Ok(out)
}

/// Reads the `u64` view of a network LUID.
fn luid_value(luid: &NET_LUID_LH) -> u64 {
  // SAFETY: `NET_LUID_LH` is a union whose `Value` member is a `u64` and is
  // always initialized together with the interface identity.
  unsafe { luid.Value }
}

/// Builds an IPv6 socket address with no port or scope.
fn sockaddr_v6(addr: Ipv6Addr) -> SOCKADDR_INET {
  SOCKADDR_INET {
    Ipv6: SOCKADDR_IN6 {
      sin6_family: AF_INET6,
      sin6_port: 0,
      sin6_flowinfo: 0,
      sin6_addr: IN6_ADDR {
        u: IN6_ADDR_0 {
          Byte: addr.octets(),
        },
      },
      Anonymous: SOCKADDR_IN6_0 { sin6_scope_id: 0 },
    },
  }
}

/// Reads the IPv6 address out of a socket address, if it is one.
fn v6_addr(sa: &SOCKADDR_INET) -> Option<Ipv6Addr> {
  // SAFETY: the family tag is read first; the IPv6 member is only read when the
  // tag says the union actually holds a `SOCKADDR_IN6`.
  unsafe {
    if sa.si_family != AF_INET6 {
      return None;
    }
    Some(Ipv6Addr::from(sa.Ipv6.sin6_addr.u.Byte))
  }
}

//! Unicast IPv6 address rows.

use itun_trait::{Ipv6Cidr, Result as TunResult, TunError};
use windows_sys::Win32::{
  Foundation::NO_ERROR,
  NetworkManagement::IpHelper::{
    CreateUnicastIpAddressEntry, DeleteUnicastIpAddressEntry, GetUnicastIpAddressEntry,
    GetUnicastIpAddressTable, InitializeUnicastIpAddressEntry, MIB_UNICASTIPADDRESS_ROW,
    MIB_UNICASTIPADDRESS_TABLE, SetUnicastIpAddressEntry,
  },
  Networking::WinSock::{IpPrefixOriginManual, IpSuffixOriginManual},
};

use super::{MibTable, WinTunCtl, luid_value, query_table, sockaddr_v6, v6_addr};
use crate::{
  Error, Result,
  error::{WIN32_OBJECT_ALREADY_EXISTS, is_gone},
};

impl MibTable for MIB_UNICASTIPADDRESS_TABLE {
  type Row = MIB_UNICASTIPADDRESS_ROW;

  fn count(&self) -> usize {
    self.NumEntries as usize
  }

  fn rows(&self) -> *const Self::Row {
    self.Table.as_ptr()
  }
}

impl WinTunCtl {
  /// Dumps the unicast IPv6 addresses installed on this interface.
  pub(super) fn query_addr_li(&self) -> Result<Vec<Ipv6Cidr>> {
    let want = luid_value(&self.adapter.luid);
    query_table::<MIB_UNICASTIPADDRESS_TABLE, _>(
      "GetUnicastIpAddressTable",
      GetUnicastIpAddressTable,
      |row| {
        if luid_value(&row.InterfaceLuid) != want {
          return None;
        }
        let addr = v6_addr(&row.Address)?;
        // The system adds a link-local address on its own; it is not ours to
        // claim or release through the contract.
        if addr.is_unicast_link_local() {
          return None;
        }
        Ipv6Cidr::new(addr, row.OnLinkPrefixLength).ok()
      },
    )
  }

  /// Builds the identity fields every address call matches on.
  ///
  /// The LUID alone names the interface; a row that also carried an index
  /// could address a different adapter after an index reshuffle.
  fn addr_row(&self, cidr: Ipv6Cidr) -> MIB_UNICASTIPADDRESS_ROW {
    let mut row = MIB_UNICASTIPADDRESS_ROW::default();
    // SAFETY: `row` is writable storage that the call initializes with the
    // documented defaults.
    unsafe { InitializeUnicastIpAddressEntry(&raw mut row) };
    row.Address = sockaddr_v6(cidr.addr());
    row.InterfaceLuid = self.adapter.luid;
    row
  }

  /// Adds one IPv6 address without duplicate detection.
  fn add_addr_raw(&self, cidr: Ipv6Cidr) -> Result<()> {
    let mut row = self.addr_row(cidr);
    row.PrefixOrigin = IpPrefixOriginManual;
    row.SuffixOrigin = IpSuffixOriginManual;
    row.ValidLifetime = u32::MAX;
    row.PreferredLifetime = u32::MAX;
    row.OnLinkPrefixLength = cidr.prefix();
    row.SkipAsSource = false;
    // Duplicate detection is off on the interface (`DadTransmits = 0` means it
    // is not performed at all), which is what makes the address usable at once.
    // `DadState` is otherwise reported by the kernel; writing `Preferred` is a
    // different route to the same result (optimistic DAD) and is not needed,
    // because the interface setting already skips the wait.
    // SAFETY: `row` is fully initialized and describes one IPv6 address on this
    // interface.
    let code = unsafe { CreateUnicastIpAddressEntry(&raw const row) };
    if code == WIN32_OBJECT_ALREADY_EXISTS {
      // The kernel keeps one row per address and a create never updates its
      // prefix, so a second add that names another prefix has to rewrite the
      // row; otherwise the request would report success while the device keeps
      // the old shape, which the contract says is replaced.
      let mut installed = row;
      // SAFETY: `installed` names the address and interface to read, and the
      // call fills the rest of the row.
      let got = unsafe { GetUnicastIpAddressEntry(&raw mut installed) };
      if got != NO_ERROR {
        return Err(Error::Win32 {
          call: "GetUnicastIpAddressEntry",
          code: got,
        });
      }
      if installed.OnLinkPrefixLength != cidr.prefix() {
        installed.OnLinkPrefixLength = cidr.prefix();
        // SAFETY: `installed` was filled by the get call and only the prefix
        // length, which the set call accepts, was edited.
        let set = unsafe { SetUnicastIpAddressEntry(&raw const installed) };
        if set != NO_ERROR {
          return Err(Error::Win32 {
            call: "SetUnicastIpAddressEntry",
            code: set,
          });
        }
      }
      return Ok(());
    }
    if code != NO_ERROR {
      return Err(Error::Win32 {
        call: "CreateUnicastIpAddressEntry",
        code,
      });
    }
    Ok(())
  }

  /// Removes one IPv6 address from this interface.
  ///
  /// The delete call matches on the address and its interface, so the row
  /// stays minimal instead of repeating the add-time attributes.
  fn del_addr_raw(&self, cidr: Ipv6Cidr) -> Result<()> {
    let row = self.addr_row(cidr);
    // SAFETY: `row` names the address and the interface it belongs to.
    let code = unsafe { DeleteUnicastIpAddressEntry(&raw const row) };
    if code != NO_ERROR {
      return Err(Error::Win32 {
        call: "DeleteUnicastIpAddressEntry",
        code,
      });
    }
    Ok(())
  }
}

impl WinTunCtl {
  /// Adds one IPv6 address and refreshes the snapshot.
  pub(super) fn addr_add(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    // The link-local address belongs to the kernel's own address configuration
    // and is filtered out of every snapshot, so accepting the claim would make
    // it invisible yet permanent; refusing it keeps the failure visible.
    if !cidr.is_claimable() {
      return Err(TunError::NotSupported);
    }
    self.add_addr_raw(cidr)?;
    match self.query_addr_li() {
      Ok(addr_li) => self.cache.replace_addr_li(addr_li),
      // The address is already installed. Leaving it out of the snapshot would
      // make the whole-device reconcile skip it forever, so the requested shape
      // is recorded and the read-back failure is not fatal.
      Err(_) => self.cache.record_addr(cidr),
    }
    Ok(())
  }

  /// Removes one IPv6 address and forgets it in the snapshot.
  pub(super) fn addr_del(&mut self, cidr: Ipv6Cidr) -> TunResult<()> {
    if !cidr.is_claimable() {
      return Err(TunError::NotSupported);
    }
    // A repeated delete has to converge without relying on the delete call's
    // not-found status: this Windows build reports `ERROR_INVALID_PARAMETER`
    // for an absent row, and reading the row first makes absence explicit
    // while a real invalid request still reaches the caller.
    let mut probe = self.addr_row(cidr);
    // SAFETY: `probe` names the address and interface to read, and the call
    // fills the rest of the row.
    let code = unsafe { GetUnicastIpAddressEntry(&raw mut probe) };
    if code != NO_ERROR {
      if is_gone(code) {
        self.cache.forget_addr(cidr.addr());
        return Ok(());
      }
      return Err(
        Error::Win32 {
          call: "GetUnicastIpAddressEntry",
          code,
        }
        .into(),
      );
    }
    let res = self.del_addr_raw(cidr);
    if let Err(Error::Win32 { code, .. }) = &res
      && is_gone(*code)
    {
      // The address is gone, so the snapshot forgets it as well; leaving it
      // there would make every later reconcile fail on the same delete. The
      // kernel matches on address and interface, so the prefix does not take
      // part and every shape of the address leaves the snapshot.
      self.cache.forget_addr(cidr.addr());
      // A delete of an absent address reaches the state the caller asked for,
      // which is what the other backends report as success.
      return Ok(());
    }
    res?;
    // A successful delete already removed the row, so the snapshot drops that
    // address instead of reading the table again. A failed read-back would
    // otherwise keep a ghost the next reconcile treats as installed.
    self.cache.forget_addr(cidr.addr());
    Ok(())
  }
}

//! Wintun adapter and session handles.

use std::rc::Rc;

use windows_sys::{
  Win32::{
    Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_HANDLE_EOF, ERROR_NO_MORE_ITEMS, HANDLE, NO_ERROR},
    NetworkManagement::{IpHelper::ConvertInterfaceLuidToIndex, Ndis::NET_LUID_LH},
  },
  core::GUID,
};

use super::{Wintun, last_error, wide_str};
use crate::{Error, Result, error::is_gone};

/// Tunnel type recorded on every adapter this crate creates.
const TUNNEL_TYPE: &str = "Wintun";

/// Smallest ring capacity Wintun accepts, in bytes.
const MIN_RING_CAP: u32 = 0x0002_0000;

/// Largest ring capacity Wintun accepts, in bytes.
const MAX_RING_CAP: u32 = 0x0400_0000;

/// Default ring capacity: large enough to absorb a burst, small enough to map
/// eagerly on every adapter.
pub(crate) const DEF_RING_CAP: u32 = 0x0040_0000;

/// Whether `cap` is a ring capacity Wintun accepts.
const fn ring_cap_ok(cap: u32) -> bool {
  cap.is_power_of_two() && cap >= MIN_RING_CAP && cap <= MAX_RING_CAP
}

// The only caller passes this constant, so the validity gate lives in the
// type system instead of a runtime branch the release path could never take.
const _: () = assert!(ring_cap_ok(DEF_RING_CAP));

/// One Wintun adapter and its network interface identity.
pub(crate) struct Adapter {
  wintun: Rc<Wintun>,
  handle: HANDLE,
  /// Interface LUID the IP Helper control plane addresses.
  pub(crate) luid: NET_LUID_LH,
  /// Interface index derived from `luid`.
  ///
  /// Only answers [`crate::WinTunCtl::if_idx`]; every IP Helper row addresses
  /// the interface by LUID alone, so a stale index can never redirect a
  /// control call to another adapter.
  pub(crate) if_idx: u32,
  /// Adapter alias reported by [`crate::WinTunCtl::name`].
  pub(crate) name: String,
}

impl Adapter {
  /// Opens an existing adapter with `name`, or creates it when absent.
  ///
  /// The caller validated the name against [`itun_trait::TunCfg::validate`],
  /// which keeps it below the Wintun limit, so no length check happens here.
  pub(crate) fn open(wintun: Rc<Wintun>, name: &str) -> Result<Rc<Self>> {
    let name_wide = wide_str(name);
    let kind_wide = wide_str(TUNNEL_TYPE);
    // A name-derived GUID keeps the adapter and its NLA entry stable across
    // restarts instead of leaving a new identity behind on every launch.
    let guid = GUID::from_u128(ihash::hash128(name.as_bytes()));
    // SAFETY: both strings are NUL-terminated UTF-16 buffers that outlive the
    // call.
    let mut handle = unsafe { (wintun.open_adapter)(name_wide.as_ptr()) };
    if handle.is_null() {
      // Only a missing adapter justifies creating one; any other failure (a
      // permission problem, for instance) is reported as it is instead of
      // surfacing as a confusing "already exists" from the create call.
      let code = last_error();
      if !is_gone(code) {
        return Err(Error::Win32 {
          call: "WintunOpenAdapter",
          code,
        });
      }
      // SAFETY: as above; `guid` is a fully initialized GUID that outlives the
      // call.
      handle =
        unsafe { (wintun.create_adapter)(name_wide.as_ptr(), kind_wide.as_ptr(), &raw const guid) };
    }
    if handle.is_null() {
      return Err(Error::Win32 {
        call: "WintunCreateAdapter",
        code: last_error(),
      });
    }
    let mut luid = NET_LUID_LH::default();
    // SAFETY: `handle` is a live adapter and `luid` is writable storage for the
    // adapter's LUID.
    unsafe { (wintun.get_adapter_luid)(handle, &raw mut luid) };
    let mut if_idx = 0u32;
    // SAFETY: `luid` was filled above and `if_idx` is writable storage.
    let code = unsafe { ConvertInterfaceLuidToIndex(&raw const luid, &raw mut if_idx) };
    let adapter = Self {
      wintun,
      handle,
      luid,
      if_idx,
      name: name.to_owned(),
    };
    if code != NO_ERROR {
      // Dropping `adapter` closes the handle created or opened above.
      return Err(Error::Win32 {
        call: "ConvertInterfaceLuidToIndex",
        code,
      });
    }
    Ok(Rc::new(adapter))
  }
}

impl Drop for Adapter {
  fn drop(&mut self) {
    // SAFETY: `handle` is an adapter this value owns, and no session outlives
    // it because every session holds an `Rc` to this adapter.
    //
    // The driver package is machine-wide and owned by the deployment, not by
    // this handle, so it is never uninstalled here: `WintunDeleteDriver` would
    // remove the shared INF and force every other application to reinstall it.
    unsafe { (self.wintun.close_adapter)(self.handle) };
  }
}

/// One Wintun session: the shared rings and the read-wait event.
pub(crate) struct Session {
  adapter: Rc<Adapter>,
  handle: HANDLE,
  /// Event signalled when the receive ring gains a packet.
  pub(crate) read_event: HANDLE,
}

impl Session {
  /// Starts a session on `adapter` with `cap` bytes per ring.
  pub(crate) fn start(adapter: Rc<Adapter>, cap: u32) -> Result<Rc<Self>> {
    // SAFETY: `adapter.handle` is a live adapter and `cap` passed the range
    // check asserted above.
    let handle = unsafe { (adapter.wintun.start_session)(adapter.handle, cap) };
    if handle.is_null() {
      return Err(Error::Win32 {
        call: "WintunStartSession",
        code: last_error(),
      });
    }
    // SAFETY: `handle` is a live session; the event is owned by the session and
    // must not be closed by the caller.
    let read_event = unsafe { (adapter.wintun.get_read_wait_event)(handle) };
    if read_event.is_null() {
      // SAFETY: `handle` is the session started above and is ended exactly once.
      unsafe { (adapter.wintun.end_session)(handle) };
      return Err(Error::Win32 {
        call: "WintunGetReadWaitEvent",
        code: last_error(),
      });
    }
    Ok(Rc::new(Self {
      adapter,
      handle,
      read_event,
    }))
  }

  /// Receives one packet without blocking.
  ///
  /// Returns `None` when the ring is empty, and the packet pointer together with
  /// its length otherwise. The bytes stay valid until [`Session::release`].
  pub(crate) fn receive(&self) -> Result<Option<(*const u8, usize)>> {
    let mut size = 0u32;
    // SAFETY: `handle` is a live session and `size` is writable storage for the
    // packet length.
    let ptr = unsafe { (self.adapter.wintun.receive_packet)(self.handle, &raw mut size) };
    if ptr.is_null() {
      let code = last_error();
      return match code {
        ERROR_NO_MORE_ITEMS => Ok(None),
        ERROR_HANDLE_EOF => Err(Error::Closed),
        _ => Err(Error::Win32 {
          call: "WintunReceivePacket",
          code,
        }),
      };
    }
    Ok(Some((ptr.cast_const(), size as usize)))
  }

  /// Releases a packet previously returned by [`Session::receive`].
  pub(crate) fn release(&self, pkt: *const u8) {
    // SAFETY: `pkt` came from `receive` on this session and is released exactly
    // once after its bytes have been copied out.
    unsafe { (self.adapter.wintun.release_receive_packet)(self.handle, pkt) };
  }

  /// Reserves `len` bytes in the send ring.
  ///
  /// Returns `None` when the ring is full, which the caller treats as "stop
  /// sending for this turn" rather than an error.
  pub(crate) fn alloc_send(&self, len: u32) -> Result<Option<*mut u8>> {
    // SAFETY: `handle` is a live session and `len` is the exact packet size.
    let ptr = unsafe { (self.adapter.wintun.allocate_send_packet)(self.handle, len) };
    if ptr.is_null() {
      let code = last_error();
      match code {
        ERROR_BUFFER_OVERFLOW => Ok(None),
        // A torn-down adapter reports EOF on the send ring, exactly like the
        // receive ring; map it to the same "session closed" failure.
        ERROR_HANDLE_EOF => Err(Error::Closed),
        _ => Err(Error::Win32 {
          call: "WintunAllocateSendPacket",
          code,
        }),
      }
    } else {
      Ok(Some(ptr))
    }
  }

  /// Commits a packet previously reserved by [`Session::alloc_send`].
  pub(crate) fn send(&self, pkt: *mut u8) {
    // SAFETY: `pkt` came from `alloc_send` on this session and is submitted
    // exactly once after its bytes were written.
    unsafe { (self.adapter.wintun.send_packet)(self.handle, pkt) };
  }
}

impl Drop for Session {
  fn drop(&mut self) {
    // SAFETY: `handle` is the session started by this value and is ended
    // exactly once; every queue holds an `Rc` so none is still reading.
    unsafe { (self.adapter.wintun.end_session)(self.handle) };
  }
}

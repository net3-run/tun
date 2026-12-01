//! Loading `wintun.dll` and resolving every entry point once.

use core::mem;
use std::{env, ffi::CString, path::Path};

use windows_sys::{
  Win32::{
    Foundation::{FARPROC, FreeLibrary, HANDLE, HMODULE},
    NetworkManagement::Ndis::NET_LUID_LH,
    System::LibraryLoader::{GetProcAddress, LoadLibraryW},
  },
  core::GUID,
};

use super::{last_error, wide_path, wide_str};
use crate::{Error, Result};

/// Environment variable that overrides the `wintun.dll` location.
pub const DLL_ENV: &str = "ITUN_WINTUN_DLL";

/// File name searched beside the executable when no path is given.
const DLL_NAME: &str = "wintun.dll";

/// `FARPROC` signature every Wintun export is transmuted from.
type SysFn = unsafe extern "system" fn() -> isize;

type CreateAdapterFn = unsafe extern "system" fn(*const u16, *const u16, *const GUID) -> HANDLE;
type OpenAdapterFn = unsafe extern "system" fn(*const u16) -> HANDLE;
type CloseAdapterFn = unsafe extern "system" fn(HANDLE);
type StartSessionFn = unsafe extern "system" fn(HANDLE, u32) -> HANDLE;
type EndSessionFn = unsafe extern "system" fn(HANDLE);
type GetReadWaitEventFn = unsafe extern "system" fn(HANDLE) -> HANDLE;
type ReceivePacketFn = unsafe extern "system" fn(HANDLE, *mut u32) -> *mut u8;
type ReleaseReceivePacketFn = unsafe extern "system" fn(HANDLE, *const u8);
type AllocateSendPacketFn = unsafe extern "system" fn(HANDLE, u32) -> *mut u8;
type SendPacketFn = unsafe extern "system" fn(HANDLE, *const u8);
type GetAdapterLuidFn = unsafe extern "system" fn(HANDLE, *mut NET_LUID_LH);

/// Resolves one exported symbol to an untyped function pointer.
fn symbol(module: HMODULE, name: &'static str) -> Result<SysFn> {
  let name_c = CString::new(name).map_err(|_| Error::Symbol { name })?;
  // SAFETY: `module` was loaded by `LoadLibraryW`, and `name_c` is a
  // NUL-terminated ASCII name that outlives the call.
  let proc: FARPROC = unsafe { GetProcAddress(module, name_c.as_ptr().cast()) };
  proc.ok_or(Error::Symbol { name })
}

/// Loads one library by path, reporting the Win32 status on failure.
fn load_lib(wide: &[u16]) -> Result<HMODULE> {
  // SAFETY: `wide` is a NUL-terminated UTF-16 path that outlives the call.
  let module = unsafe { LoadLibraryW(wide.as_ptr()) };
  if module.is_null() {
    Err(Error::LibLoad { code: last_error() })
  } else {
    Ok(module)
  }
}

/// Loads `wintun.dll` from `ITUN_WINTUN_DLL`, beside the executable, or from
/// the default search order.
///
/// The bare-name fallback inherits the standard search order, so a hostile
/// `PATH` entry could shadow the DLL (CWE-427). The two explicit-location
/// attempts run first, and a deployment that needs no fallback should set
/// `ITUN_WINTUN_DLL` or ship the DLL beside the executable.
fn load_default() -> Result<HMODULE> {
  if let Some(path) = env::var_os(DLL_ENV).filter(|val| !val.is_empty()) {
    return load_lib(&wide_path(Path::new(&path)));
  }
  if let Some(dir) = env::current_exe()
    .ok()
    .and_then(|exe| exe.parent().map(Path::to_path_buf))
    && let Ok(module) = load_lib(&wide_path(&dir.join(DLL_NAME)))
  {
    return Ok(module);
  }
  load_lib(&wide_str(DLL_NAME))
}

/// Resolves one typed entry point or fails with [`Error::Symbol`].
macro_rules! load_fn {
  ($module:expr, $name:literal, $ty:ty) => {{
    let sys = symbol($module, $name)?;
    // SAFETY: `$name` is a Wintun export whose documented signature is `$ty`;
    // every function pointer has the same size, so the transmute is sound.
    unsafe { mem::transmute::<SysFn, $ty>(sys) }
  }};
}

/// Loaded `wintun.dll` and its resolved entry points.
///
/// The value is reference counted because an adapter, and through it a session
/// and every queue, must keep the library mapped for as long as any Wintun
/// handle is live. The entry points are visible to the session module, which is
/// the only caller; they stay fields instead of accessor methods so the packet
/// path never pays for a wrapper.
pub(crate) struct Wintun {
  module: HMODULE,
  pub(super) create_adapter: CreateAdapterFn,
  pub(super) open_adapter: OpenAdapterFn,
  pub(super) close_adapter: CloseAdapterFn,
  pub(super) start_session: StartSessionFn,
  pub(super) end_session: EndSessionFn,
  pub(super) get_read_wait_event: GetReadWaitEventFn,
  pub(super) receive_packet: ReceivePacketFn,
  pub(super) release_receive_packet: ReleaseReceivePacketFn,
  pub(super) allocate_send_packet: AllocateSendPacketFn,
  pub(super) send_packet: SendPacketFn,
  pub(super) get_adapter_luid: GetAdapterLuidFn,
}

impl Wintun {
  /// Loads the library from `path`, or from the default search order when it
  /// is `None`.
  pub(crate) fn load(path: Option<&Path>) -> Result<Self> {
    let module = match path {
      Some(path) => load_lib(&wide_path(path))?,
      None => load_default()?,
    };
    // A failed symbol resolution would leak the mapping, because a raw
    // `HMODULE` carries no destructor; release it on that path only.
    let resolved = Self::resolve(module);
    if resolved.is_err() {
      // SAFETY: `module` was loaded above and is released exactly once here.
      unsafe { FreeLibrary(module) };
    }
    resolved
  }

  /// Resolves every entry point of an already loaded module.
  fn resolve(module: HMODULE) -> Result<Self> {
    Ok(Self {
      module,
      create_adapter: load_fn!(module, "WintunCreateAdapter", CreateAdapterFn),
      open_adapter: load_fn!(module, "WintunOpenAdapter", OpenAdapterFn),
      close_adapter: load_fn!(module, "WintunCloseAdapter", CloseAdapterFn),
      start_session: load_fn!(module, "WintunStartSession", StartSessionFn),
      end_session: load_fn!(module, "WintunEndSession", EndSessionFn),
      get_read_wait_event: load_fn!(module, "WintunGetReadWaitEvent", GetReadWaitEventFn),
      receive_packet: load_fn!(module, "WintunReceivePacket", ReceivePacketFn),
      release_receive_packet: load_fn!(
        module,
        "WintunReleaseReceivePacket",
        ReleaseReceivePacketFn
      ),
      allocate_send_packet: load_fn!(module, "WintunAllocateSendPacket", AllocateSendPacketFn),
      send_packet: load_fn!(module, "WintunSendPacket", SendPacketFn),
      get_adapter_luid: load_fn!(module, "WintunGetAdapterLUID", GetAdapterLuidFn),
    })
  }
}

impl Drop for Wintun {
  fn drop(&mut self) {
    // SAFETY: `module` was returned by `LoadLibraryW` and is released exactly
    // once here; no Wintun handle outlives it because every owner holds an `Rc`
    // to this value.
    unsafe { FreeLibrary(self.module) };
  }
}

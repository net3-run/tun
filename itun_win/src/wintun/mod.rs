//! Dynamic binding to `wintun.dll` and the adapter/session handles it owns.
//!
//! The library is loaded on first use and every entry point is resolved once,
//! so the packet path calls a function pointer instead of probing a symbol per
//! packet. An adapter keeps the driver loaded, a session keeps its adapter
//! alive, and a queue keeps its session alive, so the handles outlive every
//! reference in the natural drop order.

mod load;
mod session;

use core::iter::once;
use std::{os::windows::ffi::OsStrExt, path::Path};

pub use load::DLL_ENV;
pub(crate) use load::Wintun;
pub(crate) use session::{Adapter, DEF_RING_CAP, Session};
use windows_sys::Win32::Foundation::{ERROR_GEN_FAILURE, GetLastError};

/// Adapter name used when the configuration leaves it empty.
pub(crate) const DEF_ADAPTER_NAME: &str = "itun";

/// Encodes `text` as a NUL-terminated UTF-16 buffer.
fn wide_str(text: &str) -> Vec<u16> {
  text.encode_utf16().chain(once(0)).collect()
}

/// Encodes an operating-system path as a NUL-terminated UTF-16 buffer.
fn wide_path(path: &Path) -> Vec<u16> {
  path.as_os_str().encode_wide().chain(once(0)).collect()
}

/// Reads the calling thread's last Win32 error.
///
/// Some IP Helper calls leave the slot untouched on failure, and a zero code
/// would then read as success in a log; report it as a generic failure instead.
fn last_error() -> u32 {
  // SAFETY: `GetLastError` only inspects the calling thread's error slot.
  match unsafe { GetLastError() } {
    0 => ERROR_GEN_FAILURE,
    code => code,
  }
}

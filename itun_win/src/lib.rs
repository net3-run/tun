#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(unreachable_pub)]
//! High-performance Windows Wintun backend.
//!
//! Wintun hands userspace a pair of shared-memory rings and a read-wait event.
//! `WinTunQueue` drains the receive ring in a tight loop and copies each packet
//! once into a pooled `PktBuf`; when the ring is empty it parks the task on the
//! read-wait event through `hio`'s IOCP wait-packet bridge, so no thread ever
//! spins on the event. `WinTunCtl` drives the Windows IP Helper API directly,
//! adding IPv6 addresses with duplicate detection disabled and installing
//! on-link routes.
//!
//! Wintun exposes one shared ring pair per adapter, so a device opens one queue
//! regardless of the configured queue count; a caller that wants more cores
//! fans packets out by flow hash above this crate.

mod error;
pub use error::{Error, Result};

#[cfg(target_os = "windows")]
mod ctl;
#[cfg(target_os = "windows")]
mod queue;
#[cfg(target_os = "windows")]
mod wintun;

#[cfg(target_os = "windows")]
use std::{path::Path, rc::Rc};

#[cfg(target_os = "windows")]
pub use ctl::WinTunCtl;
#[cfg(target_os = "windows")]
use itun_pkt::FilterCfg;
#[cfg(target_os = "windows")]
use itun_trait::{TunCfg, TunError};
#[cfg(target_os = "windows")]
pub use queue::WinTunQueue;
#[cfg(target_os = "windows")]
pub use wintun::DLL_ENV;
#[cfg(target_os = "windows")]
use wintun::{Adapter, DEF_ADAPTER_NAME, DEF_RING_CAP, Session, Wintun};

/// Opens a Wintun device from the default `wintun.dll` search order.
///
/// The adapter is opened when an adapter with the configured name already
/// exists and created otherwise; then one session and its control handle are
/// returned. An empty configuration name selects the shared `itun` adapter.
///
/// # Errors
///
/// Forwards the configuration rejection, a failure to load Wintun, or the first
/// Win32 call that refuses to create the adapter or session.
#[cfg(target_os = "windows")]
pub fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>)> {
  open_impl(cfg, None)
}

/// Opens a Wintun device from an explicit `wintun.dll` path.
///
/// # Errors
///
/// Same as [`open`], plus [`Error::LibLoad`] when `dll` cannot be loaded.
#[cfg(target_os = "windows")]
pub fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(WinTunCtl, Vec<WinTunQueue>)> {
  open_impl(cfg, Some(dll))
}

/// Shared implementation of the two public open entry points.
#[cfg(target_os = "windows")]
fn open_impl(cfg: &TunCfg, dll: Option<&Path>) -> Result<(WinTunCtl, Vec<WinTunQueue>)> {
  cfg.validate()?;
  // Reject up front a geometry no receive allocation can ever satisfy, so the
  // queue does not open successfully and then fail on every packet.
  if !itun_pkt::cfg_fits_block(cfg.headroom, cfg.tailroom, cfg.mtu) {
    // The MTU itself may be legal; it is the reservations that leave no room,
    // so the failure names the buffer instead of pointing at the MTU.
    return Err(Error::Tun(TunError::NoSpace));
  }
  let wintun = Rc::new(Wintun::load(dll)?);
  let name = if cfg.name.is_empty() {
    DEF_ADAPTER_NAME
  } else {
    cfg.name.as_str()
  };
  let adapter = Adapter::open(wintun, name)?;
  let session = Session::start(Rc::clone(&adapter), DEF_RING_CAP)?;
  let ctl = WinTunCtl::new(Rc::clone(&adapter), cfg)?;
  let filter = FilterCfg {
    drop_link_local: cfg.drop_link_local,
    drop_multicast: cfg.drop_multicast,
  };
  let queue = WinTunQueue::new(session, cfg.headroom, cfg.tailroom, filter);
  Ok((ctl, vec![queue]))
}

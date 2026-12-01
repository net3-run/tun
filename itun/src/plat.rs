//! Compile-time platform selection.
//!
//! Everything above this module depends on [`PlatCtl`], [`PlatQueue`] and
//! [`open_plat`] only, so business code never names a backend and never pays
//! for a `dyn` dispatch. The selection is a `cfg` alias resolved at build time,
//! matching how `hio` assembles its platform primitives.

#[cfg(target_os = "linux")]
mod imp {
  //! Linux selection: multi-queue TUN with the native netlink control plane.

  use itun_linux::LinuxTun;
  use itun_trait::TunCfg;

  use crate::{Error, Result};

  /// Control handle of the Linux backend.
  pub type PlatCtl = itun_linux::LinuxTunCtl;
  /// Packet queue of the Linux backend.
  pub type PlatQueue = itun_linux::LinuxTunQueue;

  /// Opens one Linux TUN device and brings it up.
  ///
  /// The interface is raised before it is returned because neither an address
  /// nor a route takes effect on a down device, and the facade promises a
  /// ready-to-use device to every caller.
  ///
  /// # Errors
  ///
  /// Forwards the configuration rejection, the device failure and the failure
  /// to raise the interface.
  pub fn open_plat(cfg: &TunCfg) -> Result<(PlatCtl, Vec<PlatQueue>)> {
    let (mut ctl, queue_li) = LinuxTun::open(cfg).map_err(|err| Error::Tun(err.into()))?;
    ctl.set_up(true).map_err(Error::Tun)?;
    Ok((ctl, queue_li))
  }
}

#[cfg(target_os = "macos")]
mod imp {
  //! macOS selection: batched `utun` packets with the BSD control plane.

  use itun_mac::{MacTunCtl, MacTunQueue};
  use itun_trait::TunCfg;

  use crate::{Error, Result};

  /// Control handle of the macOS backend.
  pub type PlatCtl = itun_mac::MacTunCtl;
  /// Packet queue of the macOS backend.
  pub type PlatQueue = itun_mac::MacTunQueue;

  /// Opens one macOS `utun` device.
  ///
  /// The kernel assigns the unit through the queue, so the queue is opened
  /// first and its name is handed to the control plane, which raises the
  /// interface and applies the MTU.
  ///
  /// # Errors
  ///
  /// Forwards the configuration rejection, the queue failure and the control
  /// plane failure.
  pub fn open_plat(cfg: &TunCfg) -> Result<(PlatCtl, Vec<PlatQueue>)> {
    let queue = MacTunQueue::open(cfg).map_err(|err| Error::Tun(err.into()))?;
    let ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())
      .map_err(|err| Error::Tun(err.into()))?;
    Ok((ctl, vec![queue]))
  }
}

#[cfg(target_os = "windows")]
mod imp {
  //! Windows selection: the Wintun shared-ring backend.

  use itun_trait::TunCfg;

  use crate::{Error, Result};

  /// Control handle of the Windows backend.
  pub type PlatCtl = itun_win::WinTunCtl;
  /// Packet queue of the Windows backend.
  pub type PlatQueue = itun_win::WinTunQueue;

  /// Opens one Wintun adapter and its session.
  ///
  /// Wintun exposes one shared ring pair per adapter, so the backend returns a
  /// single queue whatever the configured queue count; the runner fans packets
  /// out by flow hash when more cores are requested.
  ///
  /// # Errors
  ///
  /// Forwards the configuration rejection and the first Wintun or Win32 call
  /// that refuses to create the adapter, session or control plane.
  pub fn open_plat(cfg: &TunCfg) -> Result<(PlatCtl, Vec<PlatQueue>)> {
    itun_win::open(cfg).map_err(|err| Error::Tun(err.into()))
  }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!("unsupported target_os for itun");

pub use imp::{PlatCtl, PlatQueue, open_plat};

//! Device creation: clone node, queue attach and offload negotiation.

use std::{
  ffi::CStr,
  fs::{OpenOptions, create_dir_all},
  io,
  os::{
    fd::{AsRawFd, OwnedFd},
    unix::fs::OpenOptionsExt,
  },
  path::Path,
  ptr,
};

use itun_pkt::max_block_byte;
use itun_trait::{TunCfg, TunError};

use super::LinuxTunQueue;
use crate::{
  Error, Result,
  ctl::{LinuxTunCtl, ifreq},
};

/// Path of the TUN clone device.
const TUN_PATH: &str = "/dev/net/tun";

/// NUL-terminated TUN clone device path for `mknod`.
const TUN_C_PATH: &CStr = c"/dev/net/tun";

/// Largest queue count the Linux TUN driver accepts for one interface.
const MAX_QUEUE_CNT: u16 = 256;

/// Entry point of the Linux backend.
pub struct LinuxTun;

impl LinuxTun {
  /// Creates a TUN device with the configured number of queues.
  ///
  /// The first queue creates the interface and the kernel reports its name; the
  /// remaining queues attach to the same interface. Every queue is configured
  /// for `IFF_VNET_HDR` offload when requested, and the control handle applies
  /// the configured MTU before it is returned.
  ///
  /// # Errors
  ///
  /// Returns [`Error::Tun`] for an invalid configuration or a contract
  /// failure, [`Error::Headroom`] when the virtio header does not fit the
  /// reservation, [`Error::InvalidCfg`] when the reservations and MTU exceed
  /// one pool block, and [`Error::Io`] for an operating-system failure.
  pub fn open(cfg: &TunCfg) -> Result<(LinuxTunCtl, Vec<LinuxTunQueue>)> {
    cfg.validate().map_err(Error::Tun)?;
    // Above this the driver refuses an attach only after the interface exists
    // and some descriptors are open, so the limit is rejected up front.
    if cfg.queue_cnt > MAX_QUEUE_CNT {
      return Err(Error::Tun(TunError::InvalidQueueCnt(cfg.queue_cnt)));
    }
    ensure_dev_node();
    let flags = tun_flags(cfg);
    let (first, udp_gso) = open_queue(&cfg.name, flags, cfg.vnet_hdr)?;
    let name = tun_name(first.as_raw_fd())?;
    let mut queue_li = Vec::with_capacity(usize::from(cfg.queue_cnt));
    queue_li.push(LinuxTunQueue::new(first, 0, cfg, udp_gso)?);
    for idx in 1..cfg.queue_cnt {
      let (fd, _) = open_queue(&name, flags, cfg.vnet_hdr)?;
      if tun_name(fd.as_raw_fd())? != name {
        return Err(Error::Tun(TunError::InvalidName));
      }
      queue_li.push(LinuxTunQueue::new(fd, idx, cfg, udp_gso)?);
    }
    let mut ctl = LinuxTunCtl::new(name, cfg, udp_gso)?;
    // The largest block is the carrier limit, not the fast-path slot: an
    // aggregate past the MTU-sized slot is copied once into a bigger block by
    // the overflow path, so the device may build up to the full block size.
    let gso_max = max_block_byte()
      .saturating_sub(usize::from(cfg.headroom))
      .saturating_sub(usize::from(cfg.tailroom));
    let byte = u32::try_from(gso_max).map_err(|_| Error::InvalidCfg)?;
    if let Err(err) = ctl.limit_gso_max(byte) {
      // The attribute is young and a narrow geometry can fall outside the
      // range an older kernel accepts. Losing the cap only costs one dropped
      // aggregate near the block size, so it must not fail the open; any other
      // failure still does.
      let skipped = matches!(
        &err,
        Error::Io(io)
          if matches!(
            io.raw_os_error(),
            Some(libc::EINVAL | libc::EOPNOTSUPP)
          )
      );
      if !skipped {
        return Err(err);
      }
    }
    Ok((ctl, queue_li))
  }
}

/// Creates the TUN clone node when the host image does not provide it.
fn ensure_dev_node() {
  if Path::new(TUN_PATH).exists() {
    return;
  }
  let _ = create_dir_all("/dev/net");
  // SAFETY: `mknod` is called with a constant path and the character-device
  // numbers of the TUN driver; a failure is ignored because the following open
  // reports it with the right context.
  unsafe {
    libc::mknod(
      TUN_C_PATH.as_ptr(),
      libc::S_IFCHR | 0o666,
      libc::makedev(10, 200),
    );
  }
}

/// Flags programmed into `TUNSETIFF`.
fn tun_flags(cfg: &TunCfg) -> libc::c_short {
  let mut flags = libc::IFF_TUN | libc::IFF_NO_PI;
  if cfg.vnet_hdr {
    flags |= libc::IFF_VNET_HDR;
  }
  if cfg.queue_cnt > 1 {
    flags |= libc::IFF_MULTI_QUEUE;
  }
  flags as libc::c_short
}

/// Opens one queue and attaches it to the interface named `name`.
fn open_queue(name: &str, flags: libc::c_short, vnet_hdr: bool) -> Result<(OwnedFd, bool)> {
  let file = OpenOptions::new()
    .read(true)
    .write(true)
    .custom_flags(libc::O_NONBLOCK)
    .open(TUN_PATH)
    .map_err(Error::Io)?;
  let fd = OwnedFd::from(file);
  let mut req = ifreq(name);
  // Writing a `Copy` union field needs no `unsafe`; only reading it would.
  req.ifr_ifru.ifru_flags = flags;
  // SAFETY: `TUNSETIFF` reads the flag field and, for an empty name, writes the
  // assigned name into the `ifreq` this call owns.
  let rc = unsafe { libc::ioctl(fd.as_raw_fd(), libc::TUNSETIFF, ptr::from_mut(&mut req)) };
  if rc < 0 {
    return Err(Error::Io(io::Error::last_os_error()));
  }
  let udp_gso = apply_offload(fd.as_raw_fd(), vnet_hdr)?;
  Ok((fd, udp_gso))
}

/// Programs the device-wide offload mask.
///
/// Returns whether `TUN_F_USO6` was accepted. Kernels older than 6.2 reject it,
/// so the call falls back to TCP-only offload instead of failing the device.
fn apply_offload(fd: libc::c_int, vnet_hdr: bool) -> Result<bool> {
  let tcp = libc::TUN_F_CSUM | libc::TUN_F_TSO6;
  if !vnet_hdr {
    // The offload mask is device-wide and survives a detach, so a persistent
    // interface configured by an earlier offload-aware process must be reset.
    // SAFETY: the mask is a plain integer argument of `TUNSETOFFLOAD`.
    let rc = unsafe { libc::ioctl(fd, libc::TUNSETOFFLOAD, 0_u32) };
    if rc < 0 {
      return Err(Error::Io(io::Error::last_os_error()));
    }
    return Ok(false);
  }
  // SAFETY: both masks are plain integer arguments of `TUNSETOFFLOAD`.
  let rc = unsafe { libc::ioctl(fd, libc::TUNSETOFFLOAD, tcp | libc::TUN_F_USO6) };
  if rc >= 0 {
    return Ok(true);
  }
  let err = io::Error::last_os_error();
  if !matches!(
    err.raw_os_error(),
    Some(libc::EINVAL) | Some(libc::EOPNOTSUPP)
  ) {
    return Err(Error::Io(err));
  }
  // SAFETY: as above; TCP segmentation offload predates USO on every kernel.
  let rc = unsafe { libc::ioctl(fd, libc::TUNSETOFFLOAD, tcp) };
  if rc < 0 {
    return Err(Error::Io(io::Error::last_os_error()));
  }
  Ok(false)
}

/// Reads back the interface name the kernel bound to `fd`.
fn tun_name(fd: libc::c_int) -> Result<String> {
  // An empty name leaves the request zeroed, which is what `TUNGETIFF` fills.
  let mut req = ifreq("");
  // SAFETY: `TUNGETIFF` fills the `ifreq` of a live TUN descriptor.
  let rc = unsafe { libc::ioctl(fd, libc::TUNGETIFF, ptr::from_mut(&mut req)) };
  if rc < 0 {
    return Err(Error::Io(io::Error::last_os_error()));
  }
  // SAFETY: a successful `TUNGETIFF` leaves `ifr_name` NUL-terminated.
  let name = unsafe { CStr::from_ptr(req.ifr_name.as_ptr()) };
  name
    .to_str()
    .map(str::to_owned)
    .map_err(|_| Error::Tun(TunError::InvalidName))
}

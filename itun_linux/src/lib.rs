#![cfg(target_os = "linux")]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(unreachable_pub)]
//! High-performance Linux TUN backend.
//!
//! [`LinuxTun::open`] creates one TUN interface and returns a control handle
//! plus one [`LinuxTunQueue`] per requested queue. Queues are plain packet
//! paths driven by the caller's thread: a queue with no pending packet hands
//! its descriptor to the `hio` watcher instead of spinning on `-EAGAIN`.
//!
//! When the caller enables [`itun_trait::TunCfg::vnet_hdr`], every queue reads
//! and writes the ten-byte Linux `virtio_net_hdr` in place through the packet's
//! headroom, so a TCP or UDP super-packet crosses the kernel boundary without
//! an extra copy or a payload clear. The control handle configures IPv6
//! addresses with duplicate address detection disabled and installs IPv6 routes
//! through native `AF_NETLINK`, so no external process is involved.

mod ctl;
mod error;
mod netlink;
mod queue;

#[cfg(feature = "test-util")]
pub mod test_util;

pub use ctl::LinuxTunCtl;
pub use error::{Error, Result};
pub use queue::{LinuxTun, LinuxTunQueue};

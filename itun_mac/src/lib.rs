#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(unreachable_pub)]
//! High-performance macOS `utun` backend.
//!
//! The crate drives the XNU control socket with the private `recvmsg_x` and
//! `sendmsg_x` batched calls: one system call moves up to 64 packets, and two
//! `iovec` entries per packet let the kernel write the four-byte protocol-family
//! header into scratch memory while the IPv6 payload lands straight inside a
//! [`itun_pkt::PktBuf`]. No receive path moves or clears a payload byte.
//!
//! When a sandbox hides the batched symbols, `MacTunQueue` falls back to one
//! `recvmsg` or `sendmsg` per packet. The control plane uses the native BSD
//! `ioctl` and `PF_ROUTE` interfaces, so no `ifconfig` or `route` process is
//! ever spawned.
//!
//! Every Darwin system call lives behind `#[cfg(target_os = "macos")]`; the
//! wire-format helpers compile and are tested on every platform, and are
//! exported behind the `test-util` feature.

#[cfg(not(target_os = "macos"))]
use {hio as _, itun_pkt as _};

mod ctl;
mod error;
mod queue;
#[cfg(target_os = "macos")]
mod sys;

#[cfg(target_os = "macos")]
pub use ctl::MacTunCtl;
#[cfg(feature = "test-util")]
pub use ctl::{RT_MSG_HDR_LEN, RouteOp, SOCKADDR_DL_LEN, SOCKADDR_IN6_LEN, encode_route, pad_addr};
pub use error::{Error, Result};
#[cfg(target_os = "macos")]
pub use queue::MacTunQueue;
#[cfg(feature = "test-util")]
pub use queue::msg::{
  CTLIOCGINFO, MSG_HDR_X_LAYOUT, MSG_HDR_X_SIZE, UTUN_AF_INET6, UTUN_HDR_LEN, utun_hdr_af,
  utun_hdr_encode, utun_unit,
};

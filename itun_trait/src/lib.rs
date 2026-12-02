#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(unreachable_pub)]
//! Pure contract layer for the `itun` IPv6 virtual NIC.
//!
//! The crate owns no device, buffer or runtime. It states what a platform
//! backend and a downstream virtual network must provide, so every layer above
//! can be written once against [`TunQueue`], [`TunCtl`], [`TunPkt`] and
//! [`Vnet`]. Nothing here knows how the underlying transport (Yggdrasil,
//! Mycelium, QUIC, ...) addresses its peers.
//!
//! Two properties shape the signatures:
//!
//! - Every asynchronous method returns a bare `impl Future` with an explicit
//!   `use<..>` capture list. There is no `dyn`, no boxed future and no `Send`
//!   bound, because the runtime is thread-per-core: a future may hold a
//!   `!Send` borrow for its whole life and the compiler still accepts it.
//! - Packets carry a symmetric `headroom` and `tailroom`, so encapsulation
//!   headers, AEAD nonces and authentication tags are written in place instead
//!   of moving the payload.

mod addr;
mod cache;
mod cfg;
mod ctl;
mod error;
mod pkt;
mod queue;
mod vnet;

#[cfg(feature = "test-util")]
#[cfg_attr(docsrs, doc(cfg(feature = "test-util")))]
pub mod test_util;

pub use addr::{Ipv6Cidr, Ipv6Route, NetId};
pub use cache::CtlCache;
pub use cfg::{MIN_MTU, TunCfg};
pub use ctl::{CtlCmd, CtlSink, TunCtl};
pub use error::{Result, TunError};
pub use pkt::{GsoKind, PktMeta, TunBatch, TunPkt};
pub use queue::TunQueue;
pub use vnet::{Vnet, VnetSpec};

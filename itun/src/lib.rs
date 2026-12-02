#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(unreachable_pub)]
//! Static cross-platform facade for the `itun` IPv6 virtual NIC.
//!
//! Business code depends on this crate only. The platform backend is chosen by
//! a compile-time alias ([`PlatCtl`], [`PlatQueue`], [`open_plat`]), so no
//! `dyn` dispatch appears on the packet or control path, mirroring how `hio`
//! assembles its platform primitives.
//!
//! Three entry points cover the usual deployments:
//!
//! - [`serve_local`] drives one queue and one [`Vnet`](itun_trait::Vnet) on the
//!   calling core, which is what a test or a single-core host needs.
//! - [`run_pinned`] opens the device and binds one network per configured queue
//!   across CPU-pinned cores, with a lock-free cross-core fan-out for backends
//!   that expose a single native queue.
//! - [`run_pinned_with_stop`] does the same but takes a per-core stop source, so
//!   an idle device can be shut down cleanly.
//!
//! Every entry point hands the network a cloneable [`CtlHandle`], so a downstream task can add
//! or remove virtual IPv6 addresses and routes, or change the MTU, while the
//! device runs. The handle queues a command and resolves once the control core
//! applied it: no lock is involved, the command itself is moved rather than
//! copied, and the queue only allocates when it grows a segment.
//!
//! Optional subsystems are compiled in by feature:
//!
//! - `mux` re-exports [`itun_mux`] as [`mux`] for several networks on one NIC.
//! - `hot` re-exports [`elev`], `hotup` as [`hot`], and `hotup::abi` as [`abi`]
//!   for privilege elevation, hot-reload supervision, and core library handshake.
//! - `mock` re-exports [`itun_mock`] as [`mock`] for deterministic rootless tests.

mod ctl_mesh;
mod error;
mod plat;
mod runner;
pub mod stop;

pub use ctl_mesh::{CtlHandle, CtlServer};
#[cfg(feature = "hot")]
pub use elev;
pub use error::{Error, Result};
#[cfg(feature = "hot")]
pub use hotup::{self as hot, abi};
#[cfg(feature = "mock")]
pub use itun_mock as mock;
#[cfg(feature = "mux")]
pub use itun_mux as mux;
pub use plat::{PlatCtl, PlatQueue, open_plat};
pub use runner::{run_pinned, run_pinned_with_stop, serve_local};

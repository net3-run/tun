#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(unreachable_pub)]
//! Benchmark suite for the `itun` IPv6 virtual NIC.
//!
//! Two suites share one measurement contract:
//!
//! - [`Suite::Pkt`] exercises the packet path without a device: IPv6 parse and
//!   filter, TCP/UDP checksums, GRO coalescing, GSO segmentation, and mux flow
//!   cache versus longest-prefix lookup.
//! - [`Suite::Tun`] runs the end-to-end pipeline. The default case drives
//!   `serve_local` over a rootless `MockTunPair`; `--real-tun` repeats the echo
//!   over `/dev/net/tun` on Linux, `utun` on macOS and Wintun on Windows for
//!   `itun` (plus `itun+vnet_hdr` on Linux), and `tun-rs` when the `cmp`
//!   feature is enabled.
//!
//! Every row reports throughput, per-unit p50/p99 latency, RSS, `getrusage`
//! counters and a deterministic output fingerprint. `cargo bench` pins one
//! suite per harness and the `bench` example runs whichever suites the command
//! line names, so the multi-host collector drives the example. The
//! report-level `parity` value depends only on case identity and case output,
//! never on timing, so results collected from several hosts can be checked for
//! equivalence.

#![expect(
  clippy::disallowed_macros,
  reason = "the benchmark CLI owns its report and argument diagnostics"
)]
mod base;
mod error;
mod pkt;
mod tun;

pub(crate) use base::Report;
use base::emit;
#[cfg(feature = "test-util")]
pub use base::test_util;
pub use base::{Opt, Suite, opt_parse};
pub(crate) use error::Result;

/// Runs one suite with explicit options.
pub(crate) fn run(suite: Suite, opt: &Opt) -> Report {
  let mut row_li = Vec::new();
  if matches!(suite, Suite::Pkt | Suite::All) {
    row_li.extend(pkt::suite(opt));
  }
  if matches!(suite, Suite::Tun | Suite::All) {
    row_li.extend(tun::suite(opt));
  }
  Report::new(row_li)
}

/// Command line entry shared by every benchmark binary.
///
/// `suite` pins one suite for a `cargo bench` harness; the general entry passes
/// `None` and lets the command line choose. Argument parsing and report output
/// therefore live in one place instead of once per binary.
pub fn main_with(suite: Option<Suite>) {
  use std::env::args;

  let arg_li: Vec<String> = args().skip(1).collect();
  let opt = opt_parse(&arg_li);
  let report = run(suite.unwrap_or_else(|| opt.suite()), &opt);
  emit(&report, &opt);
}

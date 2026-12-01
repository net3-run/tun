//! End-to-end pipeline benchmark entry.
//!
//! The default run is the rootless `MockTunPair` plus `serve_local` pipeline.
//! With `--real-tun` it additionally measures a real device (`/dev/net/tun` on
//! Linux, `utun` on macOS, Wintun on Windows), which needs the privilege that
//! opens a TUN interface.

use itun_bench::{Suite, main_with};

fn main() {
  main_with(Some(Suite::Tun));
}

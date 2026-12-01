//! Packet-path microbenchmark entry.
//!
//! Run with `cargo bench -p itun_bench --bench pkt_bench`; pass `--json` for
//! the machine readable report and `--sec` to widen or narrow one sample.

use itun_bench::{Suite, main_with};

fn main() {
  main_with(Some(Suite::Pkt));
}

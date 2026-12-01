//! Command line entry of the itun benchmark suite.
//!
//! Run without a suite name for both suites, or pass `pkt`, `tun` or `all`
//! before the flags. Pass `--json` to print the machine readable report on
//! stdout for the multi-host collector.

use itun_bench::main_with;

fn main() {
  main_with(None);
}

//! Tests of the numbers the suite reports.
//!
//! Only the arithmetic and the fingerprint rule are covered here: running a
//! real case needs a device and a fixed sample window, while these two decide
//! every published figure and fail silently when they regress.

use aok::{OK, Void};
use itun_bench::{opt_parse, test_util};

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

#[test]
fn percentile_interpolates_between_samples() -> Void {
  let sorted = [1.0, 2.0, 3.0, 4.0];
  assert_eq!(test_util::percentile_of(&sorted, 0.0), 1.0);
  assert_eq!(test_util::percentile_of(&sorted, 1.0), 4.0);
  // Four samples put the median halfway between the two middle ones.
  assert_eq!(test_util::percentile_of(&sorted, 0.5), 2.5);
  // An empty sample set reports zero instead of panicking on the index.
  assert_eq!(test_util::percentile_of(&[], 0.5), 0.0);
  OK
}

#[test]
fn published_rates_follow_the_sampled_work() -> Void {
  // 1232 bytes in 20 ns is 50.0 Mpps and 492.8 Gbps; a regression in either
  // constant would shift every published table by orders of magnitude.
  let (mpps, gbps) = test_util::rate_of(20.0, 1.0, 1232.0);
  assert!((mpps - 50.0).abs() < 1e-9, "mpps was {mpps}");
  assert!((gbps - 492.8).abs() < 1e-9, "gbps was {gbps}");
  // No time elapsed means no rate, never an infinity.
  assert_eq!(test_util::rate_of(0.0, 1.0, 1232.0), (0.0, 0.0));
  OK
}

#[test]
fn percentile_interpolates_the_tail() -> Void {
  // Four samples put q=0.99 between the third and the fourth element.
  assert!((test_util::percentile_of(&[1.0, 2.0, 3.0, 4.0], 0.99) - 3.97).abs() < 1e-9);
  OK
}

#[test]
fn parity_ignores_skipped_rows() -> Void {
  let measured = [("gro_udp", "itun", "0123456789abcdef", false)];
  let with_skip = [
    ("gro_udp", "itun", "0123456789abcdef", false),
    ("real_tun", "itun", "0000000000000000", true),
  ];
  assert_eq!(
    test_util::parity_of(&measured),
    test_util::parity_of(&with_skip),
    "a skipped row must not change the fingerprint"
  );
  let other = [("gro_udp", "itun", "fedcba9876543210", false)];
  assert_ne!(
    test_util::parity_of(&measured),
    test_util::parity_of(&other),
    "a different digest must change the fingerprint"
  );
  OK
}

#[test]
fn sec_argument_is_clamped_and_ignores_non_finite() -> Void {
  let parse =
    |arg_li: &[&str]| opt_parse(&arg_li.iter().map(|arg| arg.to_string()).collect::<Vec<_>>());
  let default = test_util::sec(&parse(&[]));
  assert_eq!(test_util::sec(&parse(&["--sec", "9"])), 1.0);
  assert_eq!(test_util::sec(&parse(&["--sec", "0"])), 0.001);
  assert_eq!(
    test_util::sec(&parse(&["--sec", "NaN"])),
    default,
    "a NaN window must leave the default in place"
  );
  OK
}

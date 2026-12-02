//! Shared measurement contract, statistics and result report.
//!
//! Every benchmark entry implements [`SyncCase`]: an implementation name that
//! becomes part of the row identity, a `prep` hook that restores long-lived
//! state before a timed batch, a `run` method that executes a batch and reports
//! the packets and bytes it moved, and a `digest` that fingerprints the
//! deterministic output of the case.
//!
//! The runner calibrates one batch to fill a short sample window, then times a
//! fixed number of samples and reports the per-unit p50/p99 latency,
//! throughput, RSS and `getrusage` counters as one row. The report fingerprint
//! `parity` only covers case identity and case digests, so it stays equal
//! across hosts and builds that produce the same output.

use core::hint::black_box;
#[cfg(any(unix, windows))]
use core::mem::MaybeUninit;
#[cfg(windows)]
use core::mem::size_of;
#[cfg(target_os = "windows")]
use std::env;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "macos")]
use std::process::Command;
use std::{
  env::consts::{ARCH, OS},
  thread::available_parallelism,
  time::Instant,
};

use ihash::hash64;
use sonic_rs::{Serialize, to_string};
#[cfg(windows)]
use windows_sys::Win32::System::{
  ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
  Threading::GetCurrentProcess,
};

/// Timed samples collected per case.
const SAMPLE_CNT: usize = 31;

/// Upper bound of the calibration loop for a normal case.
pub(crate) const CAL_MAX: u64 = 1 << 24;

/// Default seconds one timed sample aims for.
const SAMPLE_SEC: f64 = 0.05;

/// Shortest sample window `--sec` accepts.
const SEC_MIN: f64 = 0.001;

/// Longest sample window `--sec` accepts.
const SEC_MAX: f64 = 1.0;

/// Nanoseconds of one second, the base of every derived figure.
const NS_PER_SEC: f64 = 1e9;

/// `pkt / ns * 1e3` converts packets per nanosecond to millions per second.
const MPPS_SCALE: f64 = 1e3;

/// `byte / ns * 8` converts bytes per nanosecond to gigabits per second.
const GBIT_PER_BYTE_NS: f64 = 8.0;

/// Tail percentile.
const Q99: f64 = 0.99;

/// Suite selected on the command line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Suite {
  /// Packet parsing, checksum, GRO, GSO and mux microbenchmarks.
  Pkt,
  /// `serve_local` pipeline and real TUN end-to-end benchmarks.
  Tun,
  /// Both suites in one report.
  #[default]
  All,
}

impl Suite {
  /// Parses the suite name accepted on the command line.
  fn parse(text: &str) -> Option<Self> {
    match text {
      "pkt" => Some(Self::Pkt),
      "tun" => Some(Self::Tun),
      "all" => Some(Self::All),
      _ => None,
    }
  }
}

/// Command line options shared by the bench targets and the example.
pub struct Opt {
  /// Suite selected on the command line.
  suite: Suite,
  /// Emits the report as one JSON document on stdout.
  json: bool,
  /// Runs the privileged real TUN comparison.
  real_tun: bool,
  /// Seconds one timed sample aims for.
  sec: f64,
  /// Keeps rows whose scene or implementation contains this substring.
  filter: String,
}

impl Opt {
  /// Suite selected on the command line.
  pub(crate) fn suite(&self) -> Suite {
    self.suite
  }

  /// Whether the row passes the substring filter.
  pub(crate) fn keep(&self, scene: &str, imp: &str) -> bool {
    self.filter.is_empty() || scene.contains(&self.filter) || imp.contains(&self.filter)
  }

  /// Whether the privileged real TUN comparison was requested.
  pub(crate) fn real_tun(&self) -> bool {
    self.real_tun
  }

  /// Sample window in seconds.
  pub(crate) fn sec(&self) -> f64 {
    self.sec
  }
}

impl Default for Opt {
  fn default() -> Self {
    Self {
      suite: Suite::All,
      json: false,
      real_tun: false,
      sec: SAMPLE_SEC,
      filter: String::new(),
    }
  }
}

/// Parses the benchmark argument list.
///
/// Unknown arguments are reported on stderr and ignored, so a wrapper script
/// can pass extra flags without aborting a long collection run.
pub fn opt_parse(arg_li: &[String]) -> Opt {
  let mut opt = Opt::default();
  let mut arg_it = arg_li.iter();
  while let Some(arg) = arg_it.next() {
    match arg.as_str() {
      "--json" => opt.json = true,
      "--real-tun" => opt.real_tun = true,
      // Cargo passes its own target marker to a `harness = false` bench.
      "--bench" => {}
      "--sec" => match arg_it.next() {
        Some(text) => match text.parse::<f64>() {
          // `f64::clamp` passes NaN through, and a NaN window would collapse
          // the sample budget to zero iterations.
          Ok(sec) if sec.is_finite() => opt.sec = sec.clamp(SEC_MIN, SEC_MAX),
          Ok(_) => eprintln!("--sec must be finite: {text}"),
          Err(_) => eprintln!("--sec is not a number: {text}"),
        },
        None => eprintln!("--sec needs a value"),
      },
      "--filter" => match arg_it.next() {
        Some(text) => opt.filter = text.clone(),
        None => eprintln!("--filter needs a value"),
      },
      other => match Suite::parse(other) {
        Some(suite) => opt.suite = suite,
        None => eprintln!("unknown bench argument: {other}"),
      },
    }
  }
  opt
}

/// Secondary work one case moved during a batch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Amt {
  /// Packets moved, counted in both directions when a round trip runs.
  pub pkt: u64,
  /// Payload bytes moved.
  pub byte: u64,
}

impl Amt {
  /// Builds one work report.
  pub(crate) const fn new(pkt: u64, byte: u64) -> Self {
    Self { pkt, byte }
  }
}

/// One measurable implementation of a benchmark scene.
pub(crate) trait SyncCase {
  /// Implementation name stamped into the result row.
  const NAME: &'static str;

  /// Implementation name of this instance; the constant by default.
  fn imp(&self) -> &'static str {
    Self::NAME
  }

  /// Restores long-lived state before a timed batch.
  fn prep(&mut self) {}

  /// Runs `iter` units and reports the work they moved.
  fn run(&mut self, iter: u64) -> Amt;

  /// Deterministic fingerprint of this case's output.
  fn digest(&mut self) -> u64;

  /// Failure observed while running, which turns the row into a skipped one.
  fn failure(&self) -> Option<String> {
    None
  }
}

/// Snapshot of the resource counters maintained by the operating system.
#[derive(Clone, Copy, Default)]
struct Res {
  /// Peak resident set size in kibibytes, where the platform reports it.
  rss_kib: u64,
  /// Voluntary context switches, the closest `getrusage` counter to blocking
  /// operating-system calls.
  sys_cnt: u64,
  /// Involuntary context switches caused by the scheduler.
  ctx_sw: u64,
}

/// Reads the current resource counters.
#[cfg(unix)]
fn res_now() -> Res {
  use libc::{RUSAGE_SELF, getrusage, rusage};

  let mut usage = MaybeUninit::<rusage>::zeroed();
  // SAFETY: `getrusage` writes one `rusage` into the supplied pointer, and the
  // pointer comes from a live `MaybeUninit` of exactly that type.
  let rc = unsafe { getrusage(RUSAGE_SELF, usage.as_mut_ptr()) };
  if rc != 0 {
    return Res::default();
  }
  // SAFETY: a zero return code means `getrusage` initialized the whole struct.
  let usage = unsafe { usage.assume_init() };
  // Linux and the BSD family report `ru_maxrss` in kibibytes; macOS reports
  // bytes.
  #[cfg(target_os = "macos")]
  let rss_kib = u64::try_from(usage.ru_maxrss).unwrap_or(0) / 1024;
  #[cfg(not(target_os = "macos"))]
  let rss_kib = u64::try_from(usage.ru_maxrss).unwrap_or(0);
  Res {
    rss_kib,
    sys_cnt: u64::try_from(usage.ru_nvcsw).unwrap_or(0),
    ctx_sw: u64::try_from(usage.ru_nivcsw).unwrap_or(0),
  }
}

/// Reports peak working set RSS on Windows.
#[cfg(windows)]
fn res_now() -> Res {
  let mut pmc = MaybeUninit::<PROCESS_MEMORY_COUNTERS>::zeroed();
  // SAFETY: `GetCurrentProcess` returns a valid pseudo-handle and `pmc` is writable
  // storage of size `PROCESS_MEMORY_COUNTERS`.
  let ok = unsafe {
    let ptr = pmc.as_mut_ptr();
    (*ptr).cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    K32GetProcessMemoryInfo(
      GetCurrentProcess(),
      ptr,
      size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
    )
  };
  if ok == 0 {
    return Res::default();
  }
  // SAFETY: a non-zero return confirms `K32GetProcessMemoryInfo` populated `pmc`.
  let pmc = unsafe { pmc.assume_init() };
  Res {
    rss_kib: (pmc.PeakWorkingSetSize as u64) / 1024,
    sys_cnt: 0,
    ctx_sw: 0,
  }
}

/// Reports no resource counters on platforms without `getrusage` or Windows PDH/PSAPI.
#[cfg(not(any(unix, windows)))]
fn res_now() -> Res {
  Res::default()
}

/// Millions of packets and gigabits per second implied by one sample.
///
/// `p50_ns` is nanoseconds per unit of work, so a caller passing the packet and
/// byte counts of the same timed run gets the two published rates; a non-positive
/// duration reports zeros instead of an infinity.
pub(crate) fn derive_rate(p50_ns: f64, pkt_per: f64, byte_per: f64) -> (f64, f64) {
  if p50_ns <= 0.0 {
    return (0.0, 0.0);
  }
  (
    pkt_per * MPPS_SCALE / p50_ns,
    byte_per * GBIT_PER_BYTE_NS / p50_ns,
  )
}

/// Interpolated percentile of an ascending sample slice.
fn percentile(sorted: &[f64], q: f64) -> f64 {
  if sorted.is_empty() {
    return 0.0;
  }
  let last = sorted.len() - 1;
  let pos = q.clamp(0.0, 1.0) * last as f64;
  let lo = pos.floor() as usize;
  let hi = pos.ceil() as usize;
  if lo == hi {
    sorted[lo]
  } else {
    sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo as f64)
  }
}

/// Test-only surface for the numbers the report publishes.
///
/// The percentile interpolation and the fingerprint rule decide every figure a
/// published table shows, and a silent regression in either changes the numbers
/// without failing anything; both are exercised from `tests/`.
#[cfg(feature = "test-util")]
pub mod test_util {
  use super::{Opt, Report, Row, percentile};

  /// One `(scene, imp, parity, skipped)` row summary.
  type ParityPart<'a> = (&'static str, &'static str, &'a str, bool);

  /// Interpolated percentile of an ascending sample slice.
  pub fn percentile_of(sorted: &[f64], q: f64) -> f64 {
    percentile(sorted, q)
  }

  /// Fingerprint a report publishes for these `(scene, imp, parity, skipped)`
  /// rows.
  pub fn parity_of(part_li: &[ParityPart<'_>]) -> String {
    let row_li = part_li
      .iter()
      .map(|(scene, imp, parity, skipped)| Row {
        scene,
        imp,
        unit: "pkt",
        iter: 0,
        p50_ns: 0.0,
        p99_ns: 0.0,
        mpps: 0.0,
        throughput_gbps: 0.0,
        rss_kib: 0,
        sys_cnt: 0,
        ctx_sw: 0,
        parity: (*parity).to_owned(),
        skip: if *skipped {
          String::from("skipped")
        } else {
          String::new()
        },
      })
      .collect();
    Report::new(row_li).parity
  }

  /// Seconds one timed sample aims for.
  pub fn sec(opt: &Opt) -> f64 {
    opt.sec
  }

  /// Millions of packets and gigabits per second implied by one sample.
  pub fn rate_of(p50_ns: f64, pkt_per: f64, byte_per: f64) -> (f64, f64) {
    super::derive_rate(p50_ns, pkt_per, byte_per)
  }
}

/// Fingerprints a list of integer fields.
pub(crate) fn digest_u64(field_li: &[u64]) -> u64 {
  let mut buf = Vec::with_capacity(field_li.len() * 8);
  for field in field_li {
    buf.extend_from_slice(&field.to_be_bytes());
  }
  hash64(&buf)
}

/// One measured result row.
#[derive(Debug, Serialize)]
pub(crate) struct Row {
  /// Scenario identity shared by every implementation.
  pub scene: &'static str,
  /// Implementation name.
  pub imp: &'static str,
  /// Unit one timed iteration executes, such as `pkt`, `batch` or `rt`.
  pub unit: &'static str,
  /// Units of one timed sample.
  pub iter: u64,
  /// Median nanoseconds per unit.
  pub p50_ns: f64,
  /// Ninety-ninth percentile nanoseconds per unit.
  pub p99_ns: f64,
  /// Million packets per second derived from the median.
  pub mpps: f64,
  /// Gigabits per second derived from the median.
  pub throughput_gbps: f64,
  /// Peak resident set size of the process after the case ran.
  pub rss_kib: u64,
  /// Voluntary context switches taken while the case ran.
  pub sys_cnt: u64,
  /// Involuntary context switches taken while the case ran.
  pub ctx_sw: u64,
  /// Deterministic output fingerprint of the case.
  pub parity: String,
  /// Why the row was not measured; empty for a measured row.
  pub skip: String,
}

/// Builds a row the host could not measure.
pub(crate) fn skip_row(
  scene: &'static str,
  imp: &'static str,
  unit: &'static str,
  reason: String,
) -> Row {
  Row {
    scene,
    imp,
    unit,
    iter: 0,
    p50_ns: 0.0,
    p99_ns: 0.0,
    mpps: 0.0,
    throughput_gbps: 0.0,
    rss_kib: 0,
    sys_cnt: 0,
    ctx_sw: 0,
    parity: format!("{:016x}", 0),
    skip: reason,
  }
}

/// Host description recorded beside every report.
#[derive(Debug, Serialize)]
struct Meta {
  /// Operating system tag of `std::env::consts`.
  os: &'static str,
  /// Architecture tag of `std::env::consts`.
  arch: &'static str,
  /// Available parallelism reported by the standard library.
  cpu: usize,
  /// CPU model the run was pinned to, or `unknown` where the platform has no
  /// such query; recorded so two reports can be compared at a glance.
  model: String,
}

/// Best-effort CPU model name of the current host.
#[cfg_attr(
  target_os = "macos",
  expect(
    clippy::disallowed_methods,
    reason = "macOS has no standard CPU brand query, so the report runs `sysctl` once"
  )
)]
fn cpu_model() -> String {
  #[cfg(target_os = "macos")]
  {
    let out = Command::new("sysctl")
      .args(["-n", "machdep.cpu.brand_string"])
      .output();
    if let Ok(out) = out {
      let text = String::from_utf8_lossy(&out.stdout);
      let trimmed = text.trim();
      if !trimmed.is_empty() {
        return trimmed.to_owned();
      }
    }
  }
  #[cfg(target_os = "linux")]
  {
    if let Ok(text) = fs::read_to_string("/proc/cpuinfo") {
      // x86 exposes `model name`; arm64 boards put the marketing name in
      // `Hardware`, and some kernels only carry `Processor`.
      for key in ["model name", "Hardware", "Processor"] {
        for line in text.lines() {
          let Some(rest) = line.strip_prefix(key) else {
            continue;
          };
          if let Some(name) = rest.split(':').nth(1) {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
              return trimmed.to_owned();
            }
          }
        }
      }
    }
  }
  #[cfg(target_os = "windows")]
  {
    if let Some(name) = env::var_os("PROCESSOR_IDENTIFIER") {
      let text = name.to_string_lossy();
      if !text.is_empty() {
        return text.into_owned();
      }
    }
  }
  String::from("unknown")
}

/// Whole report written by one benchmark binary run.
#[derive(Debug, Serialize)]
pub(crate) struct Report {
  /// Registry fingerprint every merged host must agree on.
  parity: String,
  /// Host description.
  meta: Meta,
  /// Measured and skipped rows.
  row_li: Vec<Row>,
}

impl Report {
  /// Builds a report and derives its deterministic fingerprint.
  ///
  /// Skipped rows are excluded from the fingerprint: a skip means "not
  /// measured here", not "produced different output", and folding its zero
  /// digest in would make a permission or busy-device difference look like a
  /// determinism failure. The collector compares the skipped case sets
  /// separately and only logs a differing reason.
  pub(crate) fn new(row_li: Vec<Row>) -> Self {
    let mut part_li: Vec<String> = row_li
      .iter()
      .filter(|row| row.skip.is_empty())
      .map(|row| format!("{}/{}:{}", row.scene, row.imp, row.parity))
      .collect();
    part_li.sort_unstable();
    let parity = format!("{:016x}", hash64(part_li.join("\n").as_bytes()));
    Self {
      parity,
      meta: Meta {
        os: OS,
        arch: ARCH,
        cpu: available_parallelism().map_or(1, usize::from),
        model: cpu_model(),
      },
      row_li,
    }
  }
}

/// Measures one case and returns its row.
///
/// `iter_max` bounds the calibration loop; a batch-scoped case that cannot be
/// repeated on the same state sets it to one and uses [`SyncCase::prep`] before
/// every timed sample.
pub(crate) fn measure<C: SyncCase>(
  scene: &'static str,
  case: &mut C,
  opt: &Opt,
  iter_max: u64,
  unit: &'static str,
) -> Row {
  let iter_max = iter_max.max(1);
  let imp = case.imp();
  // Warm up caches and any lazy runtime state outside the timed region.
  case.prep();
  black_box(case.run(iter_max.min(64)));

  let target_ns = (opt.sec() * NS_PER_SEC) as u128;
  let mut iter = 1_u64;
  let mut confirmed = false;
  loop {
    case.prep();
    let t0 = Instant::now();
    black_box(case.run(black_box(iter)));
    let spent_ns = t0.elapsed().as_nanos().max(1);
    // A device that is not answering costs its whole stall window per run, so a
    // failure detected during calibration ends the row instead of paying for
    // thirty-one more samples that cannot be published either.
    if let Some(reason) = case.failure() {
      return skip_row(scene, imp, unit, reason);
    }
    if spent_ns >= target_ns {
      if iter == 1 && iter_max > 1 && !confirmed {
        confirmed = true;
        continue;
      }
      break;
    }
    if iter >= iter_max {
      break;
    }
    let want = (u128::from(iter) * target_ns / spent_ns) as u64;
    iter = want.max(iter.saturating_mul(2)).min(iter_max).max(1);
  }

  let res0 = res_now();
  // Time and amount stay paired per sample, so throughput is never the last
  // run's packet count divided by another run's latency.
  let mut sample_li: Vec<(f64, u64, u64)> = Vec::with_capacity(SAMPLE_CNT);
  for _ in 0..SAMPLE_CNT {
    case.prep();
    let t0 = Instant::now();
    let amt = black_box(case.run(black_box(iter)));
    let spent_ns = t0.elapsed().as_nanos() as f64;
    sample_li.push((spent_ns / iter as f64, amt.pkt, amt.byte));
    if let Some(reason) = case.failure() {
      return skip_row(scene, imp, unit, reason);
    }
  }
  let res1 = res_now();
  // The digest runs before the failure check because it is what proves the
  // device returned the expected bytes: a case whose digest fails must become a
  // skipped row, not a row reporting an all-zero fingerprint that would abort
  // the cross-host parity check.
  let parity = format!("{:016x}", case.digest());

  if let Some(reason) = case.failure() {
    return skip_row(scene, imp, unit, reason);
  }

  sample_li.sort_unstable_by(|left, right| f64::total_cmp(&left.0, &right.0));
  let ns_li: Vec<f64> = sample_li.iter().map(|sample| sample.0).collect();
  // The median sample supplies the rates as well as the median time, so both
  // describe one run; that holds while the sample count is odd and the
  // interpolated 50th percentile is the middle element.
  const _: () = assert!(SAMPLE_CNT % 2 == 1);
  let median = sample_li[sample_li.len() / 2];
  let p50_ns = median.0;
  let p99_ns = percentile(&ns_li, Q99);
  let (mpps, throughput_gbps) = derive_rate(
    p50_ns,
    median.1 as f64 / iter as f64,
    median.2 as f64 / iter as f64,
  );
  Row {
    scene,
    imp,
    unit,
    iter,
    p50_ns,
    p99_ns,
    mpps,
    throughput_gbps,
    rss_kib: res1.rss_kib,
    sys_cnt: res1.sys_cnt.saturating_sub(res0.sys_cnt),
    ctx_sw: res1.ctx_sw.saturating_sub(res0.ctx_sw),
    parity,
    skip: String::new(),
  }
}

/// Writes the report as JSON or as a human readable table.
pub(crate) fn emit(report: &Report, opt: &Opt) {
  if opt.json {
    match to_string(report) {
      Ok(text) => println!("{text}"),
      Err(err) => eprintln!("serialize report failed: {err}"),
    }
    return;
  }
  println!("parity {}", report.parity);
  println!(
    "host {} {} cpu {}",
    report.meta.os, report.meta.arch, report.meta.cpu
  );
  println!(
    "{:<18} {:<14} {:<5} {:>12} {:>12} {:>10} {:>9} {:>9} {:>9} {:>9}",
    "scene", "imp", "unit", "p50_ns", "p99_ns", "mpps", "gbps", "rss_kib", "sys_cnt", "ctx_sw"
  );
  for row in &report.row_li {
    if !row.skip.is_empty() {
      println!(
        "{:<18} {:<14} {:<5} skip {}",
        row.scene, row.imp, row.unit, row.skip
      );
      continue;
    }
    println!(
      "{:<18} {:<14} {:<5} {:>12.1} {:>12.1} {:>10.2} {:>9.2} {:>9} {:>9} {:>9}",
      row.scene,
      row.imp,
      row.unit,
      row.p50_ns,
      row.p99_ns,
      row.mpps,
      row.throughput_gbps,
      row.rss_kib,
      row.sys_cnt,
      row.ctx_sw
    );
  }
}

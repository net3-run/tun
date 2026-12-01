# itun_bench

Package-processing and end-to-end performance benchmark suite for `itun`.

Collects throughput, per-unit P50/P99 latency, RSS, context-switch counts, and deterministic output fingerprints in a unified manner—capable of running on unprivileged in-memory devices as well as comparing against other implementations on real TUN devices.

This is a workspace-internal tool not published externally; its entry points are `examples/bench.rs` and two `[[bench]]` targets with `harness = false`.

## Performance Benchmark

${ ./bench.md }

## Basic Usage

```sh
# Run both suites and emit JSON output
cargo run --profile bench --example bench -p itun_bench -- --json all

# Benchmark packet processing only
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Append real TUN loopback; requires permission to open /dev/net/tun, utun, or Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

You can also run a single harness directly:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suites

### Packet-processing suite

No device is opened; hot paths of `itun_pkt` and `itun_mux` are measured directly.

| Scenario | Workload | Unit |
| --- | --- | --- |
| `ipv6_parse` | Parse fixed-length IPv6 headers and filter by destination address, mixing routable, link-local, and multicast packets | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Recompute TCP/UDP checksums | `pkt` |
| `gro_tcp` / `gro_udp` | Receive-side aggregation of a batch of segments in the same flow | `batch` |
| `gso_tcp` / `gso_udp` | Transmit-side segmentation of a super-packet | `split` |
| `mux_cache_hit` | Dispatch on flow-cache hit | `batch` |
| `mux_lpm_miss` | Longest-prefix-match after cache flush | `batch` |

### End-to-end suite

The default scenario `serve_local` runs a full loopback on `MockTunPair`: the peer injects a request, the virtual network swaps addresses and ports before echoing back, and the peer consumes the reply. One round trip covers device receive, filtering, pool allocation, network dispatch, and device transmit.

`--real-tun` appends the `real_tun` scenario, running the same loopback on a real device:

- Linux: two configurations, `itun+vnet_hdr` and `itun`.
- macOS: `itun` on `utun`.
- Windows: `itun` on Wintun.

With the `cmp` feature enabled, real-device scenarios also run a `tun-rs` baseline.

### Measurement Semantics

Each scenario first calibrates a batch of work so that one sample approximates the target window, then collects 31 samples.

Both suites aggregate by actual payload bytes moved by the device, so rows across platforms are directly comparable.

Each row reports:

- `p50_ns` / `p99_ns`: median and 99th-percentile time per unit of work.
- `mpps` / `throughput_gbps`: derived from the median sample's packet count and byte count.
- `rss_kib`: peak resident memory of the process.
- `sys_cnt` / `ctx_sw`: voluntary and involuntary context switches; Windows has no corresponding counters, so both columns are always zero.
- `parity`: deterministic output fingerprint for the scenario.

The fingerprints for both end-to-end scenarios are taken from the bytes the device actually echoes back, so returning incorrect packets changes the fingerprint, and not returning packets at all causes the row to be marked as skipped.

Rows that fail to reach the target round-trip count, fail to open the device, or encounter an error during measurement are marked as skipped in their entirety and excluded from report-fingerprint comparison.

## Command-line Arguments

Runtime arguments follow `--`:

- Positional arguments `pkt`, `tun`, `all`: select a suite; default is `all`.
- `--json`: print a JSON report to stdout for the multi-host collection script to parse.
- `--real-tun`: append real-device scenarios that require elevated privileges.
- `--sec <seconds>`: target window for a single sample, range `0.001` to `1.0`, default `0.05`.
- `--filter <substring>`: keep only rows whose scenario name or implementation name contains the given substring.
- `--bench`: a flag Cargo passes to `harness = false` targets; the program ignores it.

`--features cmp` is a Cargo compile-time feature, not a runtime argument; it compiles the `tun-rs` baseline implementation into the binary.

Unknown arguments are printed to stderr and then ignored, so wrapper scripts can append their own arguments without aborting long-running collection runs.

## JSON Report

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU model"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

Numeric fields are illustrative placeholders only, not actual measurements.

Field descriptions:

- `parity`: covers only non-skipped rows as `scenario/impl:output-fingerprint`, sorted and then hashed. Independent of timing, so different hosts or builds produce the same value as long as outputs match.
- `meta`: operating system, architecture, available parallelism, and best-effort CPU model.
- `unit`: the number of executions per timed unit, e.g. one packet, one batch, or one segmentation.
- `iter`: the number of units in one sample.
- `skip`: if non-empty, the row was not measured; all other numeric fields are zero.

Skipped rows are excluded from the report fingerprint: a single permission failure or busy device does not imply uncertain output. The collection script separately compares which scenarios were skipped and why.

## Multi-host Collection

`bench/bench.js` iterates through the host list in `~/.config/action/bench.js`, compiling and collecting results natively on each host one by one, writes raw reports to `bench/data/<host>.json`, validates cross-host fingerprints, uploads charts, and renders summaries and details in each benchmarked crate's `i18n/zh/bench.md` and `bench/detail.md`: `itun`, `itun_pkt`, `itun_mux`, `itun_bench`, and `itun_linux`, `itun_mac`, `itun_win` corresponding to the real NIC lines.

```sh
./itun_bench/bench/bench.js                 # all hosts in the manifest
./itun_bench/bench/bench.js --local         # local host only
./itun_bench/bench/bench.js --host n1,winyx # specific hosts
./itun_bench/bench/bench.js --real-tun      # append real-device rows and use --features cmp
./itun_bench/bench/bench.js --render        # no collection; re-render from cache
./itun_bench/bench/bench.js --offline       # keep existing SVG links; do not upload
./itun_bench/bench/bench.js --timeout 1800  # per-host wall-clock cap, default 1800 s
```

Collection writes through a staging directory, so if a host fails or times out the last good result is retained and no partially written file leaks into the current run.

- Failed hosts are excluded from the current merge; the remaining hosts continue validation and rendering. The entire run is aborted only if not a single host remains.
- Compares the skip set, report fingerprints, fingerprints of shared rows between the loopback family and the real-device family, and intra-row fingerprints within real-device rows.
- `--render --offline` reads the cache and regenerates tables and charts without collecting.

## Real Devices and Baselines

Real-device scenarios require permission to open `/dev/net/tun` (Linux), `utun` (macOS), or Wintun (Windows), and will modify the host's address and routing tables. Running on a dedicated host or in an isolated namespace is recommended.

- Linux typically requires `CAP_NET_ADMIN`; macOS requires root; Windows requires administrator privileges.
- Unauthorized hosts cause real-device rows to be marked as skipped rather than aborting the entire collection run.
- Both Windows implementations resolve `wintun.dll` on their own; when a non-default location is needed, set `ITUN_WINTUN_DLL`—the collection script passes it to the remote runtime.

The `tun-rs` baseline exists only when the `cmp` feature is enabled. It uses the same IPv6 addresses, MTU, and UDP loopback traffic; its measurement semantics match the `itun` rows, so rows on the same host are directly comparable.

See the "Performance Benchmark" section at the top for an overview of this suite; full scenario and real NIC details are in "Performance Benchmark Details" at the end. The corresponding section in each crate is generated from the same round of data.

## Tests

The arithmetic most prone to silent errors in the report is covered by `tests/`: P50/P99 interpolation, rate conversion, and exclusion of skipped rows from the report fingerprint. Run with the `test-util` feature enabled:

```sh
cargo test -p itun_bench --features test-util
```

## Performance Benchmark Details

${ ./bench/detail.md }

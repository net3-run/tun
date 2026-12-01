# itun_win

Windows Wintun shared-memory ring and IP Helper control backend.

Dynamically loads `wintun.dll`, hooks read events into `hio`'s IOCP wait-packet mechanism, and performs a necessary copy between the shared ring and pool packets.

The control plane invokes IP Helper by interface LUID, configures MTU, disables duplicate address detection, and manages IPv6 addresses and routes.

For end-to-end throughput, latency, and comparison with competitors, see [itun performance benchmarks](https://atomgit.com/net3/tun/blob/main/itun/i18n/zh/README.md#性能评测).

## Core Capabilities

### Dynamic Wintun Binding

`Wintun` loads the library and resolves all entry points on first use; the hot path only invokes function pointers.

Default load order:

1. The path specified by the environment variable `ITUN_WINTUN_DLL`.
2. `wintun.dll` in the same directory as the executable.
3. The system default search order.

The first two steps are executed first to prevent malicious `PATH` entries from hijacking the DLL via a bare filename; when fully avoiding the default search is required, deployment should set the environment variable or place the DLL alongside the executable.

If an adapter with the same name already exists, open it directly; otherwise, create one. The adapter GUID is derived from the name, so identity remains stable across reboots.

Wintun has only one pair of shared rings per adapter, so regardless of the `queue_cnt` configuration, only one queue is opened; multi-core scaling is achieved by the upper layer fanning out via flow hashing. An adapter allows only one session; opening the same-named adapter from another process returns `AlreadyExists`.

### Receive Path

`WinTunQueue` pulls packets from the receive ring, parses and filters IPv6, copies them into pool packets, then immediately releases the ring slot.

When the ring is empty, the session's read-wait event is handed off to `hio`'s IOCP wait-packet bridge, avoiding the need for a polling thread. The synchronous event does not report hangup or error, so the wait has a 1-second timeout; the next receive will convert a disappeared adapter into `ERROR_HANDLE_EOF` rather than hanging indefinitely.

A single receive handles at most 64 rounds, preventing a filtering storm from occupying an entire core; waiting occurs only when no packet has been obtained in the current round—if a packet was obtained, it is returned to the caller immediately.

### Transmit Path

Wintun does not support segmentation or checksum offload, so before transmission, `wire_ready` splits GSO super-packets into regular segments and completes the checksums.

Then, for each packet, reserve a transmit-ring slot, copy the payload, and commit:

- When the ring is full, yield execution a few times to give the adapter thread time to drain.
- If still full, retain the remaining packets for the next round and return the number of packets sent.
- Empty-payload packets are considered consumed outright.

On failure, already-committed leading packets remain outside the batch; the caller discards those entries to avoid duplicates from retry.

### Control Plane

`WinTunCtl` addresses by interface LUID, so renaming an adapter does not redirect commands to a different interface.

On open, the interface row is set to:

- `DadTransmits = 0`, so newly added addresses do not wait for duplicate address detection.
- Routing advertisements and managed/stateful configuration are disabled to prevent the system from injecting addresses that the tunnel will later remove.
- `NlMtu` uses the configured value.

Address and route snapshots are seeded from the kernel on open, so reopening the device remains idempotent:

- When adding an address that already exists but with a different prefix, the existing entry is read and updated to the new prefix.
- Deleting a non-existent address is treated as success.
- Routes are addressed by interface, destination prefix, and next hop; only `MIB_IPPROTO_NETMGMT` on-link entries are installed and removed.
- Route deletion only issues destination prefixes recorded in the snapshot, avoiding accidental removal of entries created by other processes after `open`.
- Entries automatically created by the system for interface addresses are neither modified nor deleted.
- Windows forwarding entries have no preferred-source field; `pref_src` only participates in cache diffing, and metric is written back to the requested value on conflicting entries.

## Usage

Open from the default search order:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Specify a DLL path:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Returns LibLoad if the path does not exist or the library cannot be loaded.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Receive and transmit are consistent with other backends:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Permissions and Deployment

Creating or opening a Wintun adapter, configuring the interface, and IP Helper address/route management all require administrator privileges.

`wintun.dll` must be deployed alongside the program; a failed load returns `Error::LibLoad`, and a missing entry point returns `Error::Symbol`. Insufficient permissions map the Win32 status to `TunError::PermissionDenied`.

The crate does not self-elevate or uninstall the driver package: the Wintun driver is a machine-level shared resource managed by the deployer.

## API

### `itun_win::open`

Loads Wintun from the default search order, opens or creates the adapter, starts a session, and returns `(WinTunCtl, Vec<WinTunQueue>)`. Returns an error when the configuration is invalid, the geometry does not fit a pool block, the library fails to load, or a Win32 call fails.

### `itun_win::open_with_dll`

Same as `open`, but loads the DLL from an explicit path; returns `LibLoad` if the path is unavailable.

### `DLL_ENV`

The environment variable name that overrides the DLL path, with value `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implements `TunQueue<Batch = PktBatch>`, with `queue_idx` always 0. Receive copies into pool packets; transmit splits packets and writes to the shared ring.

### `WinTunCtl`

Implement `TunCtl`, providing `name`, `if_idx`, `mtu`, `set_mtu`, address and route add/delete, and read-back. The MTU must not exceed the value set at open time; deleting a non-existent address or route is treated as success.

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): queue, control plane, and address types.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsing, and `wire_ready` segmentation.
- [hio](https://atomgit.com/net3/hio): IOCP wait-packet bridge provided by the `watch` feature.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun loading and IP Helper invocations.

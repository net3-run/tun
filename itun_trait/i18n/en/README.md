# itun_trait

The data-plane and control-plane contract layer for IPv6-only virtual NICs.

Platform backends, packet-processing engines, and upper-layer virtual networks depend only on the types and traits defined here, so each layer needs to be implemented just once, without knowing whether the underlying device is Linux TUN, macOS `utun`, Wintun, or an in-memory emulated device.

This crate owns no devices, buffers, or runtime, nor does it prescribe how virtual networks address their peers.

All async methods return bare `impl Future` with explicit `use<..>` capture lists, with no `dyn`, boxed futures, or `Send` bounds: the runtime gives each thread a dedicated core, and futures can hold `!Send` borrows for their entire lifetime.

## Core capabilities

### Zero-copy packets and batches

`TunPkt` reserves writable space both before and after the payload: encapsulation headers, AEAD nonces, and authentication tags are all read and written in place, without moving the payload bytes.

`TunBatch` carries packets in arrival order and reuses its underlying vector; the transmit path calls `alloc_one` directly to allocate from the batch's pool, without touching the pool itself.

### Async queues

`TunQueue` provides batch transmission and reception. Reception appends to the caller-supplied batch and returns the number of packets added by that call; `Ok(0)` means no packets are currently available. Cancelling a receive future must leave the batch unchanged, because the runtime races it against the shutdown signal.

Transmission returns the number of leading entries actually consumed by the device, leaving the remaining entries for the next round. A backend may coalesce packets from the same flow, so this count may be smaller than the number of packets passed in. A failed transmission may already have consumed part of the batch; the caller must discard the entire batch and must not retry, to avoid sending duplicates.

### Control plane

`TunCtl` is a synchronous handle on the device core, `CtlSink` is an asynchronous submission endpoint that can be held on any core, and `CtlCmd` is the command set shared by both: adding and deleting addresses, adding and deleting routes, full-table reconciliation, and MTU adjustment.

- Only one prefix is retained per address; deletion applies by address identity, and an entry that no longer exists is treated as successfully deleted.
- Only one route is retained per managed destination prefix; deletion applies by identity, and a route that no longer exists is likewise treated as successfully deleted.
- Rows created by the system itself are not removed by snapshot-derived deletions; ordinary additions and deletions do not rewrite system rows either.
- `sync_addr_li` and `sync_route_li` perform machine-wide reconciliation: they compare by address or destination prefix and submit only the differences. When the same address appears repeatedly, the last spelling wins; changing the prefix is one deletion plus one addition.
- Both sides of a route comparison pass through `norm_route`. The default implementation masks the destination prefix to its network address and folds an unspecified preferred source into `None`; Linux additionally folds metric `0` into the kernel's default priority of `1024`, so `metric: 0` on Linux means the default priority, not a wildcard. Implementations must be idempotent and must make `add_route`, `del_route`, and `route_li` use the same normalized form.

### Control-Plane Snapshot

`CtlCache` caches the addresses and routes installed on a device so that `TunCtl::addr_li` and `TunCtl::route_li` do not need to read the kernel on every call.

It only maintains the snapshot and identity rules; system calls, errno idempotency, and per-platform normalized forms are delegated to the back end:

- An address retains only one prefix; deletion takes effect by address identity, clearing all prefix forms of that address.
- By default, only one route is kept per destination prefix; on Linux, managed routes are distinguished by destination prefix plus metric, while macOS, Windows, and emulated devices deduplicate by destination prefix.
- When overwriting with the kernel's full table, only exact duplicates are removed, so multiple routes to the same destination with different metrics in the kernel remain visible until the back end deletes the stale entries.
- After an address is removed, routes pinned to it only have their preferred source cleared; the route entries themselves are retained.

### Virtual network lifecycle

`Vnet` defines four stages: attachment, packet reception, transmit polling, and detachment. Control handles are passed in per call rather than stored in the network, so the network cannot retain a handle beyond the device's lifetime.

The headroom, tailroom, and MTU declared by `VnetSpec` must not exceed the values configured in `TunCfg`. The device determines the geometry of receive buffers; `run_pinned` rejects broader declarations before opening the device, while `serve_local` has no `TunCfg` to compare against, leaving that responsibility to the caller.

### Packet descriptors and address types

`PktMeta` is guaranteed to be no larger than 16 bytes and carries the flow hash, `NetId`, GSO segment size, and checksum position and state. GSO packets have three states: no offload with a complete checksum, no offload with a checksum still to be filled in, and segmentation offload. With offload enabled, the checksum slot is derived from the offload type, and `needs_csum` is no longer authoritative.

`Ipv6Cidr` preserves the host bits supplied at construction, because address declarations must be passed verbatim to the kernel; only `network` and `Ipv6Route::masked` treat the masked network as the identity. `is_claimable` checks only the address, rejecting link-local, multicast, loopback, and unspecified addresses; the caller determines prefix-length validity, and backends uniformly return `NotSupported` for these declarations.

`Ipv6Route`'s `pref_src` takes effect on Linux and macOS; Windows forwarding rows have no such field, so it participates only in cache diffing. `metric` takes effect on Linux and Windows; macOS route messages have no such field, so it likewise participates only in cache diffing.

The defaults in `TunCfg` can directly open a single-queue IPv6 NIC: MTU 1500, 128 bytes of headroom, 32 bytes of tailroom, filtering of link-local and multicast noise, and `vnet_hdr` enabled. Names are limited to at most 15 bytes of letters, digits, `_`, `-`, and `.`, and must not end in a dot or space.

## Minimal implementation

Implement a network that merely clears the receive batch and declares an address on attachment:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Write the virtual IPv6 address on attachment; failure terminates this run.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batches are reused, so the network must copy packets out itself if it wants to retain them.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Return 0 when there are no pending outbound packets; the transmit path waits for the next device event before polling again.
    Ok(0)
  }
}
```

## Interfaces

### `Vnet`

The sole entry point for the network lifecycle. `on_attach` and `on_detach` succeed by default; `on_tun_rx` and `poll_tun_tx` must be implemented. The runtime polls packet reception and `poll_tun_tx` concurrently and drops the transmit future if reception completes first. The network may therefore place packets into a batch in advance, but every packet already placed in the batch must be individually transmittable.

### `VnetSpec`

Declares the headroom, tailroom, and maximum packet length required by the network. The defaults match `TunCfg`.

### `TunQueue`

The device queue. `recv_batch` may be cancelled only while waiting for packets; `send_batch` is not guaranteed to be cancellation-safe and is dropped only when the device is torn down.

### `TunCtl`

The synchronous control handle. `apply_cmd` dispatches a `CtlCmd` to the corresponding method; `sync_addr_li` and `sync_route_li` provide minimal-diff reconciliation; and `norm_route` defines the form in which the device stores routes.

### `CtlSink`

The asynchronous control submission endpoint. `submit` submits one command and completes after the device has applied it; the remaining methods are convenience wrappers around the same-named `TunCtl` operations. Full-table synchronization likewise reconciles the entire device, so when multiple networks share one device, entries should be added and deleted individually.

### `CtlCache`

Shared address and route snapshots for the backend. `addr_li` / `route_li` return sorted, deduplicated read-only lists; `replace_addr_li` / `replace_route_li` overwrite the entire table at the kernel level; `record_addr` / `forget_addr` maintain one prefix per address identity, `addr` returns the first shape of that address, and `contains_addr` checks whether an exact shape exists; `record_route` / `forget_route` maintain one route per destination prefix, while `record_route_at` / `forget_route_at` let Linux maintain entries by destination prefix plus metric; `route_other_metric` looks up stale entries with the same destination but a different metric; `clear_pref_src` clears the preferred source of pinned routes after an address is removed. System calls and errno handling are outside the scope of this type.

### `CtlCmd`

The control command enum: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

The interface for in-place head and tail editing of a single packet. Every operation either succeeds or leaves the packet unchanged: insufficient reserved space returns `false` or `None`, and the payload is never truncated.

### `TunBatch`

An ordered batch container: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` removes the leading packets already accepted by the device.

### `TunCfg`

Device configuration. `validate` checks the minimum MTU, a nonzero queue count, and interface-name validity before opening; the platform may still reject values accepted by this type, with the specific backend reporting the failure.

### `Ipv6Cidr`

An address plus a prefix length. Supports `FromStr`: a bare address parses as `/128`, and `addr/prefix` parses as the corresponding prefix; a prefix greater than 128 returns `InvalidCidr`. `is_claimable` determines whether the address can be declared.

### `Ipv6Route`

A destination prefix, preferred source, and metric. `masked` masks the destination to its network address and folds an unspecified preferred source into `None`.

### `NetId`

A virtual network identifier carried with each packet into `PktMeta`, allowing a demultiplexer to distinguish networks without parsing the payload again.

### `TunError`

The unified contract error. Backends map operating-system failures to semantic variants such as `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, and `Closed`; errors that cannot be classified remain `Io`.

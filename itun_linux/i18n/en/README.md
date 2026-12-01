# itun_linux

Linux-native multi-queue and offload-accelerated TUN backend.

Binds a dedicated queue descriptor per core via `IFF_MULTI_QUEUE`, reads and writes the virtio offload header in place within the packet header's reserved area via `IFF_VNET_HDR`, and manages IPv6 addresses and routes through native `AF_NETLINK`.

Suited for building per-core exclusive queues on Linux, overlay networks, or forwarding programs that require GSO/GRO offload and low system-call overhead.

See [itun Performance Evaluation](https://atomgit.com/net3/tun/blob/main/itun/i18n/zh/README.md#性能评测) for end-to-end throughput, latency, and comparisons with competing products.

## Core Capabilities

### Device and Queues

`LinuxTun::open` creates a TUN interface and returns a control handle along with the configured number of queues. The first queue creates the interface and the kernel assigns its name; the remaining queues attach to the same interface. The queue count is capped at 256.

When `vnet_hdr` is enabled, each queue reads and writes a 10-byte `virtio_net_hdr` in the packet header's reserved area. The header reservation must be at least 10 bytes.

Offload capabilities are negotiated when the device is opened:

- Requests `TUN_F_CSUM`, `TUN_F_TSO6`, and `TUN_F_USO6`.
- When an older kernel rejects `TUN_F_USO6`, it falls back to TCP offload only; the device still opens normally. `LinuxTunCtl::udp_gso` reports whether UDP segmentation offload is available.
- When `vnet_hdr` is disabled, the device-level offload mask is zeroed to prevent a persistent interface from inheriting the previous process's configuration.

On open, `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` is used to cap the device's aggregation limit to "pool block − header reservation − tail reservation", preventing an aggregation read near 64 KiB from having no carrier. If an older kernel does not accept this attribute, it is skipped, losing only one aggregation near the limit without affecting the open.

### Packet Reception

Queue descriptors are opened with `O_NONBLOCK`. Each receive attempt performs one non-blocking read; an empty queue hands the descriptor to `hio`'s `wait_raw_fd` and reads again upon readiness, avoiding busy-spin polling.

When `vnet_hdr` is enabled, a two-segment `readv` is used: the first segment reads directly into the packet header's reserved area, and the second segment appends to a reusable 64 KiB overflow buffer. GSO super-packets exceeding the first iovec are copied once into a pool block large enough to hold them, then submitted normally.

After receiving a packet:

- Decode the virtio header and strip the 10-byte framing; unparseable frames are discarded immediately.
- Packets with GSO descriptors are split into regular segments according to queue geometry; if splitting fails, already-appended segments are rolled back.
- Packets with `needs_csum` have their checksums completed in place and the flag is cleared.
- Filter by destination address for link-local/multicast, then compute the flow hash.

Queues that just received packets perform a few immediate retries before suspending to wait, reducing one scheduling round-trip per batch; idle queues suspend after the first empty read.

Without the `hio` runtime, queues return `NotSupported` instead of panicking.

### Packet Transmission

When `vnet_hdr` is not enabled, `wire_ready` first rewrites GSO and pending-checksum packets into plain packets ready for the wire.

When `vnet_hdr` is enabled:

- Invalid descriptors that the kernel would reject are removed first, preventing a single packet from failing the entire write round.
- When a batch contains at least two packets, same-flow coalescing is performed: small segments are merged into super-packets for the kernel to segment in one pass.
- UDP coalescing is enabled only after `TUN_F_USO6` negotiation succeeds.
- Each packet uses a resident 10-byte scratch header for `writev`, leaving the original packet unmodified.

On `EAGAIN` during send, the queue suspends waiting for write readiness. A short write indicates some bytes have already been transmitted; the packet is discarded along with the error and not retried.

### Control Plane

`LinuxTunCtl` adds and removes IPv6 addresses and static routes through native `AF_NETLINK` without invoking `ip` or `ifconfig`.

- When injecting an address, `IFA_F_NODAD` is set to skip the duplicate address detection delay.
- Address and route snapshots are refreshed when the device is opened, when the interface is brought up or down, and when prefix conflicts occur; ordinary additions are recorded upon kernel confirmation, and the route snapshot is re-read after an address is deleted because the kernel also clears the preferred source of pinned routes.
- Each address retains only one prefix; adding a different prefix for the same address deletes first, then adds. The deletion clears the preferred source on pinned routes.
- Metric `0` is normalized to the kernel's default priority of `1024`.
- Only routes recorded in the snapshot are removed; same-destination routes established by the system or other processes are not accidentally deleted.
- When offload is disabled, the device mask is zeroed.

## Usage

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Addresses and routes take effect only when the interface is in the up state.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // The kernel did not negotiate UDP segmentation offload; the send side will not coalesce UDP datagrams.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Each queue should be bound to its own core; this only demonstrates a single-queue receive call.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Control-plane address and route add/remove:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // The preferred source must be an address already declared on this interface.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Permissions

Opening `/dev/net/tun`, `TUNSETIFF`, modifying interface MTU and flags, and adding or removing addresses and routes via netlink all require `CAP_NET_ADMIN`; typically run as root.

When permissions are insufficient, the OS error is mapped to `TunError::PermissionDenied`. The crate does not escalate privileges on its own; when privilege escalation or service-ization is needed, the `itun` `hot` feature can be used alongside [elev](https://crates.io/crates/elev).

## Interface

### `LinuxTun::open`

Creates the device and returns `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Returns an error on invalid configuration, queue count exceeding 256, header reservation too small for the virtio header, geometry exceeding the pool block, or OS call failure.

### `LinuxTunQueue`

Implements `TunQueue<Batch = PktBatch>`, providing `queue_idx`, `recv_batch`, and `send_batch`. Each queue should be bound to its own core.

### `LinuxTunCtl::set_up`

Uses `SIOCGIFFLAGS` / `SIOCSIFFLAGS` to toggle only `IFF_UP`, preserving other flags, and refreshes the address and route snapshots.

### `LinuxTunCtl::udp_gso`

Reports whether the device accepts `TUN_F_USO6`. UDP segmentation is coalesced on the send side only when this is true.

### `TunCtl` Implementation of `LinuxTunCtl`

It provides `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, and `norm_route`. The MTU cannot exceed the value set when the device was opened; address and route deletions are matched by device identity, and deleting an item that no longer exists is treated as success.

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): queue, control-plane, and address types.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsing, checksum, and GRO/GSO.
- [hio](https://atomgit.com/net3/hio): file descriptor readiness waiting provided by the `watch` feature.
- [libc](https://crates.io/crates/libc): TUN ioctl and netlink system calls.

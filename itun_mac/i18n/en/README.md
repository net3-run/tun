# itun_mac

macOS `utun` batch vector I/O and native BSD control backend.

Shuttles up to 64 packets in a single system call via XNU's `recvmsg_x` / `sendmsg_x`, splitting the 4-byte protocol-family header and the IPv6 payload into two `iovec` segments; the receive path neither moves nor zeroes the payload.

The control plane uses BSD `ioctl` and `PF_ROUTE` route messages directly, without spawning `ifconfig` or `route` processes.

For end-to-end throughput, latency, and competitive comparisons, see [itun's performance benchmarks](https://atomgit.com/net3/tun/blob/main/itun/i18n/zh/README.md#性能评测).

## Core capabilities

### Batch I/O

A single `utun` control socket is a single queue, regardless of the configured queue count; for multi-core, the upper layer fans out on that one queue via flow-hash.

`MacTunQueue` probes the private symbols `recvmsg_x` and `sendmsg_x` at open time:

- When the symbols are available, one call moves up to 64 packets.
- When the sandbox hides the symbols, it automatically falls back to one `recvmsg` / `sendmsg` per packet.

Receive slots pre-allocate pool packets; the second iovec points directly at the packet payload, and the first at a 4-byte protocol-family scratch area. After the kernel writes, only the actual length is committed—no copy, no zero-fill.

On send, each slot restores the IPv6 family tag, then transmits via two iovec segments; a receive round overwrites these scratch slots, so every send rewrites them.

An empty queue suspends on `hio`'s kqueue readiness wait; a queue that just received packets does a few immediate retries before suspending. Without the `hio` runtime, `NotSupported` is returned.

The frame length a receive slot can hold is determined by the pool block size minus head and tail room, so `mtu_bound` may be smaller than the block size; frames exceeding the bound are not accepted.

### Control plane

`MacTunCtl` manages interface up/down, MTU, IPv6 addresses, and routes:

- Interface flags and MTU go through `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Addresses go through `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, with `IN6_IFF_NODAD` on add.
- Routes go through `RTM_ADD` / `RTM_DELETE` on a `PF_ROUTE` socket.

Changing an address prefix removes the old form first, then adds the new one, because Darwin accepts a second alias but retains the old mask. Deleting an address does not rewrite kernel route entries; it only clears the pinned preferred source from the snapshot: the kernel retains the entry and lets the system select a different source, whereas rewriting it could inadvertently delete the route.

When changing an address prefix, the route pinning it is captured first and re-installed after the address is put back:

- Deletion fails: the snapshot is downgraded to a sourceless form.
- Deletion succeeds but re-adding with source fails: a best-effort sourceless route is re-added to avoid a destination black hole; the entry is removed from the snapshot only if this fallback also fails.

The route snapshot keeps at most one entry per destination prefix, because the route socket matches on destination plus mask. An `EEXIST` on add means some route already owns that prefix, but it is not guaranteed to be one installed by this handle, so it is not recorded in the snapshot; deletion only issues destinations recorded in the snapshot to avoid accidentally removing the host's own routes.

## Usage

Since `utun` unit names are kernel-assigned, open the queue first to get the name, then hand the name, MTU, and the queue's upper bound to the control plane:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // The control plane applies MTU first and brings the interface up.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Packet send/receive is the same as with other backends:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Permissions

Creating a `utun` control socket, modifying interface flags and MTU, and adding or removing addresses and routes all require root privileges.

Insufficient permissions map to `TunError::PermissionDenied`. The crate does not escalate on its own; when running as a system service or requiring privilege escalation, pair it with [elev](https://crates.io/crates/elev) via `itun`'s `hot` feature.

## Interface

### `MacTunQueue::open`

Opens a `utun` queue per `TunCfg`. An empty name or `utun` lets the kernel assign the unit; `utun<N>` requests a specific unit. Errors are returned for invalid config, receive geometry that does not fit a pool block, or socket setup failure; buffer tuning failures do not affect the open.

### `MacTunQueue::name`

Returns the kernel-assigned interface name.

### `MacTunQueue::mtu_bound`

Returns the maximum MTU that the current pool block and reserved room allow for reception. The control plane uses it to reject MTUs that would be truncated on receive.

### `MacTunCtl::open`

Opens the control plane, applies MTU, and brings the interface up. `max_mtu` is typically `queue.mtu_bound()`; an MTU below the IPv6 minimum returns `InvalidMtu`, and one above the bound returns `NoSpace`.

### `MacTunCtl`'s `TunCtl` implementation

Provides `name`, `if_idx`, `mtu`, `set_mtu`, address and route add/remove, and readback. Address and route removal are both idempotent; routes match on destination.

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): queue, control-plane, and address types.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsing, checksums, and fragmentation.
- [hio](https://atomgit.com/net3/hio): kqueue readiness wait provided by the `watch` feature.
- [libc](https://crates.io/crates/libc): Darwin control sockets, ioctls, and route messages.

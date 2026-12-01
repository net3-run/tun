# itun_mock

Privilege-free bidirectional virtual NIC emulator.

Couples two virtual links in memory; runs the full packet-reception, filtering, distribution, back-pressure, and control-plane flow without elevated privileges, kernel drivers, or real hardware.

Suitable for unit tests, examples, and benchmark suites; also runs under Miri.

## Core Capabilities

### Paired Endpoints

`MockTunPair::new` constructs both endpoints from a `TunCfg`. Each endpoint has its own control plane and `queue_cnt` queues; when the name is empty the two endpoints are named `mock0` and `mock1` respectively, while a configured name is shared by both because they describe the same virtual link.

Queues are built on `Rc<RefCell<..>>`; the whole object is `!Send`, consistent with the single-threaded runtime it replaces, and must stay on the thread that created it.

### Data Plane

Packets sent to one endpoint first pass through that endpoint's own noise and MTU filters, then are hashed on the IPv6 5-tuple and delivered to one queue on the far side, mimicking RSS behaviour of a real multi-queue NIC.

Pool blocks are transferred directly between the two endpoints; a round trip moves only one pointer with no payload-copy; when the last holder of a block drops it, the block returns to its originating pool.

Each queue holds at most `QUEUE_CAP` (64) packets:

- `send_batch` accepts only the in-order routed prefix that fits; if the first packet already overflows the queue it returns 0, leaving the rest in the batch.
- `recv_batch` suspends on an empty queue until the peer writes and wakes it, making it useful for verifying back-pressure and cancellation safety.

Both send and receive sides apply noise and over-MTU filtering; real back-ends filter only on the receive side, so the mock is stricter.

Reception reuses the sender's `PktMeta` directly, including `net_id` and GSO descriptors; it does not simulate a real device rebuilding descriptors. Tests that depend on cross-device metadata hold only against the mock.

The queue count on each side equals `queue_cnt` exactly, so multi-queue distribution cases represent Linux only; the real back-ends on macOS and Windows open a single queue.

### Control Plane

`MockTunCtl` maintains MTU, virtual IPv6 addresses, and the routing table in memory; dynamic control effects can be verified by real-time read-back. Semantics align with real back-ends:

- One address per prefix, one route per destination prefix; deletion is by identity.
- Link-local, multicast, loopback, and unspecified addresses return `NotSupported`.
- Removing an address clears the pinned preferred source of routes that pin it.
- `add_route` replaces a row only when the metric differs, consistent with Linux and Windows; macOS keeps the old row, so changing a metric requires one deletion and one addition via `sync_route_li`.
- `del_route` deletes by destination prefix, consistent with macOS and Windows; Linux deletes by destination plus metric and removes only snapshot rows.
- Changing a prefix does not clear the preferred source, consistent with macOS and Windows; Linux does clear it.
- `norm_route` folds metric `0` to `1024` per Linux convention.

The stub adopts Linux's metric folding rules, keeping the same declaration relatively consistent across the three backends; `del_addr` clears the pinned route's preferred source, consistent with Linux and macOS. When strict Linux route-deletion semantics are needed, use the device stub in the mux test.

On open, the 10-byte `vnet_hdr` header reservation and the 256-queue upper limit are validated, matching Linux. `set_mtu` rejects values below the IPv6 minimum or above the MTU at open time: the receive window is fixed at open, just as on a real device, and can only be widened by reopening.

## Usage

The flow below mirrors `examples/pair_echo.rs`: add an address on one end, send an IPv6/UDP packet from the other, then receive on the far side and read back the control plane.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Construct an IPv6/UDP packet; the mock device filters and distributes on the IPv6 header only.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // The far side hashes on the IPv6 5-tuple; with a single queue the packet always lands on that queue.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Sent {sent} packets, received {got} packets, first payload {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, addrs={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interface

### `MockTunPair::new`

Constructs both endpoints from the given configuration. Returns an error if the config is invalid, the receive geometry does not fit a pool block, the `vnet_hdr` header reservation is less than 10 bytes, or the queue count is 0 or exceeds 256; no half-built object is left behind.

### `MockSide`

Two public fields per endpoint: `ctl` is the control plane, `queue_li` is the queue list ordered by `queue_idx`.

### `MockTunQueue::rx_len`

Returns the number of packets currently pending in this queue. Tests can confirm the queue is non-empty before suspending on `recv_batch`.

### `QUEUE_CAP`

Capacity of a single receive queue, fixed at 64.

### `MockTunCtl`

Implements `TunCtl`, providing `name`, `if_idx`, `mtu`, `set_mtu`, address and route add/remove/read-back, and `norm_route`. All add/remove operations are idempotent; `sync_addr_li` and `sync_route_li` converge without special-casing.

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): device, queue, control-plane, and virtual-network contracts.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool blocks, IPv6 parsing, and noise filtering.
- [hio](https://atomgit.com/net3/hio): single-threaded wake primitives provided by the `sync` feature.

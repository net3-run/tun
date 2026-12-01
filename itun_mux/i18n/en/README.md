# itun_mux

Let multiple independent virtual networks share the same TUN device.

The control plane first proves that each network's address and route prefixes are mutually non-overlapping, then compresses every change into a minimal delta; the data plane dispatches by longest-prefix match on the destination address and pins validated flows to their respective network via a bounded flow cache.

Useful when running multiple overlay networks on the same host while all traffic shares a single virtual NIC and a set of CPU-pinned I/O loops.

## Performance Evaluation

${ ./bench.md }

## Core Capabilities

### Mutually Exclusive Claims

`MuxClaim` describes the local addresses, routes, and MTU a network wants to claim. Both lists are treated as sets: sorted and deduplicated before comparison, so the order supplied by the caller does not affect the delta.

Within a single claim, only the widest prefix is kept for a given address and only the lowest metric for a given destination prefix; this matches the entries the kernel ultimately retains.

`ClaimTable::upsert` performs all validations first, then commits atomically:

- An address must be claimable; link-local, multicast, loopback, and unspecified addresses return `NotSupported`.
- A route's preferred source must belong to this network's addresses, otherwise `Conflict` is returned. The kernel unsets a route's preferred source when the address disappears; if another network removes that address, this claim becomes permanently ahead of the device, and no subsequent delta can repair it.
- A new claim must not overlap with any other network's addresses or route prefixes, otherwise `Conflict` is returned; a rejected claim is never partially applied.

Changing an address's prefix rewrites the pinned routes together, restoring the preferred source once the address is re-registered; when an address is permanently removed, routes in that network that pinned it have their preferred source cleared.

### Minimal Deltas and Failure Recovery

`MuxDelta` carries only genuinely changed entries: added/removed addresses, added/removed routes, a new minimum MTU, or a "last MTU-declaring network has left" marker.

`ClaimTable::sync_ctl` replays the delta onto the synchronous device handle; the third parameter is the MTU at device-open time, used to restore it when the last MTU-declaring network leaves.

- Before replay, it verifies the delta still matches the current table, including shared MTU. If a newer claim has produced a delta in the meantime, the stale delta returns `Superseded` and does not push the device back to an old state.
- Addresses and routes are applied first; MTU is issued last. If the device rejects an MTU, it does not block the address and route operations within the same delta.
- Deletions precede additions so no address briefly appears twice; entries already matching on the device are skipped, making replay of the same delta idempotent.
- Removing an address clears the preferred source of pinned routes, so the route snapshot is read after the address phase, allowing subsequent additions to rewrite that row.

Any step failure marks the table for repair. The next claim change re-reports all current entries and back-fills deletions the failed delta never completed; otherwise addresses or routes of a removed network would remain on the device permanently.

`ClaimTable::submit` submits asynchronously via `CtlSink`, reusing the same freshness checks and failure bookkeeping. `MuxDelta::submit` is a bare submission entry point for when no table is available: it cannot compare device snapshots or verify that the delta is still current, so it is only suitable where a `ClaimTable` is not reachable.

### Lock-free Dispatch

`MuxRouter` builds hash buckets by prefix length and queries from longest to shortest; if a flow's source address is not within the destination prefix, it must still belong to the matched network.

Neither the RX nor TX path takes a lock, touches an atomic, performs per-packet heap allocation, or goes through an intermediate staging batch:

- `dispatch_rx` selects the network by destination address, validates source ownership, writes `PktMeta::net_id`, then hands packets to the callback in original order.
- `collect_tx` only validates that the destination address belongs to the sending network. Overlay networks are same-process code holding the device handle; source-address spoofing is not a boundary this layer enforces. Checking destination only also allows a network to legitimately use link-local source addresses.

`FlowCache` keys on the address pair of `itun_pkt::FlowKey`, selects sets via `addr_hash`, and employs a 4-way set-associative design with a fixed upper bound of `FLOW_CACHE_LIMIT` (4096 entries). Entries expire after `FLOW_TTL_SEC` (180 seconds) of inactivity. The type is defined in `itun_pkt`; `itun_mux` no longer exports a type of the same name. A full table flush is completed in constant time via a generation counter, without touching the heap.

Hot updates that do not change the prefix list (e.g., MTU-only adjustments) preserve the flow cache; any prefix change clears the cache, because a cached network may no longer own the destination address that pinned it.

### Facade

`Mux` holds both `ClaimTable` and `MuxRouter`. A single claim change updates the control table, route prefixes, and delta together, preventing the mistake of updating only the table and forgetting the router, which would keep sending traffic to a removed network.

The two objects also remain usable independently: when driving the control and data planes from different cores, simply compose `ClaimTable` and `MuxRouter` directly.

## Usage

The flow below mirrors `examples/claim_router.rs`: declare two non-overlapping prefixes, verify that a conflicting claim is rejected, then dispatch packets to the correct network by destination prefix.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Build an IPv6/UDP packet; dispatch only reads addresses and does not verify transport-layer checksums.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} addr +{} routes; net_b +{} addr +{} routes; effective MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // An address or route can belong to only one network; overlapping claims are rejected before they land.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {net:?}, payload {} bytes", pkt.payload().len());
  });
  Ok(())
}
```

When applying a delta to the device, use the synchronous handle:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // The third parameter is the MTU at device-open time; used to restore when the last MTU-declaring network leaves.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## API

### `ClaimTable::upsert`

Replace a network's full claim and return the minimal delta. On validation failure, neither the table nor the device is modified.

### `ClaimTable::add_addr` / `del_addr`

Add or remove a single address on an existing claim and return the delta. If the address is already in the claim or no longer exists, an empty delta is returned and no syscall is issued.

### `ClaimTable::add_route` / `del_route`

Add or remove a single route on an existing claim and return the delta. The route is normalized against the network's addresses before comparison.

### `ClaimTable::remove`

Detach a network and return all addresses and routes it releases.

### `ClaimTable::claim` / `effective_mtu`

Read a network's current claim and the minimum MTU declared across all attached networks.

### `ClaimTable::sync_ctl`

Replay a delta onto `TunCtl`. Freshness is checked first; on failure a repair-pending state is recorded. MTU is issued last.

### `ClaimTable::submit`

Submit a delta asynchronously via `CtlSink`; validation and failure bookkeeping are the same as `sync_ctl`.

### `MuxDelta::is_empty`

Check whether the delta contains no device operations.

### `MuxDelta::submit`

Submit a delta directly when no `ClaimTable` is available: deletions first, then additions, then MTU. Freshness cannot be verified; convergence on repeated submissions relies solely on the idempotency of device operations.

### `MuxRouter::upsert`

Install or replace the destination prefixes owned by a network. The prefix list is normalized before comparison; buckets are rebuilt and the flow cache cleared only when the list actually changes.

### `MuxRouter::remove`

Detach a network and clear pinned flows.

### `MuxRouter::dispatch_rx`

Longest-prefix match on the destination address, validate source ownership, write `net_id`, then hand off to the callback. Packets that do not match or whose source does not belong to the matched network are dropped.

### `MuxRouter::collect_tx`

Merge packets whose destination belongs to `net` into the NIC output batch, writing `net_id`; all other packets are dropped.

### `MuxRouter::flow_len`

Return the number of currently pinned flows, useful for observing cache churn.

### `FlowCache::get` / `insert`

Public cache lookup and insert interfaces; the key type is defined in `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // A key containing only the address pair; the remaining fields are internal to itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` does not refresh the timestamp; `insert` overwrites an expired or the oldest entry when the set is full.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` updates the claim table and route prefixes together; if rejected, neither half is modified.

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): addresses, routes, `TunCtl`, `CtlSink`, and `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 parsing, packet batches, and the flow cache key `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash tables for prefix lookups and the flow cache.
- [coarsetime](https://crates.io/crates/coarsetime): coarse-grained clock for the flow cache.

## Performance Evaluation Details

${ ./bench/detail.md }

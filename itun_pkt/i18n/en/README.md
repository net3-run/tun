# itun_pkt

Packet pool, header parsing, noise filtering, checksum, and GRO/GSO engine for pure IPv6 virtual NICs.

Platform backends use it to carry TX/RX; virtual networks use it for encapsulation and segmentation. Both sides share the same buffer geometry, avoiding payload moves or zeroing on hot paths.

A single-core memory pool built on [hio_buf](https://crates.io/crates/hio_buf), allocating in page-aligned block tiers.

## Performance Benchmarks

${ ./bench.md }

## Core Capabilities

### Zero-Zero Buffers

`PktPool` narrows `hio_buf::BufPool` to the four size tiers a packet needs; a single `alloc_one` call completes the allocation.

`PktBuf` records the payload start, length, and initialized range `init_lo..init_hi`. New blocks are not zeroed; the corresponding boundary is filled only when an API must expose uninitialized bytes as `&[u8]`, so the receive path can produce zero zeroing traffic.

Both head and tail reservations are pointer offsets. Edits via `push_head` / `pull_head` and `push_tail` / `pull_tail` do not move the payload; `spare_head_mut` and `spare_tail_mut` write directly into the reserved region before commit.

By default, 128 bytes of headroom and 32 bytes of tailroom are reserved, and 64 slots are pre-allocated per batch. `block_byte` returns the pool block size that a given geometry falls into, `block_cap` returns the payload capacity of that block after deducting headroom and tailroom, `cfg_fits_block` determines whether the receive geometry fits within the largest pool block (including the fixed-size IPv6 header), and `max_block_byte` gives the pool block upper bound.

### Parsing and Filtering

`Ipv6View::parse` performs a single bounds check on the fixed-size IPv6 header and slices the view to the payload length declared in the header; it returns `None` when the version is not 6 or the declared length exceeds the buffer.

`flow_hash` hashes only fields that do not vary per packet: the flow label, source/destination addresses, next header, and TCP/UDP/SCTP ports immediately following the fixed-size header. Payload length, traffic class, and hop limit are excluded, so packets of different sizes on the same flow land in the same queue.

Port reads require the transport-layer header to immediately follow the fixed-size header; when extension headers are present, `src_port` and `dst_port` return `None` without walking headers.

`should_keep` filters on destination address only, since the destination address determines whether the packet is destined for this host. `FilterCfg::strict` drops both `fe80::/10` and `ff00::/8`; non-IPv6 packets are always dropped.

### Flow Identity

`FlowKey` is the flow identity shared by GRO and mux. `FlowKey::new(src, dst)` constructs a key containing only the address pair from two `u128` addresses; `addr_hash` returns the hash of the address pair, which the mux flow cache uses to select a group. The fields are internal implementation details and do not appear in the public interface.

### Checksums

The checksum implementation follows RFC 1071, summing native-endian 32-bit words across 8 parallel `u64` accumulator lanes and then folding to 16 bits, avoiding long dependency chains and enabling automatic vectorization.

- `inet_csum` accumulates a byte range into the caller-supplied initial sum.
- `ipv6_pseudo_sum` accumulates the IPv6 pseudo-header; `compute_partial_csum` returns a partial sum that offload hardware can continue from directly.
- `fill_l4_csum` accepts TCP/UDP packets with a fixed-size IPv6 header, zeroes the checksum field in place, and writes the complete value; it returns `false` and leaves the packet unmodified when the header is truncated, length fields are self-contradictory, or the protocol is unsupported.
- When the computed result is 0, `0xffff` is written to prevent the peer from interpreting a zero field as "checksum disabled."

### Receive Coalescing

`GroTable::coalesce` linearly merges same-flow segments within a batch by six-tuple (including `NetId`), preserves the original order of surviving packets, and returns the number of segments coalesced away.

Only TCP ACK segments carrying data are coalesced; handshakes, chain breaks, and segments with other flags are excluded. UDP is not coalesced by default; `coalesce_with(batch, true)` enables it for transmit paths that have negotiated UDP segmentation offload.

Coalescing respects the IPv6 16-bit payload length limit and the pool block limit: when exceeded, the current coalescing batch ends and subsequent segments become a new coalescing head. Each modified coalesced packet recomputes its transport-layer checksum once at batch end; unmodified packets retain their original checksums.

`UDP_GSO_SEG_MAX` is the kernel's upper limit on segments accepted in a single UDP GSO super-packet (64 on older kernels); transmit-side coalescing should not exceed it.

### Transmit Segmentation

`gso_split` splits a TCP/UDP super-packet according to `PktMeta::gso_size` and appends the segments to the output batch; the last segment takes the remaining bytes. Each segment inherits the source packet's `net_id` and `flow_hash`, and the GSO descriptor is cleared. `gso_split_with` allows specifying per-segment head and tail reservations, letting a queue honor its own geometry contract.

`GSO_SEG_MAX` caps the number of segments produced in a single expansion, preventing a tiny `gso_size` from inflating one packet into tens of thousands of allocations. A zero-payload super-packet still produces one regular packet. TCP segments increment the sequence number; `FIN`/`PSH` are preserved only on the last segment, and `CWR` is preserved on the first.

When segmentation fails, the leading segments already appended to the output batch remain; the caller must roll back or discard the batch and must not put a half-finished batch on the wire.

`wire_ready` rewrites the entire batch into a form that requires no offload hardware to send: super-packets are replaced by their segments in original order, and pending checksums are completed in place. Packets that cannot be rewritten are removed from the batch rather than failing the whole pass, because every remaining packet must be wire-ready as-is. When the batch contains no offload packets, only a single descriptor check is performed and no data is touched.

### Test Utilities

The `test-util` feature provides checksum-correct `udp6`, `udp6_flow`, and `tcp6` packet builders, plus `echo_swap` which swaps addresses and ports and recomputes the checksum, shared across tests, examples, and benchmark suites.

## Usage

The flow below mirrors `examples/pkt_pool.rs`: allocate a packet from the pool, write an IPv6/UDP payload, parse the header, then complete the checksum.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("not an IPv6 packet")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // The checksum field is initially zero; fill_l4_csum completes it in place.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("checksum computation failed".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interface

### `PktPool::alloc_one`

Selects the smallest available size tier for `headroom + tailroom + cap` and allocates an empty packet. Returns `NoSpace` when all three are zero, the addition overflows, or no tier can accommodate the request. The tier may be larger than requested; the surplus is absorbed into the tail reservation.

### `PktBuf::rx_buf_mut`

Returns a writable window from `head - prefix` to the end of the block; bytes remain in a "possibly uninitialized" state. The backend places the kernel read pointer directly into this window without zeroing first.

### `PktBuf::commit_rx`

After the receive call returns, commits the actually written `total` bytes as payload and advances the start pointer by `prefix`. This is an `unsafe` method: when it returns `true`, the kernel must have initialized the first `total` bytes of the window.

### `PktBuf::put_payload`

Appends a byte range to the tail of the payload, writing directly to the destination region without pre-zeroing. Returns `false` when space is insufficient, leaving the packet unmodified.

### `PktBatch`

`new` pre-allocates a batch of slots; `with_capacity` sets a custom capacity. `drain` and `drain_prefix` retain the underlying vector and clear its elements; `retain` keeps qualifying packets in place. The batch also implements `TunBatch`, so `alloc_one` can allocate directly from its owning pool.

### `Ipv6View::parse`

Parses the fixed-size IPv6 header and validates the declared payload length. The returned view borrows the packet's prefix; subsequent reads and writes should end the borrow as early as possible.

### `Ipv6View::should_keep`

Decides whether to keep a packet based on destination address. Equivalent to the standalone `should_keep(pkt, cfg)`, which is simply the combination of parsing and the decision.

### `Ipv6View::flow_hash`

Returns the flow hash, used for queue selection and flow affinity. Extension headers do not cause an error; the port portion is simply treated as unreadable.

### `FlowKey`

The flow identity shared by GRO and mux. `FlowKey::new(src, dst)` constructs a key containing only the address pair from two `u128` addresses; `addr_hash` returns the hash of the address pair, used by the mux flow cache for bucketing. The fields are internal implementation and are not part of the public interface.

### `fill_l4_csum`

Completes the checksum for TCP/UDP packets with a fixed-size IPv6 header. Accepts only transport-layer headers this crate can fully decode; other protocols or malformed packets return `false`.

### `GroTable::coalesce`

Coalesces in place and returns the merge count. `coalesce_with(batch, udp)` controls whether UDP is coalesced; transmit paths that have not negotiated UDP segmentation offload should pass `false`.

### `gso_split` / `gso_split_with`

Splits a super-packet according to its descriptor and appends segments to the output batch. Uses 128/32-byte reservations by default; use `gso_split_with` when a queue commits to different geometry.

### `GSO_SEG_MAX`

The upper limit of segments a single `gso_split` expansion produces, fixed at 2048.

### `wire_ready`

Rewrites all packets in the batch that carry GSO or pending checksums into regular packets ready for the wire. When no offload packets are present, the overhead is a single descriptor check per packet.

### Checksum Helper Functions

- `inet_csum(data, initial)`: accumulates a byte range into the caller's 64-bit initial sum per RFC 1071.
- `csum_fold(acc)`: folds a 64-bit accumulator into a 16-bit one's-complement sum.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: the partial sum of the IPv6 pseudo-header.
- `compute_partial_csum(...)`: returns a checksum seed that offload hardware can continue from directly.

### Protocol Constants

`IPV6_HDR_LEN` is 40; `PROTO_TCP`, `PROTO_UDP`, and `PROTO_ICMPV6` are 6, 17, and 58 respectively, used for packet construction and parsing checks.

### Geometry and Filtering Helper Functions

- `block_byte(headroom, tailroom, mtu)`: returns the pool block byte size this geometry lands in; returns `None` if it does not fit.
- `block_cap(headroom, tailroom, mtu)`: returns the payload capacity of the pool block after deducting headroom and tailroom; returns `None` if it does not fit.
- `cfg_fits_block(headroom, tailroom, mtu)`: checks whether a receive geometry fits in the largest pool block, with the IPv6 fixed-size header already accounted for.
- `max_block_byte()`: the pool block ceiling.
- `should_keep(pkt, cfg)`: parses and determines whether a packet should be kept; `FilterCfg::strict()` drops link-local and multicast destination addresses.

### Test Packet Builders

The `test-util` feature exports `udp6`, `udp6_flow`, `tcp6`, and `echo_swap`. They produce checksum-correct packets for reuse in tests, examples, and benchmark suites, and are excluded from release builds.

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): the packet and batch contracts, `PktMeta`, and `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): page-aligned block pools and size-tier allocation.
- [ihash](https://crates.io/crates/ihash): flow hashing.

## Performance Benchmark Details

${ ./bench/detail.md }

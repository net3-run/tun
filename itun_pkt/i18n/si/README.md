# itun_pkt

IPv6-only virtual NIC සඳහා packet pool, header parsing, noise filtering, checksum සහ GRO/GSO engine.

Platform backends packet I/O සඳහා මෙය භාවිතා කරයි; virtual networks encapsulation සහ segmentation සඳහා මෙය භාවිතා කරයි; දෙපැත්තම එකම buffer geometry බෙදාගනී, hot path හි payload move හෝ zero-clear වලින් වැළැක්වීමට.

[hio_buf](https://crates.io/crates/hio_buf) මත පදනම් single-core memory pool, page-aligned block tiers අනුව allocation.

## Performance Evaluation

${ ./bench.md }

## Core Capabilities

### Zero-Clear Buffers

`PktPool` packets වලට අවශ්‍ය size tiers 4 කෙකට `hio_buf::BufPool` narrow කරයි; `alloc_one` කින් allocation එක සම්පූර්ණ වේ.

`PktBuf` payload start, length සහ initialized range `init_lo..init_hi` record කරයි. නව blocks zero-clear නොවේ; API uninitialized bytes `&[u8]` ලෙස expose කිරීමට අවශ්‍ය විට පමණක් corresponding bounds fill කරයි, එමනුසාරًا receive path හි zero-clear traffic කිසිදු නොලැබේ.

Head සහ tail reserves pointer offsets වේ: `push_head` / `pull_head`, `push_tail` / `pull_tail` edits payload move නොකරයි; `spare_head_mut` සහ `spare_tail_mut` commit කිරීමට පෙර reserved areas වලට direct write කරයි.

Default head reserve 128 bytes, tail reserve 32 bytes, batch එකකට slots 64 pre-allocate කරයි. `block_byte` දී ඇති geometry fit වන pool block size return කරයි; `block_cap` එම block හි head/tail reserves ඉවත් කළ පසු payload capacity return කරයි; `cfg_fits_block` receive geometry maximum pool block (IPv6 fixed header ඇතුළුව) අතරට fit වන්නේදැයි check කරයි; `max_block_byte` pool block maximum return කරයි.

### Parsing and Filtering

`Ipv6View::parse` fixed-length IPv6 header එකට boundary check එකක් කරයි, header හි declare කළ payload length අනුව view clip කරයි; version 6 නොවන විට හෝ declared length buffer එක ඉක්මවා ගිය විට `None` return කරයි.

`flow_hash` single packet එකකින් වෙනස් නොවන fields පමණක් hash කරයි: flow label, source/destination addresses, next header, සහ fixed header පසු ඇති TCP/UDP/SCTP ports. Payload length, traffic class සහ hop limit ඇතුළත් නොවන අතර, එමනුසාරًا එකම flow හි විවිධ size packets එකම queue වලට පතිත වේ.

Port reading transport header fixed header එකෙන් සෘජුව අනුගමනය විය යුතුය; extension headers ඇති විට `src_port` සහ `dst_port` `None` return කරන අතර, header walking කිසිදු නොසිදු වේ.

`should_keep` destination address අනුව පමණක් filter කරයි, destination address local machine එකට packet එක යවන්නේද යන්න නිර්ණය කරන බැවින්. `FilterCfg::strict` `fe80::/10` සහ `ff00::/8` දෙකම drop කරයි; IPv6 නොවන packets සැමවිටම drop වේ.

### Flow Identity

`FlowKey` GRO සහ mux දෙපසටම shared flow identity වේ. `FlowKey::new(src, dst)` `u128` addresses 2 කින් address pair පමණක් අඩංගු key එකක් construct කරයි; `addr_hash` address pair හි hash return කරන අතර, mux flow cache එය group selection සඳහා භාවිතා කරයි. Fields internal implementation වන අතර, public API වලට ඇතුළත් නොවේ.

### Checksum

Checksum implementation RFC 1071 අනුව native-endian 32-bit words 8 parallel `u64` accumulation channels වලට sum කර, ඉන්පසු 16-bit ට fold කරයි; long dependency chains වලින් වැළැක්වීම සහ auto-vectorization පහසු කිරීම.

- `inet_csum` byte range එකක් caller විසින් දී ඇති initial sum එකට accumulate කරයි.
- `ipv6_pseudo_sum` IPv6 pseudo header accumulate කරයි; `compute_partial_csum` offload hardware එකට direct continue computation සඳහා partial sum return කරයි.
- `fill_l4_csum` fixed-length IPv6 TCP/UDP packets ගනී, in-place checksum field zero කර full value ලියයි; header truncated, length fields contradictory, හෝ protocol unsupported විට `false` return කර packet එක සංශ්ලිෂ්ට නොකරයි.
- Computed result 0 විට `0xffff` ලියන අතර, peer zero field එක "checksum disabled" ලෙස interpret කරන බව වැළැක්වයි.

### Receive Aggregation

`GroTable::coalesce` batch එකකින් six-tuple (`NetId` ඇතුළුව) අනුව same-flow segments linearly merge කර, surviving packets හි original order පවත්වා ගනී, merge වූ count return කරයි.

Data ඇති TCP ACK segments පමණක් merge වේ; handshake, link teardown, සහ අනෙක් flags ඇති segments ඇතුළත් නොවේ. UDP default merge නොවේ; `coalesce_with(batch, true)` විසින් enable කරන අතර, UDP segmentation offload negotiate කර ඇති send paths සඳහා භාවිතා වේ.

Aggregation IPv6 16-bit payload length limit සහ pool block limit පිළිගනී: limit ඉක්මවා ගිය විට current aggregation අවසන් වී, subsequent segments නව aggregation heads වේ. Modified aggregation එකක් batch එක අවසානයේ එක් වරක් පමණක් transport-layer checksum නැවත ගණනය කරන අතර, unmodified packets මූලික checksum එක රඳා ගනී.

`UDP_GSO_SEG_MAX` kernel එක single UDP GSO superpacket එකකට accept කරන segment limit (පැරණි kernels සඳහා 64) වන අතර, send-side aggregation එය ඉක්මවා යායුතු නොවේ.

### Send Segmentation

`gso_split` TCP/UDP superpacket එක `PktMeta::gso_size` අනුව split කර output batch එකට append කරයි; final segment remaining bytes ගනී. සෑම segment එකක්ම source packet හි `net_id` සහ `flow_hash` inherit කර, GSO descriptor clear කරයි. `gso_split_with` සෑම segment එකකටම head/tail reserves specify කරන අයිතිය දේ, queues අපමණ geometry commitments ඉටු කිරීමට.

`GSO_SEG_MAX` single expansion හි segment count limit කර, ඉතා කුඩා `gso_size` එකකින් packet එකක් allocations දහසවනකටත් වඩා expand වීම වළක්වයි. Zero-payload superpacket එකකින් regular packet එකක් තවමත් generate වේ. TCP segmentation sequence numbers increment කර, final segment එකේ පමණක් `FIN`/`PSH` preserve කරයි; first segment එකේ `CWR` preserve කරයි.

Segmentation fail වූ විට, output batch එකට දැනටමත් append කළ leading segments තවමත් පවතී; caller batch එක rollback හෝ discard කළ යුතුය, half-finished product wire එකට යවන්න නොවිය යුතුය.

`wire_ready` batch එක සම්පූර්ණයෙන් offload hardware නොම direct send කරන හැඩට rewrite කරයි: superpackets original order අනුව segments වලට replace වී, pending checksums in-place සම්පූර්ණ වේ. Rewrite නොහැකි packets batch එකෙන් remove වන අතර, full pass fail වීම නොකරයි, ඉතිරි සෑම packet එකක්ම as-is wire එකට යවිය යුතු බැවින්. Batch එකක offload packets නොමැති විට descriptor check එකක් පමණක් කරන අතර, data වලට දායාද නොවේ.

### Test Utilities

`test-util` feature checksum-correct `udp6`, `udp6_flow`, `tcp6` packet builders, සහ addresses සහ ports swap කර checksum recompute කරන `echo_swap` offer කරයි; tests, examples, සහ benchmark suites සඳහා shared.

## Usage

පහත flow `examples/pkt_pool.rs` සමඟ match වේ: pool එකෙන් packet එකක් allocate කර, IPv6/UDP payload ලියා, header parse කර, checksum සම්පූර්ණ කරයි.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("IPv6 packet නොවේ")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Checksum field මුලින්ම zero විය; fill_l4_csum එය in-place සම්පූර්ණ කරයි.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Checksum computation දෝෂය".into());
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

`headroom + tailroom + cap` අනුව minimum available size tier තෝරා empty packet එකක් allocate කරයි. ත්‍රිත්වයම zero, addition overflow, හෝ fit වන tier නොමැති විට `NoSpace` return කරයි. Size tier request ඉක්මවිය හැක; surplus tail reserve වලට merge වේ.

### `PktBuf::rx_buf_mut`

`head - prefix` සිට block end දක්වා writable window return කරයි; bytes "possibly uninitialized" තත්ත්වයේ පවතී. Backend kernel read pointer එක direct මෙම window එකට place කර, ඊට පෙර zero-clear නොකරයි.

### `PktBuf::commit_rx`

Receive call return වූ පසු, actual write කළ `total` bytes payload ලෙස commit කර, start point `prefix` කින් forward කරයි. මෙය `unsafe` method වේ: `true` return වූ විට, kernel window එකේ initial `total` bytes initialize කළ යුතුය.

### `PktBuf::put_payload`

Byte range එකක් payload tail එකට append කර, target area වලට direct write කර in-place zero-clear නොකරයි. Space insufficient විට `false` return කර, packet එක unchanged.

### `PktBatch`

`new` batch එකක slots pre-allocate කරයි; `with_capacity` custom capacity; `drain` සහ `drain_prefix` underlying vector preserve කර elements clear කරයි; `retain` in-place matching packets preserve කරයි. Batch `TunBatch` implement කරන අතර, එමනුසාරًا `alloc_one` affiliated pool එකෙන් direct allocate කළ හැක.

### `Ipv6View::parse`

Fixed-length IPv6 header parse කර declared payload length validate කරයි. Return වන view packet prefix එක borrow කරන අතර, subsequent read/write borrow එක ඉක්මනින්ම release කළ යුතුය.

### `Ipv6View::should_keep`

Destination address අනුව retain කරන්නේද යන්න නිර්ණය කරයි. Standalone `should_keep(pkt, cfg)` සමඟ equivalent වන අතර, එය parse + check combination පමණි.

### `Ipv6View::flow_hash`

Flow hash return කර, queue selection සහ flow affinity preservation සඳහා භාවිතා වේ. Extension headers error වන්නේ නොව; ports portion unreadable ලෙස handle කරන අතර.

### `FlowKey`

GRO සහ mux shared flow identity. `FlowKey::new(src, dst)` `u128` addresses 2 කින් address pair පමණක් අඩංගු key construct කරයි; `addr_hash` address pair hash return කර, mux flow cache bucketing සඳහා භාවිතා වේ. Fields internal implementation වන අතර, public interface වලට අයත් නොවේ.

### `fill_l4_csum`

Fixed-length IPv6 TCP/UDP packets සඳහා checksum සම්පූර්ණ කරයි. Crate full decode කළ හැකි transport headers පමණක් accept කරයි; අනෙක් protocols හෝ malformed packets `false` return කරයි.

### `GroTable::coalesce`

In-place aggregate කර merged count return කරයි. `coalesce_with(batch, udp)` UDP merge කරන්නේද යන්න control කරයි; UDP segmentation offload negotiate නොකළ send paths `false` pass කළ යුතුය.

### `gso_split` / `gso_split_with`

Descriptor අනුව superpacket split කර output batch එකට append කරයි. Default 128/32 byte reserves භාවිතා කරයි; queues අනෙක් geometry commitments අත්තැන ගන්නා විට `gso_split_with` භාවිතා කරයි.

### `GSO_SEG_MAX`

Single `gso_split` expansion හි segment limit, fixed 2048.

### `wire_ready`

Batch එකේ GSO හෝ pending checksum packets සියල්ල direct wire-ready regular packets වලට rewrite කරයි. Offload packets නොමැති විට overhead packet එකකට descriptor check එකක් පමණි.

### Checksum Helper Functions

- `inet_csum(data, initial)`: RFC 1071 අනුව byte range එකක් caller හි 64-bit initial sum එකට accumulate කරයි.
- `csum_fold(acc)`: 64-bit accumulator 16-bit one's complement sum එකට fold කරයි.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6 pseudo header හි partial sum.
- `compute_partial_csum(...)`: Offload hardware direct continue computation සඳහා checksum seed return කරයි.

### Protocol Constants

`IPV6_HDR_LEN` 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` 6, 17, 58 වන අතර, packet construction සහ parsing decisions සඳහා භාවිතා වේ.

### Geometry and Filtering Helper Functions

- `block_byte(headroom, tailroom, mtu)`: දී ඇති geometry fit වන pool block byte count return කරයි; fit නොවන විට `None` return කරයි.
- `block_cap(headroom, tailroom, mtu)`: එම pool block හි head/tail reserves ඉවත් කළ පසු payload capacity return කරයි; fit නොවන විට `None` return කරයි.
- `cfg_fits_block(headroom, tailroom, mtu)`: Receive geometry maximum pool block වලට fit වන්නේදැයි check කරයි; IPv6 fixed header ඇතුළත්.
- `max_block_byte()`: Pool block maximum.
- `should_keep(pkt, cfg)`: Packet එක retain කළ යුතු දැයි parse කර නිර්ණය කරයි; `FilterCfg::strict()` link-local සහ multicast destination addresses drop කරයි.

### Test Packet Builders

`test-util` feature `udp6`, `udp6_flow`, `tcp6`, සහ `echo_swap` export කරයි. සියවස් checksum-correct packets generate කර, tests, examples, සහ benchmark suites සඳහා reuse සඳහා; release build වලට ඇතුළත් නොවේ.

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): Packet සහ batch contracts, `PktMeta` සහ `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): Page-aligned block pool සහ size tiering.
- [ihash](https://crates.io/crates/ihash): Flow hashing.

## Performance Evaluation Details

${ ./bench/detail.md }

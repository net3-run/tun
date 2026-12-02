# itun_pkt

Mga pool ng pake, pagsusuri ng header, pagsusala ng noise, checksum, at GRO/GSO engine para sa purong IPv6 na virtual NIC.

Ginagamit nito ang platform backend para sa pagtanggap at pagpapadala ng pake; ginagamit naman ng virtual network para sa encapsulation at segmentation. Nakabahagi ang parehong panig sa iisang buffer geometry upang maiwasan ang paglipat o pag-zero-out ng load sa hot path.

Isang single-core memory pool na nakabatay sa [hio_buf](https://crates.io/crates/hio_buf), iniaalok ang alokasyon ayon sa mga tier ng page-aligned block.

## Pagsusuri ng Pagganap

${ ./bench.md }

## Pangunahing Kakayahan

### Buffer na Walang Zero-Fill

Pinipili ng `PktPool` ang `hio_buf::BufPool` sa apat na tier ng suko na kailangan ng pake; isang `alloc_one` lamang para kumpleto ang alokasyon.

Iniaangkop ng `PktBuf` ang simula ng load, haba, at inisyang saklaw na `init_lo..init_hi`. Hindi pinapa-zero ang bagong bloke; solang kailangan ng API na ipakita ang hindi pa inisyang bytes bilang `&[u8]` lang ay binubuo ang katumbas na hangganan, kaya walang zeroing traffic sa receive path.

Ang head at tail reserve ay pointer offset: ang mga pagbabago sa `push_head` / `pull_head`, `push_tail` / `pull_tail` ay walang paglipat ng load, habang ang `spare_head_mut` at `spare_tail_mut` ay nakaka-write nang direkta sa reserve area bago ang commit.

Default na head reserve ay 128 byte, tail reserve ay 32 byte, isang batch ay may pre-alloc na 64 slots. Ibinabalik ng `block_byte` ang laki ng pool block sa ibinigay na geometry; Ibinabalik ng `block_cap` ang payload capacity pagkatapos alisin ang head/tail reserve; Tinutukoy ng `cfg_fits_block` kung angang receive geometry ay lumalapit sa pinakamalaking pool block (kasama ang IPv6 fixed-length header); Ibinubunag ng `max_block_byte` ang limit ng pool block.

### Pagsusuri at Pagsusala

Ginagawa ng `Ipv6View::parse` ang isang boundary check sa fixed-length na IPv6 header at iniaangkop ang view sa declared payload length; binabalik ang `None` kung hindi 6 ang version o labis ang declared length sa buffer.

Sinusumain lang ng `flow_hash` ang mga field na hindi nagbabago per pake: flow label, source/dest address, next header, at ang TCP/UDP/SCTP ports nang maikumpara sa fixed header. Hindi kasama ang payload length, traffic class, at hop limit, kaya ang iba't ibang laki ng pake sa iisang flow ay pumupunta sa iisang queue.

Kailangan ng port reading na naka-transport layer header nang maikumpara sa fixed header; may extension headers, Ibinabalik ng `src_port` at `dst_port` ang `None`, walang header walking.

Sinusala lamang ng `should_keep` ayon sa destination address, sapagkat ang destination address ang nagtatakding kung para sa host ba ang pake. Ang `FilterCfg::strict` ay pumipunta sa `fe80::/10` at `ff00::/8` nang sabay-sabay; ang hindi-IPv6 na pake ay palaging iniiwan.

### Pagkakakilanlan ng Flow

Ang `FlowKey` ay ang flow identity na ginagamit ng GRO at mux. Ang `FlowKey::new(src, dst)` ay gumagawa ng key na may address pair lamang gamit ang dalawang `u128` address; Ibinabalik ng `addr_hash` ang hash ng address pair, ginagamit ng mux flow cache para sa pagpili ng grupo. Ang mga field ay bahagi ng internal implementation, hindi kasama sa public interface.

### Checksum

Sinusunod ng checksum implementation ang RFC 1071, pagsasum ng native-endian na 32-bit word sa 8 parallel na `u64` accumulation channel, at pagka-fold sa 16-bit, upang maiwasan ang mahahabang dependency chain at madaling auto-vectorize.

- Idinadagdag ng `inet_csum` ang isang hanay ng byte sa initial sum na ibinigay ng caller.
- Idinadagdag ng `ipv6_pseudo_sum` ang IPv6 pseudo-header; Ibinabalik ng `compute_partial_csum` ang partial sum na maaaring direkta na ipagpatuloy ng offload device.
- Tinatanggap ng `fill_l4_csum` ang TCP/UDP pake na may fixed-length IPv6; pinapa-zero ang checksum field sa in-situ at isinulat ang kumpletong halaga. Binabalik ang `false` at walang pagbabago sa pake kung cut-off ang header, magkasunod ang length fields, o hindi suportado ang protocol.
- Kung 0 ang resulta, isinusulat ang `0xffff` upang hindi nituwa ng kausap na zero ang field bilang "checksum hindi naka-enable".

### Pagtutugma ng Receive

Ang `GroTable::coalesce` ay pagsasama ng segments ng iisang flow sa loob ng isang batch ayon sa 6-tuple (kasama ang `NetId`), pinapanatili ang orihinal na order ng mga live packets, at binabalik ang bilang ng mga naka-merge.

Pinagsasama lamang ang TCP ACK segments na may data; ang handshake, chain-breaking, at segments na may ibang flags ay hindi kasama. Ang UDP ay default na hindi pinagsasama; ang `coalesce_with(batch, true)` lang ang nag-e-enable, para sa send paths na may negotiated UDP segmentation offload.

Pumapatuloy ang coalescing sa IPv6 16-bit payload length limit at pool block limit: kapag na-over ang limit, tinitipon ang current coalesce, at ang mga susunod na segments ay maging bagong coalesce head. Bawat modified coalesce ay iisang beses lamang na pagkalkula ng transport layer checksum sa dulo ng batch; ang hindi modified na pake ay nananatili ang original checksum.

Ang `UDP_GSO_SEG_MAX` ay ang limit ng kernel sa bilang ng segments na tinitanggap sa isang UDP GSO super-packet (64 sa older kernels); ang send-side coalescing ay dapat hindi lumampas dito.

### Paghihiwa ng Send

Ang `gso_split` ay naghihiwalay ng isang TCP/UDP super-packet ayon sa `PktMeta::gso_size` at idinagdag sa output batch; ang huling segment ay kukuha ng mga natirang bytes. Bawat segment ay may `net_id` at `flow_hash` ng source packet, at inaalala ang GSO descriptor. Ang `gso_split_with` ay nagpapa-allow na itakda ang head/tail reserve per segment, para sa mga queue na may sariling geometry commitment.

Ang `GSO_SEG_MAX` ay naglilimita ng bilang ng segments na maun-fold sa isang call, upang maiwasan ang napakaliit na `gso_size` na magpakaramin ng isang pake sa libu-libong alokasyon. Ang zero-payload super-packet ay nag-generate pa rin ng isang regular packet. Ang TCP segments ay may increment sa sequence number, at ang `FIN`/`PSH` ay nasa huling segment lamang; ang unang segment ay may `CWR`.

Kapag nabigo ang segmentation, ang mga naunang segments na naka-add na sa output batch ay nananatili; kailangan ng caller na mag-rollback o mag-discard ng batch, hindi pumasok ang half-finished product sa live.

Ang `wire_ready` ay inilalipat ang buong batch sa format na maaaring direktang i-send ng hardware na walang offload: ang super-packets ay ipinagpalit sa segments sa orihinal na order, ang mga pending checksum ay na-fill nang in-situ. Ang mga pake na hindi mapapali ay inilalabas sa batch, hindi i-fail ang buong batch, sapagkat bawat natirang pake ay kailangang maaaring pumasok sa live. Kapag walang offload packets sa batch, isang descriptor check lamang, walang pagtugma sa data.

### Mga Test Tool

Ang `test-util` feature ay nagbibigay ng `udp6`, `udp6_flow`, `tcp6` builders na may correct checksum, at ang `echo_swap` na nagpapalitan ng addresses at ports at nag-recalculate ng checksum, para sa tests, examples, at benchmark suite.

## Paggamit

Ang sumusunod na flow ay katumbas ng `examples/pkt_pool.rs`: iniaalok ng pool ang isang pake, isinusulat ang IPv6/UDP payload, ini-parse ang header, at pinapadama ang checksum.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("hindi IPv6 packet")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Ang checksum field ay zero sa simula; ang fill_l4_csum ay mag-fill sa in-situ.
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

Berdada ang pinakamaliit na available size tier gamit ang `headroom + tailroom + cap` at iniaalok ang isang empty packet. Kung lahat zero ang tatlo, overflow sa addition, o walang tier na kaya, binabalik ang `NoSpace`. Ang size tier ay maaaring mas malaki kaysa request; ang surplus ay idinadagdag sa tail reserve.

### `PktBuf::rx_buf_mut`

Ibinabalik ang writable window mula sa `head - prefix` hanggang sa dulo ng bloke; ang bytes ay nananatili sa "possibly uninitialized" state. Ang backend ay direktang nagpapatong ng kernel read pointer sa window, hindi muna zero.

### `PktBuf::commit_rx`

Pagkatapos ng receive callback, in-commit ang actual `total` bytes na na-write bilang payload, at inilipat ang start point ng `prefix`. Ito ay `unsafe` method: kapag `true` ang binabalik, kailangan ng kernel na inisi na ang unang `total` bytes ng window.

### `PktBuf::put_payload`

Idinadagdag ang isang hanay ng bytes sa dulo ng payload; direkta sa target area na walang prior zeroing. Kung kulang ang space, binabalik ang `false`; ang pake ay walang pagbabago.

### `PktBatch`

Ang `new` ay pre-allocation ng isang batch ng slots; ang `with_capacity` ay custom capacity. Ang `drain` at `drain_prefix` ay pinapanatili ang underlying vector at inuubos ang elements; ang `retain` ay in-place pagpapaksa ng mga pake na tumutugma sa condition. Ang batch ay may `TunBatch` rin, kaya ang `alloc_one` ay direktang ma-alloc mula sa kanyang pool.

### `Ipv6View::parse`

Inia-parse ang fixed-length IPv6 header at inivehify ang declared payload length. Ang naibabalik na view ay bumubuo ng prefix ng pake; ang mga susunod na read/write ay dapat maaga mag-end ng borrow.

### `Ipv6View::should_keep`

Ayos ng destination address ang decision kung aalala. Katumbas ng independent na `should_keep(pkt, cfg)`; ang latter ay combination lamang ng parsing at check.

### `Ipv6View::flow_hash`

Ibinabalik ang flow hash, ginagamit sa queue selection at flow affinity maintenance. Walang error ang extension headers; ang port portion ay treated lang as unreadable.

### `FlowKey`

Flow identity na ginagamit ng GRO at mux. Ang `FlowKey::new(src, dst)` ay gumagawa ng key na may address pair lamang gamit ang dalawang `u128` address; Ibinabalik ng `addr_hash` ang hash ng address pair, ginagamit ng mux flow cache para sa bucketing. Ang mga field ay internal implementation, hindi kasama sa public interface.

### `fill_l4_csum`

Ina-complete ang checksum ng TCP/UDP pake na may fixed-length IPv6. Tinatanggap lamang ang transport layer headers na ma-decode nang buo ng crate; ang ibang protocols o malformed packets ay binabalik ang `false`.

### `GroTable::coalesce`

In-place coalescing at binabalik ang count. Ang `coalesce_with(batch, udp)` ay nagco-control kung a-merge ang UDP; ang send paths na walang negotiated UDP segmentation offload ay dapat mag-`false`.

### `gso_split` / `gso_split_with`

Ayon sa descriptor, ginhiwalay ang super-packet at idinagdag sa output batch. Default ay 128/32 byte reserve; kung iba ang geometry commitment ng queue, gamitin ang `gso_split_with`.

### `GSO_SEG_MAX`

Single `gso_split` segment expansion limit, fixed sa 2048.

### `wire_ready`

Nagpalit ng lahat ng GSO o pending-checksum packets sa batch sa regular packets na maaaring direktang pumasok sa live. Kapag walang offload packets, ang overhead ay isang descriptor check per packet lamang.

### Mga Checksum Helper Function

- Ang `inet_csum(data, initial)`: idinadagdag ang isang hanay ng bytes ayon sa RFC 1071 sa 64-bit initial sum ng caller.
- Ang `csum_fold(acc)`: i-fold ang 64-bit accumulator sa 16-bit one's complement sum.
- Ang `ipv6_pseudo_sum(src, dst, l4_len, proto)`: partial sum ng IPv6 pseudo-header.
- Ang `compute_partial_csum(...)`: binabalik ang checksum seed na maaaring direkta na ipagpatuloy ng offload device.

### Mga Protocol Constant

Ang `IPV6_HDR_LEN` ay 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` ay 6, 17, 58, para sa packet construction at parsing checks.

### Mga Geometry at Filtering Helper Function

- Ang `block_byte(headroom, tailroom, mtu)`: binabalik ang bilang ng bytes ng pool block para sa geometry; `None` kung walang space.
- Ang `block_cap(headroom, tailroom, mtu)`: binabalik ang payload capacity ng pool block pagkatapos alisin ang head/tail reserve; `None` kung walang space.
- Ang `cfg_fits_block(headroom, tailroom, mtu)`: tinutukoy kung angang receive geometry ay lumalapit sa pinakamalaking pool block, kasama ang IPv6 fixed-length header.
- Ang `max_block_byte()`: limit ng pool block.
- Ang `should_keep(pkt, cfg)`: inia-parse at tinutukoy kung aalala ang pake; ang `FilterCfg::strict()` ay pumipunta sa link-local at multicast destination addresses.

### Mga Test Packet Builder

Ang `test-util` feature ay nag-export ng `udp6`, `udp6_flow`, `tcp6` at `echo_swap`. Gumagawa sila ng packets na may correct checksum, para sa reuse sa tests, examples, at benchmark suite; hindi kasama sa release build.

## Mga Dependency

- [itun_trait](https://crates.io/crates/itun_trait): contract ng packets at batches, `PktMeta` at `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): page-aligned block pool at size tiering.
- [ihash](https://crates.io/crates/ihash): flow hash.

## Mga Detalye ng Pagsusuri ng Pagganap

${ ./bench/detail.md }

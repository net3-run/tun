# itun_pkt

သန့်ရှင်းသော IPv6 virtual NIC အတွက် ပက်ကက် pool၊ header ချေတာရှင်း၊ noise filter၊ checksum နှင့် GRO/GSO engine။

ပလက်ဖောင်း backend များသည် ယင်းဖြင့် ပက်ကက် လက်ခံ/ပေးပို့ခြင်းကို ထမ်းဆောင်ပြီး၊ virtual network များသည် ယင်းဖြင့် ဝှက်ပေးခြင်းနှင့် အပိုင်းခွဲခြင်းကို အကောင်အထည်ဖော်သည်။ နှစ်ဖက်သည် buffer geometry တစ်စနစ်တည်းကို မျှဝေကာ hot path ပေါ်တွင် payload ကို ရွှေ့ခြင်း သို့မဟုတ် သုညထည့်ခြင်းမှ ကင်းရှောင်သည်။

[hio_buf](https://crates.io/crates/hio_buf) ပေါ်တည်သော single-core memory pool၊ page-aligned block အလိုက် tier ချထားပြီး allocate လုပ်သည်။

## Performance Benchmark

${ ./bench.md }

## Core Capabilities

### သုညသတ်မှတ် ဘူဖာ

`PktPool` သည် `hio_buf::BufPool` ကို ပက်ကက် အတွက် လိုအပ်သော size tier ၄ ခုအဖြစ် ကျေမာထားပြီး၊ `alloc_one` တစ်ကြိမ်ဖြင့် allocation ပြီးဆုံးသည်။

`PktBuf` သည် payload စမှတ်၊ အရှည်နှင့် initialized range `init_lo..init_hi` ကို မှတ်တမ်းတင်သည်။ အသစ် block များကို သုညထည့်ခြင်းမရှိ။ API သည် uninitialized bytes များကို `&[u8]` အဖြစ် ပြသရမည်ဖြစ်လျှင်သာ ထို boundary များကို ပြည့်စွဲပေးသဖြင့်၊ receive path သည် သုညထည့် traffic ကို လုံးဝ မဖန်တီးမည်။

Header နှင့် tail reserve များသည် pointer offset များဖြစ်သည်။ `push_head` / `pull_head`၊ `push_tail` / `pull_tail` edits များသည် payload ကို မရွှေ့ဘဲ၊ `spare_head_mut` နှင့် `spare_tail_mut` သည် commit နမ့် reserve area တွင် တိုက်ရိုက် ရိုက်သည်။

Default head reserve 128 bytes၊ tail reserve 32 bytes၊ batch တစ်ခုတိုင်း slots 64 ကို သီးသန့် pre-allocate လုပ်သည်။ `block_byte` သည် ပေးထားသော geometry အတွက် pool block size ကို ပြန်လည်ပေးပြီး၊ `block_cap` သည် ထို block ကို head/tail reserve များကို ခြုံထုတ်ပြီးသည့် payload capacity ကို ပြန်လည်ပေးသည်၊ `cfg_fits_block` သည် receive geometry သည် နာမာ pool block တွင် (IPv6 fixed-length header ပါဝင်) ဝင်နိုင်မည်ကို စစ်ဆေးပြီး၊ `max_block_byte` သည် pool block ceiling ကို ပြန်လည်ပေးသည်။

### ဖြေရှင်းခြင်းနှင့် စစ်ထုတ်ခြင်း

`Ipv6View::parse` သည် fixed-length IPv6 header အတွက် boundary check တစ်ကြိမ် လုပ်ပြီး၊ header တွင် ညွှန်းထားသော payload length အတိုင်း view ကို ခိုင်းသည်။ version 6 မဟုတ် သို့မဟုတ် ညွှန်းထားသော length သည် buffer ထက် ကျော်လွန်လျှင် `None` ပြန်လည်ပေးသည်။

`flow_hash` သည် ပက်ကက် တစ်ခုချင်းစီအလိုက် မပြောင်းလဲသော fields များကိုသာ hash လုပ်သည်။ flow label၊ source/destination addresses၊ next header၊ နှင့် fixed-length header နှင့် တိုက်ရိုက် ချိတ်ဆက်သော TCP/UDP/SCTP ports များ။ Payload length၊ traffic class နှင့် hop limit များ မပါဝင်သဖြင့်၊ တစ် flow တည်းအတွင်း သimens တန်ကြာသော ပက်ကက်များသည် တစ် queue တည်းတွင် ရောက်သည်။

Port များ ပြန်လည်ရယူရန် transport-layer header သည် fixed-length header နှင့် တိုက်ရိုက် ချိတ်ဆက်ရမည်။ Extension headers ပါရှိလျှင် `src_port` နှင့် `dst_port` များသည် `None` ပြန်လည်ပေးပြီး header walking မလုပ်သည်။

`should_keep` သည် destination address ဖြင့်သာ filter လုပ်သည်၊ destination address သည် ပက်ကက်ကို local host သို့ ပို့မည်ကို ဆုံးဖြတ်သောကြောင့်။ `FilterCfg::strict` သည် `fe80::/10` နှင့် `ff00::/8` နှစ်ခုလုံးကို drop လုပ်ပြီး၊ IPv6 မဟုတ်သော ပက်ကက်များကို အမြဲ drop လုပ်သည်။

### Flow Identity

`FlowKey` သည် GRO နှင့် mux က မျှဝေသော flow identity ဖြစ်သည်။ `FlowKey::new(src, dst)` သည် `u128` address နှစ်ခုဖြင့် address pair တစ်ခုတည်းပါသော key ကို တည်ဆောက်ပြီး၊ `addr_hash` သည် address pair ၏ hash ကို ပြန်လည်ပေးကာ mux flow cache သည် ယင်းဖြင့် group ရွေးချယ်သည်။ Fields များသည် internal implementation ဖြစ်ပြီး public interface တွင် မပါဝင်။

### Checksum

Checksum implementation သည် RFC 1071 အတိုင်း native-endian 32-bit words များကို parallel `u64` accumulation lanes ၈ ခုပေါ်တွင် ပေါင်းတင်ပြီး၊ 16-bit အဖြစ် fold လုပ်ကာ၊ long dependency chain များကို ရှောင်ရှားရန်နှင့် auto-vectorization လွယ်ကူစေရန်။

- `inet_csum` သည် bytes range တစ်ခုကို caller မှ ပေးထားသော initial sum သို့ ပေါင်းထည့်သည်။
- `ipv6_pseudo_sum` သည် IPv6 pseudo-header ကို ပေါင်းတင်ပြီး၊ `compute_partial_csum` သည် offload device သည် တိုက်ရိုက် ဆက်လက်တွက်ချက်နိုင်သော partial sum ကို ပြန်လည်ပေးသည်။
- `fill_l4_csum` သည် fixed-length IPv6 ၏ TCP/UDP ပက်ကက်များကို လက်ခံပြီး၊ checksum field ကို in-place zero ဖြစ်စေကာ complete value ကို ရိုက်သည်။ Header truncated ဖြစ်၊ length fields များ မတူညီ၊ protocol မပံ့ပိုးလျှင် `false` ပြန်လည်ပေးပြီး ပက်ကက်ကို မပြောင်းလဲသည်။
- တွက်ချက်မှု outcome 0 ဖြစ်လျှင် `0xffff` ရိုက်သည်၊ peer သည် zero field ကို "checksum မသုံး" ဟု နားလည်မှုမှ ကင်းရှောင်ရန်။

### Receive Coalescing

`GroTable::coalesce` သည် batch တစ်ခုအတွင်း six-tuple (`NetId` ပါဝင်) အလိုက် တစ် flow တည်း segments များကို linear ဖြင့် coalesce လုပ်ကာ၊ မပျက်ပျောင်းသော ပက်ကက်များ၏ မူလ sequence ကို ထိန်းသိမ်းပြီး၊ coalesce လျော်ရှုံးသော ပင်နှာရေကို ပြန်လည်ပေးသည်။

Data ပါသော TCP ACK segments များကိုသာ coalesce လုပ်သည်။ Handshake၊ chain-split နှင့် အခြား flags များပါသော segments များ မပါဝင်။ UDP သည် default တွင် coalesce မလုပ်ပါ၊ `coalesce_with(batch, true)` ဖြင့်သာ enable လုပ်ပြီး၊ UDP segmentation offload ကို ညှိနှိုင်းပြီးသော send path များအတွက် သုံးသည်။

Coalescing သည် IPv6 16-bit payload length ceiling နှင့် pool block ceiling များကို လိုက်နာသည်။ ပြည့်လျှင် ယခင် coalesce က ပြီးဆုံးပြီး၊ အခိုက် segments များသည် အသစ် coalesce head ဖြစ်လာသည်။ ပြောင်းလဲပြီးသော coalesce တစ်ခုချင်းစီသည် batch ပြီးသည့်အခါ တစ်ကြိမ်သာ transport-layer checksum ကို ပြန်တွက်ပြီး၊ မပြောင်းလဲသော ပက်ကက်များသည် မူလ checksum ကို ထိန်းသိမ်းသည်။

`UDP_GSO_SEG_MAX` သည် kernel သည် UDP GSO super-packet တစ်ခုအတွင်း လက်ခံသော segment ceiling ဖြစ်သည် (အရှေ့ kernel တွင် 64)၊ send-side coalescing သည် ယင်းထက် မကျော်လွန်ရ။

### Send Segmentation

`gso_split` သည် TCP/UDP super-packet တစ်ခုကို `PktMeta::gso_size` အတိုင်း ကိုက်ခွဲကာ output batch သို့ ထည့်ပြီး၊ အဆုံး segment သည် အကျန် bytes များကို ယူသည်။ Segment တစ်ခုချင်းစီသည် source ပက်ကက်၏ `net_id` နှင့် `flow_hash` ကို ဆက်ခံပြီး GSO descriptor ကို clear လုပ်သည်။ `gso_split_with` သည် segment တစ်ခုချင်းစီအတွက် head/tail reserve များ သတ်မှတ်ခွင့်ပေးပြီး၊ queue သည် မိမိ geometry commitment ကို အကောင်အထည်ဖော်နိုင်ရန်။

`GSO_SEG_MAX` သည် မြှုးချက် တစ်ကြိမ်တွင် segments များရေကို စန့်သတ်ကာ၊ သိပ်ငယ်သော `gso_size` ဖြင့် ပက်ကက် တစ်ခုကို သောင်းချီချီ allocations ဖြစ်စေရန် ကင်းရှောင်သည်။ Zero-payload super-packet သည် ပုံမှန် ပက်ကက် တစ်ခုအဖြစ် ဆက်ဖြစ်ပေါ်သည်။ TCP segmentation သည် sequence number ကို တိုးပြီး၊ `FIN`/`PSH` ကို အဆုံး segment တွင်သာ ထိန်းသိမ်းကာ၊ ဦးဆုံး segment သည် `CWR` ကို ထိန်းသိမ်းသည်။

Segmentation fail ဖြစ်လျှင် output batch သို့ နှင်ထည့်ပြီးသော leading segments များ ဆက်ရှိနေဆဲ၊ caller သည် batch ကို rollback သို့မဟုတ် drop လုပ်ရပြီး၊ မပြီးဆုံးသော ထုတ်ကုန်ကို လမ်းမပို့ရ။

`wire_ready` သည် batch အဝှော့်ကို offload device မလိုဘဲ တိုက်ရိုက် ပေးပို့နိုင်သော ပုံစံအဖြစ် ပြန်ရိုက်သည်။ Super-packets များကို မူလ order အတိုင်း segments များဖြင့် အစားထိုးပြီး၊ မပြည့်သေးသော checksum များကို in-place တွက်ပေါင်းပြည့်စွဲသည်။ ပြန်ရိုက်၍မရသော ပက်ကက်များကို batch တွင် မှာထုတ်သည်၊ batch အဝှော့်ကို fail ဖြစ်စေခြင်း မရှိ၊ ကျန် ပက်ကက်တစ်ခုချင်းစီ မူလအတိုင်း လမ်းပို့နိုင်ရမည်ဖြစ်သောကြောင့်။ Batch တွင် offload ပက်ကက် မရှိလျှင် descriptor check တစ်ကြိမ်သာ လုပ်ပြီး data ကို မမိပါ။

### Test Utilities

`test-util` feature သည် checksum မှန်ကန်သော `udp6`၊ `udp6_flow`၊ `tcp6` packet builder များနှင့်၊ addresses နှင့် ports များကို လဲပြောင်းပြီး checksum ကို ပြန်တွက်သော `echo_swap` ကို ပေးသည်။ Tests၊ examples နှင့် benchmark suite များအတွက် မျှဝေရန်။

## Usage

အောက်ပါ process သည် `examples/pkt_pool.rs` နှင့် တူညီသည်။ Pool မှ ပက်ကက် တစ်ခုကို allocate လုပ်၊ IPv6/UDP payload ကို ရိုက်၊ header ကို ချေတာရှင်း၊ နှင့် checksum ကို ပြည့်စွဲသည်။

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("IPv6 ပက်ကက် မဟုတ်ပါ")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Checksum field မူလ သုညဖြစ်ပြီး၊ fill_l4_csum သည် in-place တွင် ပြည့်စွဲပေးမည်။
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Checksum တွက်ချက်မှု မအောင်မြင်ပါ".into());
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

`headroom + tailroom + cap` ဖြင့် အသေးငယ်ဆုံး usable size tier ကို ရွေးပြီး empty packet တစ်ခုကို allocate လုပ်သည်။ နှစ်ခုလုံး သုည၊ addition overflow သို့မဟုတ် tier မရှိလျှင် `NoSpace` ပြန်လည်ပေးသည်။ Size tier သည် တောင်းဆိုမှုထက် ကြီးနိုင်ပြီး၊ ကျန်အခက်အခဲကို tail reserve တွင် ပေါင်းထည့်သည်။

### `PktBuf::rx_buf_mut`

`head - prefix` မှ block အဆုံးအထိ writable window ကို ပြန်လည်ပေးသည်၊ bytes များသည် "မသိသေးနိုင်သော uninitialized" အခြေအနေတွင် ရှိနေသည်။ Backend သည် kernel read pointer ကို ထို window တွင် တိုက်ရိုက် ထည့်ပြီး၊ ပြီးမှ သုညထည့်ခြင်း မလုပ်ပါ။

### `PktBuf::commit_rx`

Receive call ပြန်လည်လာပြီးနောက်၊ တကယ် ရိုက်ထည့်ပြီးသော `total` bytes များကို payload အဖြစ် commit လုပ်ပြီး၊ စမှတ်ကို `prefix` ခေတ်သွင်းသည်။ ဤသည် `unsafe` method ဖြစ်သည်။ `true` ပြန်လည်ပေးသည့်အခါ၊ kernel သည် ထို window ၏ ပထမ `total` bytes များကို မြှောက်ပြီး initialized လုပ်ထားရမည်။

### `PktBuf::put_payload`

Bytes range တစ်ခုကို payload နောက်ဆုံးသို့ append လုပ်ပြီး၊ destination area တွင် တိုက်ရိုက် ရိုက်ကာ ပြီးမှ သုညထည့်ခြင်း မလုပ်သည်။ Space မလုံလောက်လျှင် `false` ပြန်လည်ပေးပြီး၊ ပက်ကက် မပြောင်းလဲ။

### `PktBatch`

`new` သည် batch တစ်ခုအတွက် slots များကို pre-allocate လုပ်ပြီး၊ `with_capacity` သည် capacity ကို ကိုယ်တိုင် သတ်မှတ်ခွင့်ပေးသည်။ `drain` နှင့် `drain_prefix` သည် underlying vector ကို ထိန်းသိမ်းကာ elements များကို clear လုပ်သည်။ `retain` သည် အမှတ်အသား ဖြစ်မည့် ပက်ကက်များကို in-place ထိန်းသိမ်းသည်။ Batch သည် `TunBatch` ကိုလည်း implement လုပ်သဖြင့်၊ `alloc_one` သည် ပိုင်ဆောင်သော pool မှ တိုက်ရိုက် allocate လုပ်နိုင်သည်။

### `Ipv6View::parse`

Fixed-length IPv6 header ကို ချေတာရှင်းပြီး၊ ညွှန်းထားသော payload length ကို validate လုပ်သည်။ ပြန်လည်ပေးသော view သည် ပက်ကက်၏ prefix ကို borrow လုပ်သဖြင့်၊ နောက်ဆက်တွဲ read/write များသည် borrow ကို ပျက်ရင်းမဝင်စေရန် မြှောက်သွင်းရမည်။

### `Ipv6View::should_keep`

Destination address ဖြင့် ပက်ကက်ကို ထိန်းသိမ်းမည်ကို ဆုံးဖြတ်သည်။ Standalone `should_keep(pkt, cfg)` နှင့် တူညီပြီး၊ နောက်ခံသည် ချေတာရှင်းခြင်းနှင့် ဆုံးဖြတ်ခြင်း ပေါင်းစပ်မှုသာ ဖြစ်သည်။

### `Ipv6View::flow_hash`

Flow hash ကို ပြန်လည်ပေးပြီး၊ queue ရွေးချယ်ခြင်းနှင့် flow affinity ထိန်းသိမ်းခြင်းအတွက် သုံးသည်။ Extension headers များက error မထွက်ဘဲ၊ ports ပိုင်းလုံးသာ unreadable အဖြစ် handle လုပ်သည်။

### `FlowKey`

GRO နှင့် mux က မျှဝေသော flow identity။ `FlowKey::new(src, dst)` သည် `u128` address နှစ်ခုဖြင့် address pair တစ်ခုတည်းပါသော key ကို တည်ဆောက်ပြီး၊ `addr_hash` သည် address pair ၏ hash ကို ပြန်လည်ပေးကာ mux flow cache အတွက် bucketing လုပ်သည်။ Fields များသည် internal implementation ဖြစ်ပြီး public interface တွင် မပါဝင်။

### `fill_l4_csum`

Fixed-length IPv6 ၏ TCP/UDP ပက်ကက်များအတွက် checksum ကို ပြည့်စွဲပေးသည်။ ဤ crate သည် အပြည့်အစုံ decode လုပ်နိုင်သော transport-layer headers များကိုသာ လက်ခံပြီး၊ အခြား protocol သို့မဟုတ် ပုံမှားသော ပက်ကက်များအတွက် `false` ပြန်လည်ပေးသည်။

### `GroTable::coalesce`

In-place coalesce လုပ်ပြီး ပေါင်းစပ်သော ပင်နှာရေကို ပြန်လည်ပေးသည်။ `coalesce_with(batch, udp)` သည် UDP ကို coalesce လုပ်မည်ကို ကိုယ်အုပ်ချုပ်သည်။ UDP segmentation offload ကို မညှိနှိုင်းသေးသော send path များအတွက် `false` ပေးသင့်သည်။

### `gso_split` / `gso_split_with`

Descriptor အတိုင်း super-packet ကို ကိုက်ခွဲကာ output batch သို့ ထည့်သည်။ Default အနေဖြင့် 128/32 bytes reserves များကို သုံးပြီး၊ queue သည် အခြား geometry ကို commitment လုပ်ထားလျှင် `gso_split_with` သုံးပါ။

### `GSO_SEG_MAX`

`gso_split` တစ်ကြိမ်အတွက် segments များအထာဆုံးရေ၊ 2048 အဖြစ် fixed လုပ်ထားသည်။

### `wire_ready`

Batch တွင် GSO သို့မဟုတ် မပြည့်သေးသော checksum များပါသော ပက်ကက်အားလုံးကို တိုက်ရိုက် လမ်းပို့နိုင်သော ပုံမှန် ပက်ကက်များအဖြစ် ပြန်ရိုက်သည်။ Offload ပက်ကက် မရှိလျှင် overhead သည် ပက်ကက် တစ်ခုတည်းအတွက် descriptor check တစ်ကြိမ်သာ ဖြစ်သည်။

### စစ်ဆေးချက်နှင့် အကူအညီဖန်ရှင်များ

- `inet_csum(data, initial)`: Bytes range တစ်ခုကို RFC 1071 အတိုင်း caller ၏ 64-bit initial sum သို့ ပေါင်းထည့်သည်။
- `csum_fold(acc)`: 64-bit accumulator ကို 16-bit one's-complement sum အဖြစ် fold လုပ်သည်။
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`：IPv6 ဟန်ဆောင်ဦးခေါင်း၏ အပိုင်းပေါင်း။
- `compute_partial_csum(...)`: Offload device သည် တိုက်ရိုက် ဆက်လက်တွက်ချက်နိုင်သော checksum seed ကို ပြန်လည်ပေးသည်။

### Protocol Constants

`IPV6_HDR_LEN` သည် 40 ဖြစ်ပြီး၊ `PROTO_TCP`၊ `PROTO_UDP`၊ `PROTO_ICMPV6` များသည် 6၊ 17၊ 58 တစ်ခုချင်းစီ ဖြစ်ကာ၊ packet တည်ဆောက်ခြင်းနှင့် ချေတာရှင်းခြင်း ဆုံးဖြတ်ချက်များအတွက် သုံးသည်။

### ဂျီဩမေတြီနှင့် စစ်ထုတ်အကူအညီဖန်ရှင်များ

- `block_byte(headroom, tailroom, mtu)`: ဤ geometry အတွက် pool block byte count ကို ပြန်လည်ပေးပြီး၊ ဝင်နေရပါက `None` ပြန်လည်ပေးသည်။
- `block_cap(headroom, tailroom, mtu)`: ထို pool block ကို head/tail reserve များကို ခြုံထုတ်ပြီးသည့် payload capacity ကို ပြန်လည်ပေးပြီး၊ ဝင်နေရပါက `None` ပြန်လည်ပေးသည်။
- `cfg_fits_block(headroom, tailroom, mtu)`: Receive geometry သည် နာမာ pool block တွင် ဝင်နိုင်မည်ကို စစ်ဆေးပြီး၊ IPv6 fixed-length header ကို ပေါင်းတွက်ပြီးပါပြီ။
- `max_block_byte()`: Pool block ceiling။
- `should_keep(pkt, cfg)`: ပက်ကက် တစ်ခုကို ချေတာရှင်းပြီး ထိန်းသိမ်းမည်ကို ဆုံးဖြတ်သည်။ `FilterCfg::strict()` သည် link-local နှင့် multicast destination address များကို drop လုပ်သည်။

### စမ်းသပ်မှု packet တည်ဆောက်ကိရိယာ

`test-util` feature သည် `udp6`၊ `udp6_flow`၊ `tcp6` နှင့် `echo_swap` ကို export လုပ်သည်။ များသည် checksum မှန်ကန်သော ပက်ကက်များကို ဖန်တီးပေးပြီး၊ tests၊ examples နှင့် benchmark suite များအတွက် ပြန်လည်သုံးခွင့်ပေးကာ၊ release build တွင် မပါဝင်။

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): ပက်ကက်နှင့် batch များ၏ contract၊ `PktMeta` နှင့် `TunError`။
- [hio_buf](https://crates.io/crates/hio_buf): Page-aligned block pool နှင့် size tiering။
- [ihash](https://crates.io/crates/ihash): Flow hash။

## စွမ်းဆောင်ရည်တိုင်းတာမှုအသေးစိတ်

${ ./bench/detail.md }

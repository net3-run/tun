# itun_pkt

ព្រំដែនកញ្ចប់, ការបកស្រាយក្បាល, ការតាមបំបែកសំឡេររំខាន, checksum និង ម៉ាស៊ីន GRO/GSO សម្រាប់កាដា virtual ឥស្យូល IPv6 ដូចមិនក្លាយ។

ក្បាលក្រោយក្រុមការងារប្រើវាដើម្បីដឹកជញ្ជូនកញ្ចប់ទទួល និងផ្ញើ, កាដា virtual ប្រើវាដើម្បីរៀបចំការវេចខ្ចប់ និងការចែកបន្ត; ទាំងពីរចែករំពឹងរចនាសម្ព័ន្ធក្រឡាដ៏មួយ, ជៀសវាងការផ្លាស់ប្តូរឬសម្អាត zero ទិន្នន័យនៅលើ hot path។

ព្រំដែនអង្គចងក្នុង កណ្តាលមួយ ដ៏ផ្អែកលើ [hio_buf](https://crates.io/crates/hio_buf), ចែករំពឹងក្នុងជាន់ block ត្រូវស៊ីមត់ page។

## ការវាយតម្លៃផលសមត្ថភាព

${ ./bench.md }

## សមត្ថភាពស្នូត

### ក្រឡាប៊ឺហ្វឺរសូន្យការសម្អាត

`PktPool` កាត់ `hio_buf::BufPool` ចុះសំណង់ទៅជាកម្រិតទំហំ 4 ដែលកញ្ចប់ត្រូវការ, ការស្នើមួយដង `alloc_one` បញ្ចប់។

`PktBuf` ចុះសរសេរ ចំណុចដើម of payload, ប្រវែង និង តំណាងដែលបាន initialize `init_lo..init_hi`។ ក្នុង block ថ្មី មិនសម្អាត zero; មិនចាំបាច់ API ត្រូវការ បង្ហាញ bytes មិនបាន initialize ជា `&[u8]` ទើប បំពេញ ព្រំដែនដែលត្រូវ, ដូច្នេះ ផ្លូវទទួលកញ្ចប់ មិនបង្កើត ការសម្អាត zero អត់។

ការដកដាក់ក្បាល និង ចុង គឺជា pointer offset: ការកែ `push_head` / `pull_head`, `push_tail` / `pull_tail` មិនផ្លាស់ប្តូរ payload, `spare_head_mut` និង `spare_tail_mut` សរសេរដាក់ផ្ទាល់ក្នុងតំណាងដកដាក់មុន commit។

ដោយលំនាំដើម ក្បាលដកដាក់ 128 ប៊ី, ចុងដកដាក់ 32 ប៊ី, មួយ batch បង្កើតទំនួលក្នុង 64 តំណាង។ `block_byte` ត្រឡប់ block ទំហំ pool ដែល geometry ដែលបានផ្តល់ជាន់, `block_cap` ត្រឡប់ ទំហំ payload របស់ block ដដែល ក្រោយដក ក្បាល/ចុង ដកដាក់, `cfg_fits_block` វិនិច្ឆ័យ ថា geometry ទទួលកញ្ចប់ អាចដាក់ចូល block ទំហំអតិបរមា pool បាន (រួមបញ្ចូល IPv6 ក្បាល fixed-length) ឬមិន, `max_block_byte` ជាក់លាក់ upper limit របស់ block pool។

### ការបកស្រាយ និង ការតាមបំបែក

`Ipv6View::parse` ធ្វើការពិនិត្យ ព្រំដែន មួយដង លើ ក្បាល IPv6 fixed-length, ហើយ កាត់ view តាម ទំហំ payload ដែលបានប្រកាសក្នុងក្បាល; មិនចាំបាច់ កំណែ មិនមែន 6 ឬ ទំហំប្រកាស លើស buffer ទើប ត្រឡប់ `None`។

`flow_hash` ដក hash តែ វាល មិនប្តូរ តាម កញ្ចប់ដ៏មួយៗ: flow label, អាដ្រេសប្រភព/ចក្ខុ, next header, ព្រមទាំង ក្បាច់ TCP/UDP/SCTP ដែលនៅពេញក្បាល fixed-length។ ទំហំ payload, traffic class និង hop limit មិនចូលរួម, ដូច្នេះ កញ្ចប់ ទំហំខុសៗគ្នា ក្នុង flow ដូចគ្នា ធ្លាក់ទៅ queue ដូចគ្នា។

ការអាន ក្បាច់ ទាមចង់ ក្បាល transport layer ឈរពេញក្បាល fixed-length; កាលណាមាន extension header, `src_port` និង `dst_port` ត្រឡប់ `None`, មិនធ្វើ ការរុករកក្បាល។

`should_keep` តាមបំបែក តាម អាដ្រេសចក្ខុ តែមួយមុខ, ព្រោះ អាដ្រេសចក្ខុ កំណត់ ថា កញ្ចប់ ត្រូវផ្ញើទៅ machine ខ្លួន ឬមិន។ `FilterCfg::strict` បោះបង់ `fe80::/10` និង `ff00::/8` ក្នុងពេលដូចគ្នា; កញ្ចប់ មិនមែន IPv6 តែងតែ បោះបង់។

### អត្តសញ្ញាត្រួត ដ៏ Flow

`FlowKey` ជា អត្តសញ្ញាត្រួត ដ៏ flow ដែល GRO និង mux ចែករំពឹង។ `FlowKey::new(src, dst)` បង្កើត គ្លា ដែលមានតែ គូអាដ្រេស ដោយប្រើ 2 `u128` អាដ្រេស, `addr_hash` ត្រឡប់ hash របស់ គូអាដ្រេស, mux flow cache ប្រើវា ដើម្បី ជ្រើស group។ វាល ជាន់ ការអនុវត្ត ខ្នាត, មិនចូល ជា ពេល interface។

### ការផ្ទៀងផ្ទាត់ Checksum

ការអនុវត្ត checksum តាម RFC 1071 ដោយប្រើ 32-bit word ក្នុង native endianness សរុបលើ 8 ផ្លូវ បន្ត `u64` បន្ថែម, រួច fold ទៅ 16-bit, ជៀសវាង ខ្សែ dependency chain វែង និង ងាយ ក្នុង ការ vectorization ដោយស្វ័យប្រវត្តិ។

- `inet_csum` បន្ថែម ទិន្នន័យ មួយក្បាល ចូល តម្លៃដើម ដែល caller ផ្តល់។
- `ipv6_pseudo_sum` បន្ថែម IPv6 pseudo-header; `compute_partial_csum` ត្រឡប់ តម្លៃ ដ៏ ផ្នែក ដែល ឧបករណ៍ offload អាច បន្តគណនា បាន។
- `fill_l4_csum` យក កញ្ចប់ TCP/UDP ក្នុង IPv6 fixed-length, សម្អាត zero វាល checksum នៅកន្លែង ហើយ ដាក់ តម្លៃពេញលេញ; កាលណា ក្បាល ត្រូវបាន កាត់, វាលទំហំ ខុសគ្នា ឬ  protocol មិនទទួល ត្រឡប់ `false` ហើយ មិនកែ កញ្ចប់។
- កាលណា លទ្ធផល គណនា ជា 0, សរសេរ `0xffff`, ជៀសវាង ផ្នែក ខាងម្ខាង យល់ វាល 0 ថាជា "checksum មិនបានបើក"។

### ការបង្រួម ទទួល

`GroTable::coalesce` ក្នុង មួយ batch, បង្រួម ជាបន្ត តាម 6-tuple (រួម `NetId`) ក្នុង តំណាង ដ៏ flow ដូចគ្នា, រក្សា លំដាប់ ដើម របស់ កញ្ចប់ ដែលនៅសង់, ត្រឡប់ ចំនួន ដែល ត្រូវបាន បង្រួម។

បង្រួម តែ TCP ACK segment ដែលមាន ទិន្នន័យ; ការសន្យា, ការបំបែក ខ្សែ និង segment ដែលមាន flag ផ្សេង មិនចូលរួម។ UDP មិនបង្រួម ដោយលំនាំដើម, `coalesce_with(batch, true)` ទើប បើក, បម្រើ ផ្លូវផ្ញើ ដែល បាន រៀបការ UDP segmentation offload។

ការបង្រួម គោរព ខ្ទង់ 16-bit payload length របស់ IPv6 និង ខ្ទង់ block pool: លើស ខ្ទង់, ការបង្រួម បច្ចុប្បន្ន បញ្ចប់, segment បន្ទាប់ ក្លាយជា ក្បាល បង្រួមថ្មី។ ការបង្រួម ដែល ត្រូវបាន កែ គណនា checksum transport layer ម្តង តែ ពេល batch បញ្ចប់, កញ្ចប់ មិនបានកែ រក្សា checksum ដើម។

`UDP_GSO_SEG_MAX` ជា ខ្ទង់ ចំនួន segment ដែល ក្នុង ទទួល ក្នុង កញ្ចប់ UDP GSO super ដ៏មួយ (ក្នុង ចាស់ ជា 64), ការបង្រួម ខាងផ្ញើ មិនគួរ លើស។

### ការចែក ផ្ញើ

`gso_split` កាត់ កញ្ចប់ TCP/UDP super ដ៏មួយ តាម `PktMeta::gso_size` ហើយ បន្ថែម ចូល output batch, segment ចុងក្រោយ យក ប៊ី ដែលនៅសង់; មួយ segment រាប់ ពី `net_id` និង `flow_hash` របស់ កញ្ចប់ដើម, និង សម្អាត GSO descriptor។ `gso_split_with` អនុញ្ញាត កំណត់ ក្បាល/ចុង ដកដាក់ របស់ មួយ segment, បម្រើ គែរ ដើម្បី បម្រើ geometry របស់ ខ្លួនឯង។

`GSO_SEG_MAX` កំណត់ ចំនួន segment ក្នុង មួយ ការរំលើក, ជៀសវាង `gso_size` តូចណាស់ ធ្វើឱ្យ កញ្ចប់ ដ៏មួយ ក្លាយជា ច្រើន ដង ចាប់។ កញ្ចប់ super ដែល payload 0 ពេលនេះ បង្កើត កញ្ចប់ ធម្មតា មួយ។ TCP segment នឹង បង្កើត sequence number, និង រក្សា `FIN`/`PSH` តែ ក្នុង segment ចុងក្រោយ; segment ដើម រក្សា `CWR`។

កាលណា ការចែក បរាជ័យ, segment ដើម ដែល បានបន្ថែម ទៅ output batch មិននៅចំនួន, caller ត្រូវ rollback ឬ បោះបង់ batch ទោះបីជា, មិនអាច ដាក់ ផលិតផល មិនទាន់រួច ទៅ ផ្លូវ។

`wire_ready` កែ batch ទាំងមូល ទៅជា រាង ដែល ឧបករណ៍ គ្មាន offload អាច ផ្ញើ បានផ្ទាល់: កញ្ចប់ super ត្រូវបាន ជំនួស ទៅ segment តាម លំដាប់ ដើម, checksum ដែល ត្រូវ បំពេញ បានធ្វើ នៅកន្លែង។ កញ្ចប់ ដែល មិនអាច កែ ត្រូវបាន ដក ចេញពី batch, មិនមែន ឱ្យ batch ទាំងមូល បរាជ័យ, ព្រោះ កញ្ចប់ ដែលនៅសង់ មួយណា ត្រូវ អាច ដាក់ ឃើញ ដដែល។ កាលណា batch គ្មាន កញ្ចប់ offload, មានតែ ពិនិត្យ descriptor មួយដង, មិនប៉ះ ទិន្នន័យ។

### ឧបករណ៍ ធ្វើត្រួត

លក្ខណៈ `test-util` ផ្តល់ កញ្ចប់ កែឡើង ឱ្យ checksum ត្រឹមត្រូវ របស់ `udp6`, `udp6_flow`, `tcp6`, ព្រមទាំង `echo_swap` ដែល ប្តូរ អាដ្រេស និង ក្បាច់ រួច គណនា checksum ឡើងវិញ, បម្រើ ការធ្វើត្រួត, ឧទ្ទិម និង ក្នុង benchmark ចែករំពឹង។

## ការប្រើប្រាស់

ដំណើរការ ខាងក្រោម ដូច `examples/pkt_pool.rs`: ចាប់ កញ្ចប់ មួយ ពី pool, ដាក់ IPv6/UDP payload, បកស្រាយ ក្បាល, រួច បំពេញ checksum។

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("មិនមែន កញ្ចប់ IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // វាល checksum ដើមជា 0, fill_l4_csum នឹង បំពេញ នៅកន្លែង។
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("ការគណនា checksum បរាជ័យ".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## ពេល ផ្ទាត់

### `PktPool::alloc_one`

តាម `headroom + tailroom + cap` ជ្រើស កម្រិត ទំហំ តូចបំផុត ដែលអាចប្រើ ហើយ ចាប់ កញ្ចប់ ទទេ មួយ។ កាលណា ទាំង 3 ជា 0, ការបូក លើស ឬ គ្មាន កម្រិត ដែលអាចដាក់ ត្រឡប់ `NoSpace`។ កម្រិត ទំហំ អាច ធំជាង ដែលបានស្នើ, ចំណែក ដែលសង់ ត្រូវបាន បន្ថែម ចូល ក្នុង ចុង ដកដាក់។

### `PktBuf::rx_buf_mut`

ត្រឡប់ ព្រំដែន អាចសរសេរ ពី `head - prefix` ដល់ ចុង block, bytes រក្សា ស្ថានភាព "អាចមិនបាន initialize"។ ក្បាលក្រោយ ដាក់ គូច អាន របស់ ក្នុង ដ៏ផ្ទាល់ ចូល ព្រំដែននេះ, មិនសម្អាត zero មុន។

### `PktBuf::commit_rx`

ក្រោយ ការហៅ ទទួល ត្រឡប់, បញ្ចូល `total` bytes ដែល បានសរសេរ ជា ពិត ទៅ payload, ហើយ បណ្តាល ចំណុចដើម ទៅមុខ `prefix`។ នេះជា វិធីសាស្ត្រ `unsafe`: កាលណា ត្រឡប់ `true`, ក្នុង ត្រូវបាន initialize មុខ `total` bytes របស់ ព្រំដែននេះ រួចហើយ។

### `PktBuf::put_payload`

បន្ថែម bytes មួយក្បាល ទៅ ចុង payload, សរសេរ ដាក់ តំណាង ដែលត្រូវ ផ្ទាល់ មិនសម្អាត zero មុន។ តំណាង មិនគ្រប់ ត្រឡប់ `false`, កញ្ចប់ មិនប្តូរ។

### `PktBatch`

`new` បង្កើត ទំនួលក្នុង មួយ batch, `with_capacity` កំណត់ ទំហំ ខ្លួនឯង; `drain` និង `drain_prefix` រក្សា វ៉ិចទ័រ ក្រោម ហើយ សម្អាត ធាតុ; `retain` រក្សា កញ្ចប់ ដែល ត្រូវ លក្ខខណ្ឌ នៅកន្លែង។ Batch ពេលនេះ អនុវត្ត `TunBatch`, ដូច្នេះ `alloc_one` អាច ចាប់ ពី pool ដែល វា ស្ថិត ផ្ទាល់។

### `Ipv6View::parse`

បកស្រាយ ក្បាល IPv6 fixed-length ហើយ ពិនិត្យ ទំហំ payload ដែលបានប្រកាស។ ការមើល ដែល ត្រឡប់ លក់ ផ្នែកដើម របស់ កញ្ចប់, ការអាន/សរសេរ បន្ទាប់ គួរ បញ្ចប់ ការលក់ ឲ្យ ឆាប់។

### `Ipv6View::should_keep`

វិនិច្ឆ័យ តាម អាដ្រេសចក្ខុ ថា ត្រូវ រក្សា ឬមិន។ ត្រឹមត្រូវ ជា អត្តរស `should_keep(pkt, cfg)` ដាច់ដោយខ្លួន, អ្នកក្រោយនេះ គ្រាន់ជា ការបង្រួម បកស្រាយ ហើយ វិនិច្ឆ័យ។

### `Ipv6View::flow_hash`

ត្រឡប់ flow hash, ប្រើ សម្រាប់ ជ្រើស queue និង រក្សា flow affinity។ Extension header មិន បង្ហាញ កំហុស, គ្រាន់ ផ្នែក ក្បាច់ ត្រូវបាន ព្យាករណ៍ ជា មិនអាចអាន។

### `FlowKey`

អត្តសញ្ញាត្រួត ដ៏ flow ដែល GRO និង mux ចែករំពឹង។ `FlowKey::new(src, dst)` បង្កើត គ្លា ដែលមានតែ គូអាដ្រេស ដោយប្រើ 2 `u128` អាដ្រេស, `addr_hash` ត្រឡប់ hash របស់ គូអាដ្រេស, បម្រើ mux flow cache ដើម្បី ចែក bucket។ វាល ជា ការអនុវត្ត ខ្នាត, មិនមែន ជា ពេល ផ្ទាត់ ទំនើប។

### `fill_l4_csum`

បំពេញ checksum សម្រាប់ កញ្ចប់ TCP/UDP ក្នុង IPv6 fixed-length។ យក តែ ក្បាល transport layer ដែល ក្នុង ពេល គឺ crate នេះ អាច បកស្រាយ បានពេញ; protocol ផ្សេង ឬ កញ្ចប់ ខុសរាង ត្រឡប់ `false`។

### `GroTable::coalesce`

បង្រួម នៅកន្លែង ហើយ ត្រឡប់ ចំនួន ដែលបានបង្រួម។ `coalesce_with(batch, udp)` គ្រប់គ្រង ថា ត្រូវ បង្រួម UDP ឬមិន; ផ្លូវផ្ញើ ដែល មិនបាន រៀបការ UDP segmentation offload គួរ ផ្តល់ `false`។

### `gso_split` / `gso_split_with`

កាត់ កញ្ចប់ super តាម descriptor ហើយ បន្ថែម ចូល output batch។ ដោយលំនាំដើម ប្រើ 128/32 bytes ដកដាក់; កាលណា គែរ ប្តេជ្ញា geometry ផ្សេង ប្រើ `gso_split_with`។

### `GSO_SEG_MAX`

ខ្ទង់ ចំនួន segment ក្នុង មួយ `gso_split` រំលើក, កំណត់ ជា 2048។

### `wire_ready`

កែ កញ្ចប់ ទាំងអស់ ក្នុង batch ដែលមាន GSO ឬ checksum ដែលត្រូវបំពេញ ទៅជា កញ្ចប់ ធម្មតា ដែលអាច ដាក់ ឃើញ បានផ្ទាល់។ កាលណា គ្មាន កញ្ចប់ offload, ចំណាយ មានតែ ពិនិត្យ descriptor មួយដង ក្នុង កញ្ចប់។

### អ្នកជំនួយ Checksum

- `inet_csum(data, initial)`: បន្ថែម bytes មួយក្បាល តាម RFC 1071 ចូល តម្លៃដើម 64-bit របស់ caller។
- `csum_fold(acc)`: fold 64-bit accumulator ទៅជា 16-bit ពហេម មួយ។
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: តម្លៃ ដ៏ ផ្នែក របស់ IPv6 pseudo-header។
- `compute_partial_csum(...)`: ត្រឡប់ គ្រាប់ checksum ដែល ឧបករណ៍ offload អាច បន្តគណនា បាន។

### ថេរ របស់ Protocol

`IPV6_HDR_LEN` ជា 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` គឺ 6, 17, 58 រៀងៗខ្លួន, បម្រើ ការកែឡើង កញ្ចប់ និង ការវិនិច្ឆ័យ បកស្រាយ។

### អ្នកជំនួយ Geometry និង ការតាមបំបែក

- `block_byte(headroom, tailroom, mtu)`: ត្រឡប់ ចំនួន bytes របស់ block pool ដែល geometry នេះ ធ្លាក់ចូល, កាលណា មិនអាចដាក់ ត្រឡប់ `None`។
- `block_cap(headroom, tailroom, mtu)`: ត្រឡប់ ទំហំ payload របស់ block pool នេះ ក្រោយដក ក្បាល/ចុង ដកដាក់, កាលណា មិនអាចដាក់ ត្រឡប់ `None`។
- `cfg_fits_block(headroom, tailroom, mtu)`: វិនិច្ឆ័យ ថា geometry ទទួលកញ្ចប់ អាចដាក់ចូល block pool ទំហំអតិបរមា បាន, រួមបញ្ចូល IPv6 fixed-length header។
- `max_block_byte()`: ខ្ទង់ ដ៏ block pool។
- `should_keep(pkt, cfg)`: បកស្រាយ ហើយ វិនិច្ឆ័យ ថា កញ្ចប់ មួយ គួរ រក្សា ឬមិន; `FilterCfg::strict()` បោះបង់ អាដ្រេស ចក្ខុ ក្នុង link-local និង multicast។

### កញ្ចប់ កែឡើង សម្រាប់ ធ្វើត្រួត

លក្ខណៈ `test-util` ដាក់ `udp6`, `udp6_flow`, `tcp6` និង `echo_swap`។ វា បង្កើត កញ្ចប់ ដែល checksum ត្រឹមត្រូវ, បម្រើ ការធ្វើត្រួត, ឧទ្ទិម និង ក្នុង benchmark ប្រើ ឡើងវិញ, មិនចូល ក្នុង release build។

## ការពឹងពាក់

- [itun_trait](https://crates.io/crates/itun_trait): កិច្ចសន្យា របស់ កញ្ចប់ និង batch, `PktMeta` និង `TunError`។
- [hio_buf](https://crates.io/crates/hio_buf): block pool ត្រូវស៊ីមត់ page និង ការចែក កម្រិត ទំហំ។
- [ihash](https://crates.io/crates/ihash): flow hash។

## ព័ត៌មានលម្អិត ការវាយតម្លៃផលសមត្ថភាព

${ ./bench/detail.md }

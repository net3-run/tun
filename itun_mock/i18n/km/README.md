# itun_mock

ស៊ីមុយកាត់ណេតវីរទុតគូស្តង់ មិនត្រូវការសិទ្ធិពិសេស។

ភ្ជាប់លើកស្តាប់វីរទុតពីរនៅក្នុងក្រដាស មិនត្រូវការសិទ្ធិអ្នកគ្រប់គ្រង ឌ្រាយវ៉ែរក្រមក ឬឧបករណ៍ពិត ក៏អាចដំណើរការបន្ទាត់ពេញលេញនៃការទទួលកញ្ចប់ ការអាប់ដ្រា ការបែងចែក ការសម្ពាច និងផ្ទាំងគ្រប់គ្រង។

សាកសមសម្រាប់តេស្តឯកឯង ឧទាហរណ៍ និងក្រុមវាស់វែងបាសលក អាចដំណើរការក្រោម Miri ផងដែរ។

## អំណាចគូទុ

### ចុងជាគូ

`MockTunPair::new` បង្កើតចុងទាំងពីរតាម `TunCfg`។ ចុងនីមួយៗមានផ្ទាំងគ្រប់គ្រងដាច់ដោយឡែក និងជួរ `queue_cnt` ខ្សែ; ពេលឈ្មោះទទេ ចុងទាំងពីរត្រូវបានដាក់ឈ្មោះជា `mock0` និង `mock1` រៀងគ្នា ប៉ុន្តែពេលកំណត់ឈ្មោះ ចុងទាំងពីរចែករំលែកឈ្មោះតែមួយ ព្រោះវាពណ៌នាអំពីលើកស្តាប់វីរទុតតែមួយ។

ជួរផ្អែកលើ `Rc<RefCell<..>>` វត្ថុធាតុទាំងមូល `!Send` ស័រដើមវាយវាស់ដំណើរការ thread តែមួយដែលវាជំនួស វាត្រូវតែនៅលើ thread ដែលបង្កើតវា។

### ផ្ទាំងទិន្នន័យ

កញ្ចប់ដែលផ្ញើទៅចុងមួយ ឆ្លងកាត់ការអាប់ដ្រាឈឺ និង MTU នៃចុងនោះជាដំបូង រួចត្រូវបានផ្ញើទៅជួរមួយនៅចុងផ្សេងតាមការ hash បកស្រីអង្គឌី IPv6 ស៊ីមុយឫស្សី RSS នៃកាត់ណេតវីរទុត multiqueue ពិត។

ក្រុម pool ត្រូវបានផ្ទេរផ្ទាល់រវាងចុងទាំងពីរ ការដំណើរទៅមកផ្លាស់ប្តូរតែ pointer មួយ មិនទំព័ថយទិន្នន័យ; ពេលអ្នកកាន់កាប់ក្រុមចុងបញ្ចប់ដោះស្រាយ វាត្រឡប់ទៅ pool ដើម។

ជួរនីមួយៗរក្សាបានច្រើនបំផុត `QUEUE_CAP` (64) កញ្ចប់:

- `send_batch` ទទួលតែ prefix ដែលអាចរក្សាបាន និងត្រូវបានរ៉ូតតាមលំដាប់; បើកញ្ចប់ទីមួយត្រូវការបញ្ឈប់ វាត្រឡប់ 0 ដែលក្រៅពីនោះនៅក្នុង batch។
- `recv_batch` ផ្អាកលើជួរទទេ រហូតដល់ចុងផ្សេងសរសេរ និងលើក អាចប្រើសម្រាប់ផ្ទៀងផ្ទាត់ការសម្ពាច និងសុវត្ថិភាពបោះបង់។

ទាំងពីរជំហានផ្ញើ និងទទួលធ្វើការអាប់ដ្រាឈឺ និងលើស MTU; ខាងក្រោយពិតអាប់ដ្រានិទ្ធដំហានទទួលតែ ដែលជំនួសមានភាពម៉ាសក់។

ការទទួលប្រើឡើងវិញ `PktMeta` របស់អ្នកផ្ញើ រួមទាំង `net_id` និងពិពណ៌នា GSO មិនស៊ីមុយការកសាងឡើងវិញពិពណ៌នានៅឧបករណ៍ពិត។ តេស្តដែលពឹងផ្អែក metadata រវាងឧបករណ៍ច្រើន ត្រឹមតែជំនួសទេ។

ចំនួនជួរនិទ្ធស្មើស្មើនឹង `queue_cnt` ត្រឹមត្រូវ ដូច្នេះករណីបែងចែក multiqueue តំណាងតែ Linux; macOS និង Windows ខាងក្រោយពិតបើកតែជួរតែមួយ។

### ផ្ទាំងគ្រប់គ្រង

`MockTunCtl` រក្សា MTU អ៊ីម៉ាស IPv6 វីរទុត និងតារាងរូតក្នុងក្រដាស អាចអានឡើងវិញភ្លាមៗដើម្បីផ្ទៀងផ្ទាត់ផលរបស់ការគ្រប់គ្រងដោយស៊ីណាមិក។ វិជ្ជមានស័រដើមខាងក្រោយពិត:

- អ៊ីម៉ាសមួយមាន prefix មួយ មុខគោល prefix មួយមានរូតមួយ ការលុបធ្វើតាមអត្តសញ្ញាណ។
- អ៊ីម៉ាសខ្សែត្រា មព័រក បង្វិល និងមិនកំណត់ ត្រឡប់ `NotSupported`។
- ការលុបអ៊ីម៉ាសលុបចេញប្រភពដំបូងនៃរូតដែលត្រូវបានខ្លាប។
- `add_route` ជំនួសតម្កល់តែពេល metric ខុសគ្នា ស័រដើម Linux និង Windows; macOS រក្សាតម្កល់ចាស់ ប្តូរ metric ត្រូវការ `sync_route_li` លុបម្តងនិងបន្ថែមម្តង។
- `del_route` លុបតាម prefix មុខគោល ស័រដើម macOS និង Windows; Linux លុបតាមមុខគោលបូក metric ហើយលុបតម្កល់ snapshot តែ។
- ការកែ prefix មិនលុបប្រភពដំបូង ស័រដើម macOS និង Windows; Linux លុប។
- `norm_route` តាម Linux បំបូរ metric `0` ទៅ `1024`។

ជំនួសប្រើវិធីសាស្ត្រ metric បំបូររបស់ Linux ធ្វើឱ្យការប្រកាសតែមួយមានភាពស័រដើមនៅខាងក្រោយទាំងបី; `del_addr` លុបចេញប្រភពដំបូងនៃរូតខ្លាប ស័រដើម Linux និង macOS។ ពេលត្រូវការវិជ្ជមានលុបរូត Linux ត្រឹមត្រូវ ប្រើឧបករណ៍ជំនួសក្នុងតេស្ត mux។

ពេលបើក ពិនិត្យក្រព្ត់ 10 បៃក្បាល header របស់ `vnet_hdr` និងដែនជួរឯកសារ 256 ស័រដើម Linux។ `set_mtu` ប្រឆាំងតម្លៃទាបជាតម្លៃតូចបំផុត IPv6 ឬខ្ពងជា MTU ពេលបើក: វីនដូទទួលត្រូវបានកំណត់នៅពេលបើក ដូចឧបករណ៍ពិត អាចបើកឡើងវិញដើម្បីពង្រីកតែ។

## ការប្រើ

ដំណើរការខាងក្រោមស័រដើម `examples/pair_echo.rs`: បន្ថែមអ៊ីម៉ាសទៅចុងមួយ ផ្ញើកញ្ចប់ IPv6/UDP ពីចុងផ្សេង រួចទទួលនៅចុងផ្សេងនិងអានឡើងវិញផ្ទាំងគ្រប់គ្រង។

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// បង្កើតកញ្ចប់ IPv6/UDP មួយ; ឧបករណ៍ស៊ីមុយអាប់ដ្រា និងបែងចែកតាមក្បាល IPv6 តែ។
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

    // ចុងផ្សេងផ្ញើតាមការ hash បកស្រីអង្គឌី IPv6 ពេលជួរតែមួយ វាត្រូវការរាល់កាលធ្លាក់លើជួរនេះ។
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "ផ្ញើ {sent} កញ្ចប់ ទទួល {got} កញ្ចប់ ទិន្នន័យទីមួយ {} បៃ",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, អ៊ីម៉ាស={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## ចម្រុះ

### `MockTunPair::new`

បង្កើតចុងទាំងពីរតាមការកំណត់។ ការកំណត់មិនត្រឹមត្រូវ ធរណីមាត្រទទួលមិនអាចដាក់ក្នុងក្រុម pool `vnet_hdr` ក្បាល header មិនគ្រប់ 10 បៃ ឬជួរ 0 ឬលើស 256 ត្រឡំកំហុស មិនទុកវត្ថុធាតុបង្កើតតែពាក់កណ្តាល។

### `MockSide`

វាលសាធារណ៍ពីរនៃចុងមួយ: `ctl` ជាផ្ទាំងគ្រប់គ្រង ហើយ `queue_li` ជាជួរតម្រៀបតាម `queue_idx`។

### `MockTunQueue::rx_len`

ត្រឡំចំនួនកញ្ចប់ដែលកំពុងរង់ចាំនៅជួរនេះ។ តេស្តអាចប្រាកដថាជួរមិនទទេមុន `recv_batch` ផ្អាក។

### `QUEUE_CAP`

ភាពសម្បត្តិជួរទទួលតែមួយ គឺ 64 ជានិច្ច។

### `MockTunCtl`

កាត់ `TunCtl` ផ្តល់ `name`, `if_idx`, `mtu`, `set_mtu`, បន្ថែម/លុប/អានឡើងវិញអ៊ីម៉ាស និងរូត រួមទាំង `norm_route`។ បន្ថែម និងលុបជាអ៊ីដេម៉ូរ៉ង់ `sync_addr_li` និង `sync_route_li` អាចរំកិលទៅគោលដៅដោយមិនត្រូវការករណីពិសេស។

## ពឹងផ្អែក

- [itun_trait](https://crates.io/crates/itun_trait): កិច្ចព័ន្ធនៃឧបករណ៍ ជួរ ផ្ទាំងគ្រប់គ្រង និងបណ្តាញវីរទុត។
- [itun_pkt](https://crates.io/crates/itun_pkt): ក្រុម pool ការវិភាគ IPv6 និងការអាប់ដ្រាឈឺ។
- [hio](https://atomgit.com/net3/hio): គន្លឹះឯកតារន៍សម្រាប់ការលើក thread តែមួយដែល `sync` លក្ខណៈផ្តល់។

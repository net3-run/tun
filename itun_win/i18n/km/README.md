# itun_win

ring អង្គចងចាំរួម Wintun របស់ Windows និង backend គ្រប់គ្រងតាម IP Helper។

ផ្ទុក `wintun.dll` តាមថេវិលា ភ្ជាប់ event អានទៅកាន់យន្តការ wait-packet IOCP របស់ `hio` ហើយធ្វើការចម្លងចាំបាច់មួយដងរវាង ring រួម និង packet ក្នុង pool។

control plane ហៅ IP Helper តាម LUID របស់ចំណុចប្រទាក់ កំណត់រចនាសម្ព័ន្ធ MTU បិទការរកឃើញអាសយដ្ឋានស្ទួន និងគ្រប់គ្រងអាសយដ្ឋាន និងផ្លូវ IPv6។

## ការវាយតម្លៃដំណើរការ

${ ./bench.md }

## សមត្ថភាពស្នូល

### ការភ្ជាប់ Wintun តាមថេវិលា

`Wintun` ផ្ទុក library និងញែក entry point ទាំងអស់នៅពេលប្រើលើកដំបូង ដោយ hot path ហៅតែ function pointer ប៉ុណ្ណោះ។

លំដាប់ផ្ទុកលំនាំដើម៖

1. ផ្លូវដែលបានកំណត់ដោយអថេរបរិស្ថាន `ITUN_WINTUN_DLL`។
2. `wintun.dll` ក្នុងថតឯកសារដូចគ្នាជាមួយឯកសារប្រតិបត្តិ។
3. លំដាប់ស្វែងរកលំនាំដើមរបស់ប្រព័ន្ធ។

ជំហានពីរដំបូងត្រូវអនុវត្តមុន ដើម្បីកុំឱ្យធាតុ `PATH` មានចេញចិត្តអាក្រក់ចាប់យក DLL តាមឈ្មោះឯកសារដោយផ្ទាល់; បើត្រូវការជៀសវាងការស្វែងរកលំនាំដើមទាំងស្រុង ការដំឡើងគួរកំណត់អថេរបរិស្ថាន ឬដាក់ DLL នៅជាប់ឯកសារប្រតិបត្តិ។

បើ adapter ដែលមានឈ្មោះដូចគ្នាមានរួចហើយ វានឹងបើកដោយផ្ទាល់ បើមិនដូច្នោះទេ វានឹងបង្កើតថ្មី; GUID របស់ adapter បង្កើតចេញពីឈ្មោះ ដូច្នេះអត្តសញ្ញាណរបស់វានៅថេរបន្ទាប់ពីចាប់ផ្តើមឡើងវិញ។

adapter នីមួយៗរបស់ Wintun មាន ring រួមតែមួយគូប៉ុណ្ណោះ ដូច្នេះមិនថា `queue_cnt` ត្រូវបានកំណត់ប៉ុន្មានទេ វាបើកតែ queue មួយ ហើយស្រទាប់ខាងលើបែងចែកការងារទៅស្នូលច្រើនតាម flow hash។ adapter មួយអនុញ្ញាតឱ្យមាន session តែមួយប៉ុណ្ណោះ ហើយបើ adapter ដែលមានឈ្មោះដូចគ្នាត្រូវបានបើកដោយដំណើរការផ្សេង វានឹងត្រឡប់ `AlreadyExists`។

### ការទទួល packet

`WinTunQueue` យក packet ចេញពី ring ទទួល ញែក និងត្រង IPv6 រួចចម្លងទៅ packet ក្នុង pool បន្ទាប់មកដោះលែង slot ក្នុង ring ភ្លាមៗ។

នៅពេល ring ទទេ វាប្រគល់ read-wait event របស់ session ទៅឱ្យ IOCP wait-packet bridge របស់ `hio` ដោយមិនកាន់កាប់ thread ធ្វើ polling។ synchronous event មិនរាយការណ៍ការផ្តាច់ភ្ជាប់ ឬកំហុសទេ ដូច្នេះការរង់ចាំមានកម្រិតអតិបរមា 1 វិនាទី; ការទទួល packet លើកក្រោយនឹងបម្លែង adapter ដែលបាត់ទៅជា `ERROR_HANDLE_EOF` ហើយមិនជាប់គាំងជាអចិន្ត្រៃយ៍ទេ។

ការទទួល packet ម្តងៗដំណើរការអតិបរមា 64 ជុំ ដើម្បីកុំឱ្យព្យុះត្រងកាន់កាប់ស្នូលទាំងមូល; វារង់ចាំតែនៅពេលជុំនេះមិនទាន់ទទួលបាន packet ប៉ុណ្ណោះ បើទទួលបានហើយ វានឹងត្រឡប់ទៅអ្នកហៅភ្លាមៗ។

### ការផ្ញើ packet

Wintun គ្មាន segmentation ឬ checksum offload ទេ ដូច្នេះមុនផ្ញើ ត្រូវប្រើ `wire_ready` ដើម្បីបំបែក GSO superpacket ទៅជា segment ធម្មតា និងបំពេញ checksum ទាំងអស់។

បន្ទាប់មក កក់ slot ក្នុង ring ផ្ញើសម្រាប់ packet នីមួយៗ ចម្លង payload ហើយដាក់ស្នើ៖

- នៅពេល ring ពេញ វាលះបង់សិទ្ធិដំណើរការជាបណ្តោះអាសន្នពីរបីដងជាមុន ដើម្បីផ្តល់ពេលវេលាឱ្យ thread របស់ adapter បញ្ចេញ packet ឱ្យអស់។
- បើនៅពេញទៀត វារក្សាទុក packet ដែលនៅសល់សម្រាប់ជុំក្រោយ ហើយត្រឡប់ចំនួនដែលបានផ្ញើ។
- packet ដែលមាន payload ទទេត្រូវចាត់ទុកថាបានប្រើប្រាស់រួចដោយផ្ទាល់។

ពេលបរាជ័យ packet ដែលនៅផ្នែកដើម ហើយបាន commit រួច នឹងនៅក្រៅ batch; អ្នកហៅបោះចោល entry ទាំងនោះ ដើម្បីជៀសវាងការសាកល្បងឡើងវិញបង្កឱ្យមានស្ទួន។

### Control plane

`WinTunCtl` ប្រើ LUID របស់ចំណុចប្រទាក់ជាគោលដៅ ដូច្នេះការប្តូរឈ្មោះ adapter មិនបញ្ជូនបន្ត command ទៅចំណុចប្រទាក់ផ្សេងទេ។

ពេលបើក វាកំណត់ row របស់ចំណុចប្រទាក់ជា៖

- `DadTransmits = 0` ដូច្នេះអាសយដ្ឋានដែលបង្កើតថ្មីមិនចាំបាច់រង់ចាំការរកឃើញអាសយដ្ឋានស្ទួនទេ។
- បិទ router advertisement និងការកំណត់រចនាសម្ព័ន្ធ managed/stateful ដើម្បីកុំឱ្យប្រព័ន្ធបញ្ចូលអាសយដ្ឋានដែល tunnel នឹងលុបចោលនៅពេលក្រោយ។
- `NlMtu` ប្រើតម្លៃដែលបានកំណត់រចនាសម្ព័ន្ធ។

snapshot អាសយដ្ឋាន និងផ្លូវត្រូវបានផ្តួចផ្តើមពី kernel នៅពេលបើក ដូច្នេះការបើកឧបករណ៍ឡើងវិញនៅតែមានលក្ខណៈ idempotent៖

- ពេលបន្ថែមអាសយដ្ឋាន បើវាមានរួចហើយប៉ុន្តែ prefix ខុសគ្នា វាអាន row ដែលមានស្រាប់ដើម្បីឱ្យវាធ្វើបច្ចុប្បន្នភាពទៅ prefix ថ្មី។
- ការលុបអាសយដ្ឋានដែលមិនមានត្រូវចាត់ទុកជាជោគជ័យ។
- ផ្លូវត្រូវបានកំណត់គោលដៅតាមចំណុចប្រទាក់ prefix គោលដៅ និង next hop; ដំឡើង និងលុបតែ row on-link ដែលមាន `MIB_IPPROTO_NETMGMT` ប៉ុណ្ណោះ។
- ការលុបផ្លូវផ្ញើចុះក្រោមតែ prefix គោលដៅដែល snapshot បានកត់ត្រាប៉ុណ្ណោះ ដើម្បីកុំឱ្យលុប row ដែលដំណើរការផ្សេងបង្កើតបន្ទាប់ពី `open` ដោយអចេញចិត្ត។
- row ដែលប្រព័ន្ធបង្កើតដោយស្វ័យប្រវត្តិសម្រាប់អាសយដ្ឋានចំណុចប្រទាក់នឹងមិនត្រូវសរសេរជំរុំ ឬលុបចោលទេ។
- row forwarding របស់ Windows គ្មាន field ប្រភពដែលផ្តល់អាទិភាពទេ ដូច្នេះ `pref_src` ចូលរួមតែក្នុងការប្រៀបធៀបភាពខុសគ្នារបស់ cache ប៉ុណ្ណោះ; ចំណែក metric លើ row ដែលមានជម្លោះនឹងត្រូវសរសេរត្រឡប់ជាតម្លៃដែលបានស្នើ។

## ការប្រើប្រាស់

បើកតាមលំដាប់ស្វែងរកលំនាំដើម៖

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

កំណត់ផ្លូវ DLL៖

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // បើផ្លូវមិនមាន ឬមិនអាចផ្ទុក library បាន វាត្រឡប់ LibLoad។
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

ការទទួល និងផ្ញើ packet ដូច backend ផ្សេងៗដែរ៖

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## សិទ្ធិ និងការដំឡើង

ការបង្កើត ឬបើក Wintun adapter ការកំណត់រចនាសម្ព័ន្ធចំណុចប្រទាក់ និងអាសយដ្ឋាន/ផ្លូវ IP Helper ទាំងអស់ត្រូវការសិទ្ធិអ្នកគ្រប់គ្រង។

`wintun.dll` ត្រូវតែដំឡើងជាមួយកម្មវិធី; ការផ្ទុកបរាជ័យត្រឡប់ `Error::LibLoad` ហើយការខ្វះ entry point ត្រឡប់ `Error::Symbol`។ នៅពេលសិទ្ធិមិនគ្រប់គ្រាន់ ស្ថានភាព Win32 ត្រូវបម្លែងទៅជា `TunError::PermissionDenied`។

crate មិនដំឡើងសិទ្ធិដោយខ្លួនវា និងមិនលុបកញ្ចប់ driver ចោលទេ៖ Wintun driver គឺជាធនធានរួមកម្រិតម៉ាស៊ីន ដែលគ្រប់គ្រងដោយអ្នកដំឡើង។

## ចំណុចប្រទាក់

### `itun_win::open`

ផ្ទុក Wintun តាមលំដាប់ស្វែងរកលំនាំដើម បើក ឬបង្កើត adapter ចាប់ផ្តើម session ហើយត្រឡប់ `(WinTunCtl, Vec<WinTunQueue>)`។ វាត្រឡប់កំហុស នៅពេលការកំណត់រចនាសម្ព័ន្ធមិនត្រឹមត្រូវ geometry មិនអាចសមក្នុង block របស់ pool បាន ការផ្ទុក library បរាជ័យ ឬការហៅ Win32 បរាជ័យ។

### `itun_win::open_with_dll`

ដូច `open` ដែរ ប៉ុន្តែផ្ទុក DLL ពីផ្លូវដែលបានបញ្ជាក់ច្បាស់លាស់; បើផ្លូវមិនអាចប្រើបាន វាត្រឡប់ `LibLoad`។

### `DLL_ENV`

ឈ្មោះអថេរបរិស្ថានសម្រាប់បិទបាំងផ្លូវ DLL ដែលមានតម្លៃជា `ITUN_WINTUN_DLL`។

### `WinTunQueue`

អនុវត្ត `TunQueue<Batch = PktBatch>` ដោយ `queue_idx` មានតម្លៃ 0 ជានិច្ច។ ការទទួល packet ចម្លងចូល packet ក្នុង pool ហើយការផ្ញើ packet បំបែក packet រួចសរសេរចូល ring រួម។

### `WinTunCtl`

អនុវត្ត `TunCtl` ដោយផ្តល់ `name` `if_idx` `mtu` `set_mtu` ការបន្ថែម លុប និងអានត្រឡប់អាសយដ្ឋាន និងផ្លូវ។ MTU មិនអាចខ្ពស់ជាងតម្លៃពេលបើកទេ; ការលុបអាសយដ្ឋាន ឬផ្លូវដែលលែងមានត្រូវចាត់ទុកជាជោគជ័យ។

## ភាពអាស្រ័យ

- [itun_trait](https://crates.io/crates/itun_trait)៖ queue control plane និងប្រភេទអាសយដ្ឋាន។
- [itun_pkt](https://crates.io/crates/itun_pkt)៖ pool ការញែក IPv6 និងការបំបែក segment របស់ `wire_ready`។
- [hio](https://atomgit.com/net3/hio)៖ IOCP wait-packet bridge ដែលផ្តល់ដោយលក្ខណៈពិសេស `watch`។
- [windows-sys](https://crates.io/crates/windows-sys)៖ ការផ្ទុក Wintun និងការហៅ IP Helper។

## សេចក្តីលម្អិតអំពីការវាយតម្លៃដំណើរការ

${ ./bench/detail.md }

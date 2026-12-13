# itun_mac

ការបញ្ចូន-ទទួល vector បង់ក្នុង `utun` macOS និង backend បញ្ជា BSD ដើម។

តាមរយៈ system call មួយដងនៃ `recvmsg_x` / `sendmsg_x` របស់ XNU ដើម្បីផ្ទុកកំណត់ 64 បិទតម៉ា ហើយប្រើ `iovec` ពីរក្បាល ដើម្បីបែងចែក header គ្រួសារ protocol ៤ bytes ពី payload IPv6 ដោយរៀងគ្នា។ ផ្លូវទទួលមិនផ្លាស់ទី ហើយមិនសម្អាត payload ទេ។

ផ្នែកបញ្ជាប្រើ `ioctl` របស់ BSD និងបិទតម៉ា routing `PF_ROUTE` ដោយផ្ទាល់ មិនបើកដំណើរការ `ifconfig` ឬ `route` ទេ។

## ការវាយតម្លៃ performance

${ ./bench.md }

## សមត្ថភាពសំខាន់ៗ

### ការបញ្ចូន-ទទួលបង់

control socket `utun` មួយគឺ queue មួយ មិនគិតថា queue ដែលកំណត់មានចំនួនប៉ុន្មានទេ។ ប្រសិនបើត្រូវការ multi-core ក្រាបអង្គភាពខាងលើនឹង fan-out តាម hash នៃ stream លើ queue តែមួយ។

`MacTunQueue` នៅពេលបើក នឹងស្វែងរក symbol ឯកជន `recvmsg_x` និង `sendmsg_x`៖

- ពេល symbol មានផ្ទាល់ ការគ្រប់គ្រងមួយដងអាចផ្លាស់ទីកំណត់ 64 បិទតម៉ា។
- ពេល sandbox លាក់ symbol នឹង auto-fallback ទៅ `recvmsg` / `sendmsg` ម្តងមួយក្នុងមួយបិទតម៉ា។

Slot ទទួលនឹង pre-allocate បិទតម៉ាពី pool។ iovec ទីពីរនិចលភាពទៅ payload បិទតម៉ាផ្ទាល់ iovec ទីមួយនិចលភាពទៅ scratch គ្រួសារ protocol ៤ bytes។ ពេល kernel ផ្ទុករួច នឹង submit ត្រឹមតែ length ពិតប្រាកដ មិន copy ក៏មិន zero-clear ទេ។

ពេលបញ្ចូន គ្រប់ slot នឹង restore លុបតម្កល់គ្រួសារ IPv6 រួចបញ្ចូនដោយ iovec ពីរក្បាល។ Round ទទួលមួយអាច overwrite scratch slots ទាំងនេះ ដូច្នេះព្រឹត្តិការណ៍បញ្ចូន ឯងនឹង write ឡើងវិញរាល់ដង។

Queue ទទេនឹង suspend ដោយរង់ចាំ kqueue readiness នៃ `hio`។ Queue ដែលទើបទទួលបិទតម៉ា នឹង retry រហូតតាមដងមុននឹង suspend។ ប្រសិនបើគ្មាន `hio` នឹង return `NotSupported`។

ប្រវែង frame ដែល slot ទទួលអាចទទួលយក គឺកំណត់ដោយ pool block ដក reserved header និង tail ដោយសារនេះ `mtu_bound` អាចតូចជាង block size។ Frame ដែលលើស limit នឹងមិនត្រូវបានទទួលទេ។

### ផ្នែកបញ្ជា

`MacTunCtl` គ្រប់គ្រង interface បើក-បិទ, MTU, IPv6 address និង routing៖

- Interface flags និង MTU ប្រើ `SIOCGIFFLAGS` / `SIOCSIFMTU`។
- Address ប្រើ `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` ពេលបន្ថែមនឹងមាន `IN6_IFF_NODAD`។
- Routing ប្រើ `RTM_ADD` / `RTM_DELETE` នៅលើ socket `PF_ROUTE`។

ការផ្លាស់ប្តូរ prefix អាទីស គឺលុបរាបចាស់ជាមុនសិនរួចបន្ថែមថ្មី ព្រោះ Darwin ទទួលយក alias ដងទីពីរ ប៉ុន្តែរក្សា old mask។ ការលុប address មិន write មក kernel routing entry ទេ តែ clear ប្រភពដែល pin វា ក្នុង snapshot ប៉ុណ្ណោះ៖ kernel នឹងរក្សា entry នោះ ហើយឱ្យ system ជ្រើសរើសប្រភព address ផ្សេងទៀត ការ write ឡើងវិញអាចធ្វើឱ្យ routing ត្រូវបានលុបចោល។

ពេលផ្លាស់ប្តូរ prefix អាទីស routing ដែល pin វានឹងត្រូវ capture ជាមុនសិន រួច reinstall ពេល address ត្រូវបានដាក់ត្រឡាប់ឡើងវិញ៖

- ការលុបមិនជោគជ័យ៖ snapshot ត្រូវបានផ្លាស់ប្តូរទៅរាបមិនមាន source។
- ការលុបជោគជ័យ ប៉ុន្តែ reinstall ជាមួយ source មិនជោគជ័យ៖ ព្យាយាម reinstall routing មិនមាន source មួយ ដើម្បីជៀសវាង destination គ្មានផ្លូវ (black hole)។ តែពេល fallback នេះក៏មិនជោគជ័យទេ គ្រាន់តែ remove entry នោះពី snapshot។

Routing snapshot រក្សាតែមួយក្នុងមួយ destination prefix ព្រោះ routing socket match តាម destination + mask។ ការបន្ថែមដែលជួប `EEXIST` សម្តីថាមាន routing មួយកំពុងមាន prefix នេះ ប៉ុន្តែមិនធានាថា គឺដោយ handle នេះទេ ដូច្នេះមិន record ក្នុង snapshot។ ការលុបក៏ដូចគ្នា គ្រាន់តែ dispatch destination ដែលត្រូវបាន record ក្នុង snapshot ដើម្បីជៀសវាង ការលុប routing របស់ host ខុស។

## របៀបប្រើ

`utun` មាន kernel បំភ្លាត unit name ដូច្នេះបើក queue ដើម្បីទទួល name មុន រួចបញ្ជូន name, MTU និង upper bound ដែល queue អាចស្រប ទៅផ្នែកបញ្ជា៖

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // ផ្នែកបញ្ជាអនុវត្ត MTU ជាមុន រួចបើកចំហរន្ធអ៊ីនធឺណិត។
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

ការបញ្ចូន-ទទួល មានលក្ខណៈដូចគ្នា ជាមួយ backend ផ្សេងៗ៖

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

## ការអនុញ្ញាត

ការបង្កើត control socket `utun`, ការកែប្រែ interface flags និង MTU, ការបន្ថែម-លុប address និង routing ទាំងអស់ត្រូវការ root permission។

ពេល permission មិនគ្រប់ កំហុសនឹង map ទៅ `TunError::PermissionDenied`។ crate មិន auto-escalate។ ប្រសិនបើត្រូវការដំណើរការជា system service ឬ escalate អាចប្រើ [elev](https://crates.io/crates/elev) ជាមួយ `hot` feature នៃ `itun`។

## ចំណុចប្រឡង

### `MacTunQueue::open`

បើក `utun` queue មួយ តាម `TunCfg`។ ឈ្មោះ ទទេ ឬ `utun` នឹងឱ្យ kernel បំភ្លាត unit។ `utun<N>` រកមើល unit ជាក់លាក់។ បើ configuration មិនត្រឹមត្រូវ, បរិមាណ ទទួល មិនអាចដាក់ ក្នុង pool block ឬ socket កំណត់ មិនជោគជ័យ នឹង return កំហុស។ ការ tune buffer មិនជោគជ័យ មិនរ៉ាត់ ដល់ ការបើក។

### `MacTunQueue::name`

Return interface name ដែល kernel បាន បំភ្លាត។

### `MacTunQueue::mtu_bound`

Return MTU ធំបំផុត ដែលអាច ទទួល បាន ដោយ pool block បច្ចុប្បន្ន និង reserved។ ផ្នែកបញ្ជា ប្រើវា ដើម្បី ប្រឆេត MTU ដែល នឹង ត្រូវ បំបែក ពេល ទទួល។

### `MacTunCtl::open`

បើកផ្នែកបញ្ជា អនុវត្ត MTU រួចបើកចំហរន្ធអ៊ីនធឺណិត។ `max_mtu` ជាទូទៅបញ្ជូន `queue.mtu_bound()`；MTU ទាបជាងតម្លៃអប្បបរមារបស់ IPv6 ត្រឡប់ `InvalidMtu` ខ្ពស់ជាងដែនខាងលើ ត្រឡប់ `NoSpace`។

### ការ អនុវត្ត `TunCtl` របស់ `MacTunCtl`

ផ្តល់ `name`, `if_idx`, `mtu`, `set_mtu`, ការ បន្ថែម-លុប address និង routing ហើយ read-back។ ការ លុប address និង routing ទាំងអស់ ជា idempotent។ Routing match តាម destination។

## ភ្ជាប់ ជាមួយ

- [itun_trait](https://crates.io/crates/itun_trait)៖ Queue, ផ្នែក បញ្ជា និង ប្រភេទ address។
- [itun_pkt](https://crates.io/crates/itun_pkt)៖ Pool, IPv6 parsing, checksum និង segmentation។
- [hio](https://atomgit.com/net3/hio)៖ kqueue readiness wait ដែល `watch` feature ផ្តល់។
- [libc](https://crates.io/crates/libc)៖ Control socket របស់ Darwin, ioctl និង routing បិទតម៉ា។

## លម្អិត ការ វាយតម្លៃ performance

${ ./bench/detail.md }

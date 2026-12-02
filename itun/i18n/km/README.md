# itun

អត្ថបទស្រទះកាត់ កាត់ទំនាក់ទំនងវីនណិច IPv6 ឆ្លងក្នុងផ្សារ ផ្អែកលើ [hio](https://atomgit.com/net3/hio)។

កំបាំងភាពខុសគ្នានៃជួរបង្វ្អប់ Linux, macOS និង Windows ពីកូដជំនួយ ផ្គលជូនវត្ថុឌីជីថលផ្សព្វផ្សាយ និងទទួល ភ្ជាប់ទៅជួរមួយ អាងវត្ថុឌីជីថលមួយជួរ ការគ្រប់គ្រងអាសយដ្ឋាន និងផ្លូវពេលដំណើរការ ព្រមទាំងសមត្ថភាពកាត់ទំនាក់ទំនងវីនណិចមួយ ដឹកនាំបណ្តាញវីនណិចច្រើន។

ការរៀបរាប់បណ្តាញ ចង្ក្រា និងប្រតិបត្តិការផ្ទេរ គ្រាន់តែពឹងផ្អែកលើ crate នេះ មិនចាំបាច់ជ្រើសរើសក្រោយផ្សារទេ។

## ការវាយតម្លៃប្រតិទ្បាប

${ ./bench.md }

## រចនាសម្ព័ន្ធម៉ោដូល

- [itun_trait](https://crates.io/crates/itun_trait)៖ការគ្រប់គ្រងឧបករណ៍ IPv6 ការផ្លាស់ប្តូរអាសយដ្ឋាន/ផ្លូវស្វ័យប្រវត្តិ កិច្ចព្រមព្រៀង ឥតកំណត់ពេល `TunQueue` និង `Vnet`។
- [itun_pkt](https://crates.io/crates/itun_pkt)៖`PktPool` មួយជួរ គ្មាន zero-fill (តាមលំនាំដើម រក្សាព្រំខាងទៀង 128 បាយត និងព្រំខាងចុង 32 បាយត) ការបកស្រាយ និងពិលត្បាង IPv6 ផលបូកស្លេដ RFC 1071 និងម៉ាស៊ីន GRO/GSO។
- [itun_linux](https://crates.io/crates/itun_linux)៖`IFF_MULTI_QUEUE` ស្តង់អ្នកដំណើរការឯករាជ្យមួយជួរមួយ `IFF_VNET_HDR` ការដកដង GSO/GRO តាម TCP/UDP `AF_NETLINK` ការគ្រប់គ្រង និង `IFA_F_NODAD`។
- [itun_mac](https://crates.io/crates/itun_mac)៖`utun` ធ្វើការជាមួយ `recvmsg_x` / `sendmsg_x` ការផ្សព្វផ្សាយ និងទទួលវ៉ិចត័រជាបិចជាបាច់ និង BSD `ioctl` / `PF_ROUTE`។
- [itun_win](https://crates.io/crates/itun_win)៖វដ្ធានហ្គីមេមរួម Wintun ភ្ជាប់ IOCP រង់ចាំវត្ថុឌីជីថល IP Helper កំណត់ `DadTransmits = 0`។
- [itun_mock](https://crates.io/crates/itun_mock)៖កាត់ទំនាក់ទំនងបិមាឌស្មើរក្នុង មានលក្ខណៈកំណត់ គ្មានសិទ្ធិពិសេស។
- [itun_mux](https://crates.io/crates/itun_mux)៖តារាងពិនិត្យការដងគ្នា ការបង្កើនជាកម្រិតក្តៅតូចបំផុត និងកែវចែកស្តម្ភកាសប៉ិចមួយជួរ (តាមលំនាំដើម បើកគ្រប់ដងជាមួយ feature `mux`)។
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)៖ការដំឡើងសិទ្ធិ និងសេវាកម្មប្រព័ន្ធ ឆ្លងក្នុងផ្សារ ការគ្រប់គ្រងអាប់ដេតកក់ដោយក្តៅសម្រាប់អត្ថបទរស់ និងឯកសារដំណើរការ ការបង្រៀនចាស់ ឥតកំណត់ពេល (បើកជាមួយ feature `hot`)។

ក្រោយផ្សារ ជ្រើសរើសដោយ alias ប្រព្រឹត្តវាយ `PlatCtl` ឬ `PlatQueue` ឬ `open_plat` ផ្លូវវត្ថុឌីថល និងផ្លូវគ្រប់គ្រង គ្មាន `dyn` dispatch ទេ។

## ទំនាក់ទំនងជាមួយ hio

រណាតែម ផ្លូវ និងការដ្តើរគីរ ត្រូវបានបញ្ចូលក្នុង [hio](https://atomgit.com/net3/hio) ការចែកចាយវត្ថុឌីថល ត្រូវបានបញ្ចូលក្នុង [hio_buf](https://crates.io/crates/hio_buf)។

crate នេះ បើក feature `chan` និង `signal` របស់ hio៖

- `CtlHandle` ប្រើផ្លូវ MPMC គ្មាន lock និងឯកតាឆ្លើយតបមួយដងរបស់ `hio::chan` ដើម្បីផ្ញើមេរៀនគ្រប់គ្រងពីជួរណាមួយទៅជួរឧបករណ៍។
- `stop::ctrl_c` ប្រើការសង្កេតផ្អាកមួយដងរបស់ `hio::signal` រួមប្រើ latch តែមួយជាមួយក្រោយផ្សារគីរដំណើរការ។

ក្រោយផ្សារ បើក feature `watch` រៀងរាល់ ប្រើ `hio::watch::wait_raw_fd` រង់ចាំ ពិរច្ឆេត TUN ស្រកុតគ្រប់គ្រង ឬព្រឹត្តិការណ៍ Wintun ស្រេច មិន poll ទទេទេ។

កូដជំនួយ ពឹងផ្អែកតែលើ `itun` មិនចាំបាច់ជ្រើសរើស ឬកំណត់ driver ផ្សារ hio ដោយផ្ទាល់ទេ។

## របៀបដំណើរការ

`run_pinned` ទទួល `&TunCfg` និង closure មួយ "បង្កើតបណ្តាញវីនណិចតាម index"៖`serve_local` ទទួលស្រទាប់ដែលបើករួចហើយ ផ្នែកគ្រប់គ្រង អាងវត្ថុឌីថល និងបណ្តាញវីនណិចមួយ។

### `serve_local`

thread បច្ចុប្បន្ន ដូរឯកស្រទាប់មួយ ផ្សព្វផ្សាយ និងទទួល ចុះឥតជាវត្ថុឌីថលតែមួយ សាកសមសម្រាប់ forwarding មួយជួរ ការពិសោធន ឬឋានភាពដែល caller គ្រប់គ្រង thread ដោយខ្លួនឯង។

ផ្លូវគ្រប់គ្រង ដំណើរការព្រមគ្នានៅលើជួរតែមួយ ដូច្នេះមេរៀនគ្រប់គ្រង ដែលផ្ញើពីកន្លែងស្រាប់ ឬពីជួរផ្សេង គឺអាច ជេង ឡើង បាន មិនពឹងលើការ poll តាមពេលវេលាទេ។

### `run_pinned`

ដំណើរការភ្ជាប់ជួរតាម `queue_cnt`។ បណ្តាញវីនណិចនីមួយៗ ត្រូវបានបង្កើតដោយ closure តាម index។ Closure នឹងត្រូវបានហៅពីរដង៖មុនពេលបើកឧបករណ៍ គឺអានតែ `Vnet::spec` ដើម្បីបដិសេធធីតម្លងដែលតូចពេក បន្ទាប់មក បង្កើតឯកតាដែលដំណើរការពិតប្រាកដនៅលើជួរនោះ។ អ្នកសាងចង មិនអាចប្រើធនធានដូរឯកទេ ព្រោះឯកតាសង្កេត នឹងត្រូវបានបោះចោលភ្លាម។

ទំនាក់ទំនងរវាង ចំនួនស្រទាប់ និងចំនួនជួរ៖

- ពេលដែល ចំនួនស្រទាប់ពីក្រោយ មានតម្លៃស្មើ ចំនួនជួរ មួយជួរ នឹងដូរ ឯកស្រទាប់មួយ ដើម្បីដំណើរការឧបករណ៍ ដោយផ្ទាល់។
- ពេលក្រោយបង្កើតស្រទាប់តែមួយ (`utun`, Wintun) ជួរលេខ 0 នឹងកាន់ឧបករណ៍ ហើយ fan-out វត្ថុឌីថល ទៅជួរផ្សេង តាម hash របស់ flow។
- ចំនួនស្រទាប់ ដែលមិនមែនស្មើ ចំនួនជួរ មិនមែន 1 ទេ (០ ឬច្រើនជាងមួយ ប៉ុន្តែមិនស្មើ ចំនួនជួរ) ត្រូវបានចាត់ទុកថា ក្រោយ មិនគាំទ្រ គឺ បង្ហាញកំហុស ដោយផ្ទាល់ មិន split ស្រទាប់នៅសល់ ឱ្យជួរច្រើនទេ។

គន្លឹះ routing របស់ fan-out គឺ hash 五元组 (5-tuple) តែម្ខាង ទិសទាំងពីរនៃ connection តែមួយ នឹងធ្លាក់ទៅជួរផ្សេងគ្នា ដូច្នេះ ព័ត៌មាន flow នីមួយៗ ត្រូវដាក់ឱ្យខុសគ្នា តាមទិស។

ពេល បំណែង របស់ fan-out ពេញ ត្រូវព្រម វត្ថុឌីថល ដូចកាត់ទំនាក់ទំនង មិន block ជួរគ្រប់គ្រងទេ។ ការឆ្លើយតបឡើងលើ រាល់បិច បំផុតយកតាម `64 - 64/(ចំនួនជួរ+1)` ដើម្បីទុកកន្លែង ឱ្យ ផ្លូវចេញ របស់ជួរខ្លួនឯង។

ផ្លូវចេញរបស់ ភ្ជាប់ផ្ទាល់ ជួរ owner fan-out និងជួរដំណើរការ គឺ poll រួមគ្នា ជាមួយ ការទទួលវត្ថុឌីថល/ចុះក្រោម៖ពេល `poll_tun_tx` មាន `Pending` យូរ អាចទទួលវត្ថុឌីថល និងឆ្លើយតបការផ្អាក បាន វាត្រូវតែ អាច cancel បាន។ បន្ទាប់ពី ត្រឡប់មក `Ok(0)` ត្រូវរង់ចាំ ការទទួលវត្ថុឌីថល ការឆ្លើយតប ឬព្រឹត្តិការណ៍ចុះក្រោម មុននឹង poll ម្តងទៀត។

### ការពិនិត្យធីតម្លង

ធីតម្លង buffer ទទួលវត្ថុឌីថល កំណត់ដោយ `TunCfg` ខណៈ `Vnet::spec` អាចតម្រូវតិចជាងនេះប៉ុណ្ណោះ។ ពេល ព្រំខាងទៀង ព្រំខាងចុង ឬ MTU លើស តម្លៃកំណត់ `run_pinned` នឹងបដិសេធ បណ្តាញនោះ មុនពេលបើកឧបករណ៍ មិនឱ្យវា បិចឆ្ងាយជាង ការសន្យា។

`serve_local` មិនអាចទាញបាន `TunCfg` ការប្រៀបធៀបនេះ ជារក្សាររបស់ caller។

### ការផ្អាក និងកំហុស

ជួរណាមួយ បញ្ចប់ (កំហុស ឬ stop) នឹង broadcast ការផ្អាក ទៅជួរផ្សេងទៀត ទាំង ភ្ជាប់ផ្ទាល់ និង fan-out មានចរមន្តស្មើគ្នា។

ពេល ទាំងអស់ បញ្ចប់ ត្រឡប់មក កំហុស របស់ជួរដែល មាន index តូចបំផុត ដែលបរាជ័យ មិនមែន ដែល មុនជាងគេតាមពេលវេលាទេ `Closed` គ្រាន់ជា fallback បើមានកំហុសពិត ត្រឡប់មកកំហុសពិត។

`run_pinned` មិនមាន ពាក្យ ផ្អាក ដោយខ្លួនឯង ប្រភព stop មិនបញ្ចប់កើត ដូច្នេះអាចបញ្ចប់តែដោយកំហុស។ បើចង់ ផ្អាក ដ៏ស្អាត ប្រើ `run_pinned_with_stop` បញ្ចប់រួច រាល់ជួរ ធ្វើ `on_detach` ធម្មតា ហើយត្រឡប់មក `Ok(())`។

## ការផ្អាកដ៏ស្អាត

`run_pinned_with_stop` ទទួល factory ផ្អាកមួយ។ Factory ហៅ រាល់ជួរមួយដង ប៉ុន្តែ ពេល **ណាមួយ** future បញ្ចប់ runner នឹង broadcast ព្រឹត្តិការណ៍ ផ្អាក ទៅជួរផ្សេង `Notify::notify_one` មាន ព័ត៌មានរក្សាទុក គ្រប់គ្រាន់ ដើម្បីគ្របដណ្តប់ ពេលវេលា "មិនទាន់ poll" រឿង `notify_waiters` នឹងបាត់ព្រឹត្តិការណ៍ ពេលគ្មានអ្នករង់ចាំ។

`itun::stop::ctrl_c` បញ្ចប់ ពេល Ctrl+C ដំបូង ឆ្លើយតប `SIGTERM` ព្រមគ្នានៅលើ Unix។ វាត្រូវ poll ដំបូង នៅក្នុង រណាតែម hio ទើប រៀបការ បើក។ ក្រោយ ដែលមិនអាច រៀបការ បើក គីរ នឹង make future pending រត់តរចង់ ដើម្បីរក្សាឧបករណ៍ ដំណើរការ មិន ឱ្យ គ្រឿង គីរ បរាជ័យ ក្លាយជា ផ្អាក ពិលឺត។

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // factory ហៅ រាល់ជួរមួយដង ពេល ណាមួយ future បញ្ចប់ ទាំងអស់ ជួរ នឹងត្រូវបាន ផ្អាក។
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

ផ្នែកគ្រប់គ្រង មានតែនៅ ជួរដែល កាន់ ដៃកាន់ គ្រប់គ្រង។ ជួរនោះ នឹង ដំណើរការ មេរៀន ជារៀងរាល់ ទៅដល់ `on_detach` របស់ ជួរផ្សេងទៀត បញ្ចប់ ការរង់ចាំ ចុងបិទ មាន ពេល 5 វិនាទី ដូច្នេះ រាល់ជួរ អាច សម្អាត អាសយដ្ឋាន និងផ្លូវ នៅក្នុង detach។ ប៉ុន្តែ ការត្រឡប់ របស់ការហៅ ព្យោងពឹងលើ ថា ពពួក future របស់ជួរ បានបញ្ចប់ឬទេ បើបណ្តាញ មិន ត្រឡប់មក ទេ នឹងមិន ព្យោង បញ្ចប់ កំហុស។

`serve_local` ក៏ ទទួល `stop` future ផងដែរ។ ឧទាហរណ៍ ពេញលេញ ការសាកល្បង ផ្អាក ក្នុងស្រុក មើល `examples/ctrl_c.rs`។

ពេល ត្រូវ poll នៅក្នុង វត្ថុឌីជីថល រូបភាព មិនរង់ចាំ future ប្រើ `CtrlC` latch របស់ [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)៖

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // រៀបការ បើក Ctrl+C និង Unix SIGTERM នៅក្នុង រណាតែម hio។
  if !sig.watch_shutdown() {
    // Thread បច្ចុប្បន្ន មិននៅក្នុង រណាតែម hio គីរ មិនទាន់ រៀបការ។
    return;
  }
  loop {
    // រូបភាព មួយកុំរឿង រាល់កុំរឿង អាន អាតូម តែមួយដង មិនបង្កើត future។
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` និង `hio_ctrl_c` ប្រើ ក្រោយ គីរ តែមួយ។ បើមិន ហៅ `watch` / `watch_shutdown` ទេ ការកាន់ latch ខ្លួនឯង មិន ដំឡើង កម្មវិធី ដំណើរការ ក៏មិន បង្ក ផលប៉ះពាល់ ជា ពិភពលោក ផងដែរ។

## ការគ្រប់គ្រងស្វ័យប្រវត្តិ

ច្បាស្ទ រាល់ ឯកតា នឹង ប្រគល់ `CtlHandle` អាច clone ទៅ បណ្តាញវីនណិច។ ការងារ ចុះក្រោម អាច ដំឡើង ឬលុប អាសយដ្ឋាន និងផ្លូវ IPv6 វីនណិច ពេល ឧបករណ៍ ដំណើរការ ឬកែ ទំហំ MTU។

ដៃកាន់ ផ្ញើ មេរៀនមួយ ហើយរង់ចាំ ជួរគ្រប់គ្រង អនុវត្ត៖ទាំងអស់ គ្មាន lock មេរៀន ត្រូវបាន move មិន copy ស្រទាប់ ត្រូវបាន ចែក ពេល ពង្រីក ប៉ុណ្ណោះ។

- ដៃកាន់ ដែលបង្កើតសម្រាប់ ដំណើរការ ដែលបញ្ចប់រួចហើយ នឹងត្រឡប់មក `Closed` ភ្លាម។
- ដៃកាន់ ដែលបង្កើត ពេល មិនមាន runner កាន់ សេវាគ្រប់គ្រង នឹងរង់ចាំ ដំណើរការ បន្ទាប់ ព្រោះ នោះ ជាពេល ដែល ជួរគ្រប់គ្រង មាន និង ដំណើរការ មេរៀន។
- សេវាគ្រប់គ្រង នៅពេល ដំណើរការ បញ្ចប់ នឹងបិទ មន្តសម័យ បច្ចុប្បន្ន ហើយបើក មន្តសម័យថ្មី ទទេ ដូច្នេះ ការផ្ញើ ដែលយឺត នៅក្នុង race condition ក៏ នឹងទទួលបាន `Closed` ដែរ មិនរង់ចាំ រត់តរចង់ទេ។

## ការបង្ហាញ ការប្រើ

### បណ្តាញវីនណិច កំណត់ខ្លួន និង ការគ្រប់គ្រង ស្វ័យប្រវត្តិ

អនុវត្ត `Vnet` ដើម្បី ដំណើរការ វត្ថុឌីថល IPv6 ពី ជួរបង្វ្អប់ និង តាមរយៈ `CtlSink` ដើម្បី ដំឡើង ឬលុប អាសយដ្ឋាន ផ្លូវ ឬកែ MTU ពេលដំណើរការ៖

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // ពេល ភ្ជាប់ រៀបសរសេរ អាសយដ្ឋាន IPv6 វីនណិច ដំបូង។
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // បន្ថែម សញ្ញា កែប្រែ នៅតាម ព្រំខាងចុង ដែលរក្សាទុក នៅកន្លែងស្រាប់ មិនចាំបាច់ ផ្ទេរ ទិន្នន័យ ផ្ទុកទេ។
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // វត្ថុឌីថល ដំបូង ដំឡើង អាសយដ្ឋាន ផ្លូវ និងកែ MTU ម្តងទៀត បិច បន្ទាប់ មិន រៀបចំ ប្រព័ន្ធ ម្តងទៀតទេ។
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

ឧទាហរណ៍ ពេញលេញ ដែលអាចដំណើរការ មើល `examples/echo_mock.rs`។

### ការដំណើរការ ក្នុងស្រុក

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` ស្ថិតនៅ `itun::mock` មិន បាន re-export នៅ ឫស crate `CtlServer` `serve_local` `run_pinned_with_stop` ត្រូវបាន import ដោយផ្ទាល់ពី ឫស `itun`។

### បណ្តាញវីនណិច ច្រើន រួម ស្រទាប់ ទំនាក់ទំនង មួយ រើចែក

ម៉ោដូល `mux` ដែលបើកតាមលំនាំដើម ប្រើ `ClaimTable` ពិនិត្យ ការដងគ្នា នៃ prefix និង ផ្ញើ ការបង្កើន គ្រប់គ្រង តូចបំផុត តាមរយៈ `MuxRouter` ចែកបែង តាម កាសប៉ិច flow ទៅ បណ្តាញវីនណិច ត្រូវគ្នា៖

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // ប៉ារ៉ាម៉ែត ទី៣ គឺ MTU របស់ឧបករណ៍ ខ្លួនឯង ពេល បណ្តាញ ដែលប្រកាស MTU ចុងក្រោយ ចេញ ប្រើវា ដើម្បី កែសម្រួល។
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

ឧទាហរណ៍ ពេញលេញ មើល `examples/mux_demo.rs`។

## ច្បាស្ទ

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

ដំណើរការ ស្រទាប់មួយ និង បណ្តាញវីនណិចមួយ នៅលើ ជួរ បច្ចុប្បន្ន។ មុន ពិនិត្យ ថា `Vnet::spec` អាច ដាក់ស្ថិត ក្នុង បិច អាង ក្រោយ ភ្ជាប់ បណ្តាញ ផ្សព្វផ្សាយ ទទួល ចុះឥត ពេល ផ្អាក ឬកំហុស ធ្វើ `on_detach`។ បរាជ័យ វត្ថុឌីថល បាន រាយការណ៍ មុន បើមិនមែន រាយការណ៍ បរាជ័យ ដកចេញ។

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

ដំណើរការ ភ្ជាប់ជួរតាម `queue_cnt` រាល់ជួរ មាន បណ្តាញវីនណិច មួយ។ `Placement` ជ្រើសរើស CPU តាមលំនាំដើម មានការពិចិត្រ ជួរ ប្រាស្រាម ពិត។ ពេលគ្មាន ប្រភព ផ្អាក អាច ត្រឡប់មក តែពេល ឧបករណ៍ កំហុស ឬ ជួរ ដំណើរការ fan-out បញ្ចប់។

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

ស្រដៀង `run_pinned` ប៉ុន្តែ រាល់ជួរ ទទួល stop future មួយ ពេល ណាមួយ បញ្ចប់ នឹង broadcast ផ្អាក ហើយបញ្ចប់ ដោយ `Ok(())`។ ចំនួនជួរ topology និង ធីតម្លង នឹងត្រូវបាន ពិនិត្យ មុនពេលបើកឧបករណ៍។

### `CtlServer::new`

រៀបចំ ដៃកាន់ គ្រប់គ្រង ឧបករណ៍ ដែលបើករួចហើយ ជា កំណត់ពេល។ រាល់ជួរ ឧបករណ៍ គួរមាន ឯកតា សេវា តែមួយប៉ុណ្ណោះ។

### `CtlServer::handle`

បង្កើត `CtlHandle` ដែលតម្រា មន្តសម័យ គ្រប់គ្រង បច្ចុប្បន្ន។ បន្ទាប់ពី ដំណើរការ បញ្ចប់ ដៃកាន់ នឹងត្រឡប់មក `Closed` ពេល ផ្ញើ មេរៀន ដៃកាន់ ដែលបង្កើត មុន ដំណើរការ រង់ចាំ ដំណើរការ បន្ទាប់។

### `CtlServer::ctl`

រក្សាព្យាជ្រ ដៃកាន់ ឧបករណ៍ កំណត់ពេល ដែល កាន់ ដោយ សេវា អាចប្រើ កំណត់ មុន ដំណើរការ ឬ អាន ត្រឡប់ ក្រោយ ដំណើរការ។

### `CtlHandle`

អនុវត្ត `CtlSink` `'static + Send + Sync + Clone`។ `submit` ផ្ញើ `CtlCmd` ទៅ ស្រទាប់ គ្មាន lock ហើយ បញ្ចប់ ពេល ជួរគ្រប់គ្រង អនុវត្ត រួច វិធី រហ័ស របស់ អាសយដ្ឋាន ផ្លូវ និង MTU ត្រូវបាន ផ្គតផ្គង់ ដោយ `CtlSink`។

### `stop::ctrl_c`

រង់ចាំ Ctrl+C ដំបូង នៅលើ Unix រង់ចាំ `SIGTERM` ព្រមគ្នា។ ប្រើជា factory របស់ `run_pinned_with_stop` ឬ stop future របស់ `serve_local`។ ពេលគ្មាន ក្រោយ គីរ ដែលអាចប្រើ ឬ pending រត់តរចង់។

### `open_plat`

បើកឧបករណ៍ តាម ផ្សារ គោលដៅ និង ត្រឡប់មក `(PlatCtl, Vec<PlatQueue>)`។ Linux នឹង ដកចេញ ច្បាស្ទ បើក macOS បើក ឯកស្រទាប់ មុន បង្កើត ផ្នែកគ្រប់គ្រង តាម ឈ្មោះ Windows បើក ឬបង្កើត អង្គភាព Wintun និង ដំណើរការ។

### `PlatCtl` / `PlatQueue`

ប្រភេទ ដៃកាន់ គ្រប់គ្រង និង ស្រទាប់ ផ្សារ ដែលជ្រើសរើស ពេលប្រព្រឹត្តវាយ៖Linux គឺ `LinuxTunCtl` / `LinuxTunQueue` macOS គឺ `MacTunCtl` / `MacTunQueue` Windows គឺ `WinTunCtl` / `WinTunQueue`។ ទាំងពីរ អនុវត្ត `TunCtl` និង `TunQueue<Batch = PktBatch>` រៀងរាល់។

### `Error`

កំហុស ស្រទះកាត់៖`Tun(TunError)` បញ្ជូន កិច្ចព្រមព្រៀង បរាជ័យ `Io(std::io::Error)` បញ្ជូន កំហុស ស្វ័យប្រវត្តិ ឬប្រព័ន្ធប្រតិបត្តិការ របស់ ឧបករណ៍។

### `Result`

`Result<T>` គឺ alias របស់ `std::result::Result<T, Error>` `serve_local` `run_pinned` និង `run_pinned_with_stop` ប្រើវា។

## លក្ខណៈ ដែលអាចជ្រើសរើស

- `mux` (តាមលំនាំដើម)៖re-export `itun_mux` ជា `itun::mux` ប្រើ កាត់ទំនាក់ទំនងមួយ ដឹកនាំ បណ្តាញវីនណិច ច្រើន។
- `mock`៖re-export `itun_mock` ជា `itun::mock` ផ្គតផ្គង់ ឧបករណ៍ ពិសោធន គ្មាន  សិទ្ធិពិសេស។ `MockTunPair` អាច import តែពី ទីនេះ។
- `hot`៖re-export `elev` ដូចស្រាប់ បង្វ្ត `hotup` ជា `itun::hot` បង្វ្ត `hotup::abi` ជា `itun::abi` សម្រាប់ ការដំឡើងសិទ្ធិ សេវាកម្ម ប្រព័ន្ធ អត្ថបទរស់ និង ឯកសារដំណើរការ អាប់ដេតកក់ដោយក្តៅ។
- `full`៖បើក `mux`，`hot` និង `mock` ព្រមគ្នា។

## លម្អិត ការវាយតម្លៃ ប្រតិទ្បាប

${ ./bench/detail.md }

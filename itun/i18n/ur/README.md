# itun

[hio](https://atomgit.com/net3/hio) پر مبنی کراس پلیٹ فارم IPv6 وائرل نیٹ ورک کارڈ فاسیڈ لائبریری۔

بزنس کوڈ کو Linux، macOS اور Windows کے کونول انٹرفیس کے فرق سے پرہیز کراتی ہے، اور کور سے بائنڈ کردہ بھیج/لیں لوپ، سنگل کور پیکیٹ پول، رن ٹائم ایڈریس اور راؤٹ کنٹرول، اور ایک وائرل نیٹ ورک کارڈ پر متعدد وائرل نیٹ ورکس سنبھالنے کی صلاحیت فراہم کرتی ہے۔

نیٹ ورک、ٹنل اور ٹرانسمیشن پروٹوکول کے اطلاق کے لیے صرف اس crate پر انحصار کافی ہے، پلیٹ فارم بیک اینڈ کا براہِ راست انتخاب ضروری نہیں۔

## کارکردگی کا جائزہ

${ ./bench.md }

## ماڈیول کا ڈھانچہ

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 ڈیوائس کنٹرول، ڈائنامک ایڈریس/راؤٹ تبدیلی، `TunQueue` اور `Vnet` اسیںکرونس معاہدے۔
- [itun_pkt](https://crates.io/crates/itun_pkt): زیرو کلیرنگ سنگل کور `PktPool` (ڈیفالٹ 128 بائٹ ہیڈر ریزرو اور 32 بائٹ ٹیل ریزرو)، IPv6 پارسنگ/فلٹرنگ، RFC 1071 چیک سم اور GRO/GSO انجن۔
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` فی کور آزاد قطار، `IFF_VNET_HDR` TCP/UDP GSO/GRO آف لوڈ، `AF_NETLINK` کنٹرول اور `IFA_F_NODAD`۔
- [itun_mac](https://crates.io/crates/itun_mac): `utun` کے ساتھ `recvmsg_x` / `sendmsg_x` بیچ ویکٹرائل آئی/او اور BSD `ioctl` / `PF_ROUTE`۔
- [itun_win](https://crates.io/crates/itun_win): Wintun شیئرڈ میموری رینگ جو IOCP سے جڑ کر پیکیٹس کا انتظار کرتی ہے، IP Helper میں `DadTransmits = 0` سیٹڈ۔
- [itun_mock](https://crates.io/crates/itun_mock): بغیر پریویلیجز کے دینیاری بائی ڈائریکشنل ماک نیٹ ورک کارڈ۔
- [itun_mux](https://crates.io/crates/itun_mux): پریفiks اوورلیپ ویلیڈیشن ٹیبل، کم از کم کنٹرول ڈیلٹا اور سنگل کور فلو کیش ڈی مولیکس (ڈیفالٹ طور پر `mux` فیچر کے ساتھ این ابلڈ)۔
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): کراس پلیٹ فارم پریویلیج اسکالیشن اور سسٹم سروسز، ڈائنامک لائبریریز اور ایکسیکیٹبل فائلز کی ہاٹ اپ گریڈ نگرانی پرانے ورژنز کا اسیںکرونس ری کلیمیشن (`hot` فیچر کے ساتھ این ابلڈ)۔

پلیٹ فارم بیک اینڈس کو کمپائل ٹائم ایلیاسز `PlatCtl`، `PlatQueue`، `open_plat` کے ذریعے منتخب کیا جاتا ہے؛ نہ پیکیٹ پاتھ میں نہ کنٹرول پاتھ میں `dyn` ڈسپچ ہے۔

## hio سے تعلق

رانتائم، چینلز اور سیگنل پراسنگ [hio](https://atomgit.com/net3/hio) میں یکجہت ہو چکی ہے؛ پیکیٹ بلاک ایلوکیشن [hio_buf](https://crates.io/crates/hio_buf) میں یکجہت ہو چکی ہے۔

یہ crate hio کے `chan` اور `signal` فیچرز کھولتا ہے:

- `CtlHandle` `hio::chan` کے لوک فری MPMC چینل اور ون شاٹ ری پلائی یونٹس کا استعمال کرتا ہے تاکہ کنٹرول حکم کو کسی بھی کور سے ڈیوائس کور تک پہنچایا جا سکے۔
- `stop::ctrl_c` `hio::signal` کے ون شاٹ شاٹ ڈاؤن اوبزیوریشن کا استعمال کرتا ہے اور پروسیس سیگنل بیک اینڈ کے ساتھ وہی لیتھ شیئر کرتا ہے۔

ہر پلیٹ فارم بیک اینڈ `watch` فیچر کھولتا ہے اور `hio::watch::wait_raw_fd` سے TUN ڈیسکرپٹر، کنٹرول سوکیٹ یا Wintun ایونٹ کی تیاری کا انتظار کرتا ہے، بغیر بزی پولنگ کے۔

بزنس کوڈ صرف `itun` پر انحصار کرتا ہے؛ hio کے پلیٹ فارم ڈرائیویں کا براہِ راست انتخاب یا کنفیگ ضروری نہیں۔

## چلانے کے طریقے

`run_pinned` کو `&TunCfg` اور ایک کلوزر لیا جاتا ہے جو انڈیکس سے وائرل نیٹ ورک بناتا ہے؛ `serve_local` کو پہلے سے کھلی قطار، کنٹرول پلین، پیکیٹ پول اور ایک وائرل نیٹ ورک دیا جاتا ہے۔

### `serve_local`

موجودہ تھریڈ ایک قطار کو مکمل طور پر حاصل کرتا ہے؛ بھیجنا اور لینا ایک ہی پول سائیکل میں آلوپڈیٹڈ ہوتے ہیں، جو سنگل کور فارورڈنگ، ٹیسٹنگ یا کالر کے ذریعے تھریڈز کے خود مینیجمنٹ کے لیے موزوں ہے۔

کنٹرول چینل اسی کور پر متوازی طور پر ڈرائیو ہوتا ہے، اس لیے مقامی یا کراس کور سبمٹ شدہ کنٹرول حکم کنٹرول کور کو جگا سکتے ہیں، بغیر طے شدہ وقت کی پولنگ کے۔

### `run_pinned`

`queue_cnt` کے مطابق کورز بائنڈ کر کے چلتا ہے۔ ہر کور کا وائرل نیٹ ورک کلوزر انڈیکس سے بناتا ہے؛ کلوزر دو بار بل ہوگا：ڈیوائس کھولنے سے پہلے صرف `Vnet::spec` پڑھا جاتا ہے تاکہ فٹ نہ آنے والی جیومیٹری رد کی جا سکے، پھر اسی کور پر حقیقی چلتا ہوا انسٹنس بنایا جاتا ہے۔ کنسٹرکٹر کو خصوصی وسائل حاصل کرنے سے پرہیز کرنا چاہیے، کیونکہ پروب انسٹنس فوری طور پر خارج کر دیا جاتا ہے۔

قطاروں کی تعداد اور کورز کی تعداد کا تعلق:

- جب بیک اینڈ کورز جتنی قطاریں لوٹاتا ہے، ہر کور ایک قطار کو مکمل طور پر حاصل کرتا ہے اور ڈیوائس کو براہِ راست ڈرائیو کرتا ہے۔
- جب بیک اینڈ صرف ایک قطار دیکھاتا ہے (`utun`، Wintun)، کور نمبر 0 ڈیوائس پر قبضہ رکھتا ہے اور فلو ہیش کے ذریعے پیکیٹس کو باقی کورز پر فین آؤٹ کرتا ہے۔
- قطاروں کی تعداد نہ کورز کی تعداد ہو نہ 1 (یا 0، یا ایک سے زیادہ لیکن کورز کی تعداد کے برابر نہ ہو) تو اسے بیک اینڈ کے زیرِ حمایت نہ ہونا سمجھا جاتا ہے، براہِ راست ایرر دیا جاتا ہے، اور باقی قطاریں متعدد کورز پر مجبوری سے بانٹیں نہیں۔

فین آؤٹ کا راؤٹنگ کلِ ایکو اینڈ ڈائریکشنل پانچ ٹیپل ہیش ہے؛ ایک ہی کنکشن کے دونوں سمتیں مختلف کورز پر پڑتی ہیں، اس لیے فی فلو اسٹیٹ کو سمت کے لحاظ سے الگ رکھنا ہوگا۔

فین آؤٹ لینک کا چینل بھر جائے تو نیٹ ورک کارڈ کی طرح پیکیٹ ڈراپ کر دیا جاتا ہے، کنٹرول کور بلاک نہیں ہوتا۔ اپ اسٹریم ری پلائی فی بیچ زیادہ سے زیادہ `64 - 64/(کورز+1)` جگہ لیتا ہے، تاکہ مقامی کور کے اپنے آئیگز کے لیے جگہ رہے۔

ڈائریکٹ، فین آؤٹ آونر اور ورکر کورز کے آئیگزز سب لین/ڈاؤن اسٹریم کے ساتھ متوازی پول ہوتے ہیں: `poll_tun_tx` طویل عرصہ تک `Pending` رہے تب بھی پیکیٹس لینے اور شاٹ ڈاؤن کا جواب دینے میں کامیاب رہتے ہیں؛ یہ کینسل ایبل ہونا ضروری ہے۔ `Ok(0)` لوٹنے کے بعد، اگلی لین، ری پلائی یا ڈاؤن اسٹریم ایونٹ کا انتظار کر کے دوبارہ پول کیا جاتا ہے۔

### جیومیٹری کی تصدیق

رِسیو بفر کی جیومیٹری `TunCfg` طے کرتا ہے؛ `Vnet::spec` صرف کم مانگ سکتا ہے۔ جب ہیڈر ریزرو، ٹیل ریزرو یا MTU سیٹ شدہ قدر سے تجاوز کر جائے، `run_pinned` ڈیوائس کھولنے سے پہلے ہی اس نیٹ ورک کو رد کر دیتا ہے، وعدے سے تنگ بلاک اسے نہیں دیتا۔

`serve_local` کو `TunCfg` حاصل نہیں ہوتا؛ یہ موازنہ کالر کا ذمہ ہے۔

### شاٹ ڈاؤن اور ایررز

کسی بھی کور کا ختم ہونا (ایرر یا اسٹاپ) باقی تمام کورز کو اسٹاپ برائیڈکاسٹ کرتا ہے؛ ڈائریکٹ اور فین آؤٹ دونوں میں برتاؤ یکساں ہے۔

تمام کورز ختم ہونے کے بعد سب سے چھوٹے انڈیکس والے ناکام کور کا ایرر لوٹا جاتا ہے، نہ کہ وقت کے لحاظ سے سب سے پہلا؛ `Closed` صرف بیک اپ ہے، حقیقی ایرر موجود ہو تو وہ لوٹایا جاتا ہے۔

`run_pinned` خود میں شاٹ ڈاؤن پیرامیٹر نہیں رکھتا، اسٹاپ سورس کبھی کمپلیٹ نہیں ہوتا، اس لیے صرف ایرر سے ختم ہو سکتا ہے۔ صاف ستھری شاٹ ڈاؤن کے لیے `run_pinned_with_stop` استعمال کریں، اختتام پر ہر کور معمول کے `on_detach` سے گزر کر `Ok(())` لوٹاتا ہے۔

## پیغامداری شاٹ ڈاؤن

`run_pinned_with_stop` کو ایک شاٹ ڈاؤن فیکٹری دی جاتی ہے۔ فیکٹری ہر کور کے لیے ایک بار بل ہوتی ہے، لیکن جیسے ہی **کوئی بھی** فیوچر کمپلیٹ ہوتا ہے، رنر برائیڈکاسٹ اسٹاپ ایونٹ باقی کورز کو دیتا ہے؛ `Notify::notify_one` کا محفوظ شدہ پرمٹ "ابھی پول نہیں ہوا" کے انداز کو کور کر لیتا ہے، جبکہ `notify_waiters` پر کسی بھی متوقع کے بغیر ایونٹ ضائع ہو جاتا ہے۔

`itun::stop::ctrl_c` پہلے Ctrl+C پر کمپلیٹ ہوتا ہے، Unix پر `SIGTERM` کا بھی جواب دیتا ہے۔ اسے hio رانتائم میں پہلی بار پول کرنے پر ہی ارمنڈ کرنا ہوگا؛ جن بیک اینڈس میں سیگنل ارمنڈ کرنا ممکن نہ ہو، ان کا فیوچر مستقل سسپنڈ رہتا ہے تاکہ ڈیوائس چلتی رہے، نہ کہ غائب سیگنل انفرنس کو خاموش شاٹ ڈاؤن بنانے۔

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
  // فیکٹری ہر کور کے لیے ایک بار بل ہوتی ہے؛ کوئی بھی فیوچر کمپلیٹ ہوتے ہی تمام کورز روک دیے جاتے ہیں۔
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

کنٹرول پلین صرف اس کور پر موجود ہے جو کنٹرول ہینڈل رکھتا ہے۔ وہ کور تک commands پروسیس کرتا رہتا ہے جب تک باقی کورز کا `on_detach` مکمل نہ ہو جائے؛ پورٹ بند ہونے کا انتظار 5 سیکنڈ کی حد رکھتا ہے، اس لیے ہر کور اپنے detach میں ایڈریس اور راؤٹ صاف کر سکتا ہے۔ لیکن کال کا لوٹنا اس بات پر منحصر ہے کہ ہر کور کا فیوچر ختم ہوا یا نہیں؛ اگر نیٹ ورک خود کبھی لوٹے تو اسے مجبوری سے کینسل نہیں کیا جاتا۔

`serve_local` بھی `stop` فیوچر قبول کرتا ہے۔ مکمل مقامی ماک شاٹ ڈاؤن مثال `examples/ctrl_c.rs` میں دیکھیں۔

اگر رینڈرنگ لوپ میں فیوچر انتظار کیے بغیر پول کرنا ہو، تو [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) کا `CtrlC` لیتھ استعمال کریں:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio رانتائم کے اندر Ctrl+C اور Unix SIGTERM کو ارمنڈ کیا جاتا ہے۔
  if !sig.watch_shutdown() {
    // موجودہ تھریڈ hio رانتائم میں نہیں ہے؛ سیگنل ارمنڈ نہیں ہوا۔
    return;
  }
  loop {
    // ایک فریم رینڈر کریں؛ ہر فریم میں صرف ایک ایٹامک ریڈ ہوتا ہے، کوئی فیوچر بنایا نہیں جاتا۔
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` اور `hio_ctrl_c` ایک ہی سیگنل بیک اینڈ شیئر کرتے ہیں۔ جب تک `watch` / `watch_shutdown` بل نہ کیا جائے، لیتھ کا رکھنا خود پروسیس ہینڈلر انسٹال نہیں کرتا اور کوئی گلوبل مائے اثر پیدا نہیں ہوتے۔

## ڈائنامک کنٹرول

ہر انٹری پوائنٹ وائرل نیٹ ورک کو کلون ایبل `CtlHandle` دیتا ہے۔ ڈاؤن اسٹریم ٹاسک ڈیوائس چلنے کے دوران وائرل IPv6 ایڈریسز اور راؤٹس شامل/حذف کر سکتے ہیں، یا MTU ایڈجسٹ کر سکتے ہیں۔

ہینڈل ایک حکم جمع کرتا ہے اور کنٹرول کور کی اطلاق کا انتظار کرتا ہے: پورا عمل لوک فری ہے، حکم خود نقل نہیں بلکہ موو ہوتا ہے، قطار صرف پھیلاؤ پر ایلوکیٹ ہوتی ہے۔

- پہلے سے ختم شدہ رن کے لیے بنایا گیا ہینڈل فوری طور پر `Closed` لوٹاتا ہے۔
- جب کوئی رنر کنٹرول سروس پر قبضہ نہ رکھتا ہو، اس وقت بنایا گیا ہینڈل اگلی رن کا انتظار کرے گا، کیونکہ ہی کنٹرول کور موجود اور احکام پراس کرنے والا وہی وقت ہے۔
- کنٹرول سروس رن کے اختتام پر موجودہ جنریشن بند کر کے نئی خالی جنریشن کھول دیتی ہے، اس لیے ریس میں دیر سے آئی سبمشنز بھی `Closed` حاصل کرتی ہیں، نہ کہ ہمیشہ کے لیے لٹکتی رہتی ہیں۔

## استعمال کی نمائش

### کسٹم وائرل نیٹ ورک اور ڈائنامک کنٹرول

`Vnet` اطلاق کر کے کونول سے آنے والے IPv6 پیکیٹس پراس کریں، اور `CtlSink` کے ذریعے رن ٹائم پر ایڈریس، راؤٹ شامل/حذف کریں یا MTU ایڈجسٹ کریں:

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
    // آٹچ پر ابتدائی وائرل IPv6 ایڈریسز لکھیں۔
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // ریزرو ٹیل پر ان پلیس این کپسولیشن ٹیگ شامل کریں؛ لوڈ ڈیٹا کی نقل ضروری نہیں۔
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // پہلے پیکیٹ پر ایک ہی بیچ میں ایڈریس، راؤٹ شامل کر کے MTU ایڈجسٹ کریں؛ بعد کی بیچز میں سسٹم کالز دوبارہ نہیں ہوں گی۔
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

مکمل قابلِ چلنے والی مثال `examples/echo_mock.rs` میں دیکھیں۔

### مقامی چلانا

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

`MockTunPair` `itun::mock` میں ہے، crate روٹ پر ری ایکسپورٹڈ نہیں ہے؛ `CtlServer`، `serve_local`، `run_pinned_with_stop` براہِ راست `itun` روٹ سے امپورٹ کیے جاتے ہیں۔

### متعدد وائرل نیٹ ورکس کا ایک نیٹ ورک کارڈ پر شیئرنگ اور ڈی مولیکس

ڈیفالٹ این ابلڈ `mux` ماڈیول `ClaimTable` کے ذریعے پریفiks اوورلیپ کی تصدیق کرتا ہے اور کم از کم کنٹرول ڈیلٹا پیش کرتا ہے، `MuxRouter` کے ذریعے فلو کیش کے مطابق متعلقہ وائرل نیٹ ورک کو ڈسپاچ کرتا ہے:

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
  // تیسرا پیرامیٹر ڈیوائس کا اپنا MTU ہے: جب آخری نیٹ ورک جو MTU اعلان کرتا ہے، چلا جاتا ہے تو اس سے ری اسٹور کیا جاتا ہے۔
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

مکمل مثال `examples/mux_demo.rs` میں دیکھیں۔

## انٹرفیسز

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

موجودہ کور پر ایک قطار اور ایک وائرل نیٹ ورک ڈرائیو کرتا ہے۔ پہلے تصدیق کرتا ہے کہ `Vnet::spec` پول بلاکس سنبھال سکتی ہے، پھر نیٹ ورک آٹچ کرتا ہے، آئی/او آلوپڈیٹڈ کرتا ہے، اور اسٹاپ یا ایرر پر `on_detach` چلاتا ہے۔ لوپ کی ناکامی ترجیح سے رپورٹ ہوتی ہے، ورنہ ڈی ٹیچ کی ناکامی رپورٹ ہوتی ہے۔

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

`queue_cnt` کے مطابق کورز بائنڈ کر کے چلتا ہے، ہر کور پر ایک وائرل نیٹ ورک۔ `Placement` CPU منتخب کرتا ہے، ڈیفالٹ طور پر فزیکل پرفارمنس کورز ترجیح حاصل کرتے ہیں۔ شاٹ ڈاؤن سورس نہ ہو تو صرف ڈیوائس ایرر یا فین آؤٹ ورکر کور کے اختتام پر لوٹ سکتا ہے۔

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

`run_pinned` جیسا ہی ہے، لیکن ہر کور کو ایک شاٹ ڈاؤن فیوچر ملتا ہے؛ کوئی بھی کمپلیٹ ہوتے ہی اسٹاپ برائیڈکاسٹ ہوتا ہے اور `Ok(())` سے ختم ہوتا ہے۔ کورز کی تعداد، ٹوپولجی اور جیومیٹری سب ڈیوائس کھولنے سے پہلے چیک کیے جاتے ہیں۔

### `CtlServer::new`

پہلے سے کھلا سینکرونس ڈیوائس کنٹرول ہینڈل wrap کرتا ہے۔ ہر ڈیوائس کور پر صرف ایک سروس انسٹنس ہونا چاہیے۔

### `CtlServer::handle`

موجودہ کنٹرول جنریشن کی طرف اشارہ کرنے والا `CtlHandle` بناتا ہے۔ رن ختم ہونے کے بعد اس ہینڈل کی سبمشنز `Closed` لوٹاتی ہیں؛ رن شروع ہونے سے پہلے بنایا گیا ہینڈل اگلی رن کا انتظار کرتا ہے۔

### `CtlServer::ctl`

سروس کے پاس رکھے سینکرونس ڈیوائس ہینڈل کو borrow کرتا ہے؛ رن سے پہلے کنفیگ یا رن کے بعد ریڈ بیک کے لیے استعمال ہو سکتا ہے۔

### `CtlHandle`

`CtlSink` اطلاق کرتا ہے، `'static + Send + Sync + Clone`۔ `submit` `CtlCmd` کو لوک فری قطار میں ڈالتا ہے اور کنٹرول کور کی اطلاق کے بعد کمپلیٹ ہوتا ہے؛ ایڈریس، راؤٹ اور MTU کے مختصر طریقے `CtlSink` فراہم کرتا ہے۔

### `stop::ctrl_c`

پہلے Ctrl+C کا انتظار کرتا ہے، Unix پر `SIGTERM` کا بھی۔ `run_pinned_with_stop` کی فیکٹری یا `serve_local` کے اسٹاپ فیوچر کے طور پر استعمال ہوتا ہے۔ اگر کوئی سیگنل بیک اینڈ دستیاب نہ ہو تو مستقل سسپنڈ رہتا ہے۔

### `open_plat`

ہدف پلیٹ فارم کے مطابق ڈیوائس کھولتا ہے اور `(PlatCtl, Vec<PlatQueue>)` لوٹاتا ہے۔ Linux انٹرفیس اٹھا دیتا ہے؛ macOS پہلے قطار کھولتا ہے پھر اس کے نام سے کنٹرول پلین قائم کرتا ہے؛ Windows Wintun اڈاپٹر اور سیشن کھولتا یا بناتا ہے۔

### `PlatCtl` / `PlatQueue`

کمپائل ٹائم پر منتخب پلیٹ فارم کنٹرول ہینڈل اور قطار کے اقسام: Linux کے لیے `LinuxTunCtl` / `LinuxTunQueue`، macOS کے لیے `MacTunCtl` / `MacTunQueue`، Windows کے لیے `WinTunCtl` / `WinTunQueue`۔ دونے بالترتیب `TunCtl` اور `TunQueue<Batch = PktBatch>` کی اطلاق کرتے ہیں۔

### `Error`

فاسیڈ لویل ایررز: `Tun(TunError)` معاہدے کی ناکامی فوروورڈ کرتا ہے، `Io(std::io::Error)` رانتائم یا ڈیوائس کا OS ایرر فوروورڈ کرتا ہے۔

### `Result`

`Result<T>` دراصل `std::result::Result<T, Error>` کا ایلیاس ہے، جسے `serve_local`، `run_pinned` اور `run_pinned_with_stop` استعمال کرتے ہیں۔

## اختیاری فیچرز

- `mux` (ڈیفالٹ): `itun_mux` کو `itun::mux` کے طور پر ری ایکسپورٹ کرتا ہے، تاکہ ایک نیٹ ورک کارڈ پر متعدد وائرل نیٹ ورکس سنبھالے جا سکیں۔
- `mock`: `itun_mock` کو `itun::mock` کے طور پر ری ایکسپورٹ کرتا ہے، بغیر پریویلیجز کے ٹیسٹ ڈیوائس فراہم کرتا ہے۔ `MockTunPair` صرف یہاں سے امپورٹ کیا جا سکتا ہے۔
- `hot`：`elev` کو جیسا ہے ویسا ہی ری ایکسپورٹ کرتا ہے؛ `hotup` کو `itun::hot`، `hotup::abi` کو `itun::abi` کے طور پر ری ایکسپورٹ کرتا ہے، پریویلیج اسکالیشن、سسٹم سروسز、ڈائنامک لائبریریوں اور ایکسیکیٹبل فائلز کی ہاٹ اپ گریڈ کے لیے۔
- `full`: `mux`، `hot` اور `mock` تینوں ایک ساتھ این ابل کرتا ہے۔

## کارکردگی کے جائزے کی تفصیلات

${ ./bench/detail.md }

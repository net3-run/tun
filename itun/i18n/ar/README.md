# itun

مكتبة واجهة خارجية (facade) عابرة للمنصات لبطاقة الشبكة الافتراضية IPv6 مبنية على [hio](https://atomgit.com/net3/hio).

تُخفي عن كود الأعمال اختلافات واجهات النواة بين Linux وmacOS وWindows، وتوفّر حلقة إرسال واستقبال مقفلة على نواة، وحاوية حزم لنواة مفردة، وتحكم في العناوين والمسارات وقت التشغيل، بالإضافة إلى قدرة بطاقة شبكة افتراضية واحدة على حَمْل شبكات افتراضية متعددة.

لتغطية تنفيذ بروتوكولات الشبكة والأنفاق والطُرق، يكفي الاعتماد على هذه الحزمة، دون الحاجة إلى اختيار خلفية منصة مباشرة.

## قياسات الأداء

${ ./bench.md }

## بنية الوحدات

- [itun_trait](https://crates.io/crates/itun_trait)：تحكم في جهاز IPv6، تغيير عناوين/مسارات ديناميكي، واتفاقيات غير متزامنة (asynchronous) لـ`TunQueue` و`Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt)：مستودع حزم لنواة مفردة بصفّر الصفر `PktPool` (بإعدادات افتراضية: 128 بايت تحفّظ للعنوان و32 بايت تحفّظ للذييل)، تحليل وفلترة IPv6، مجموع تحقّق وفق RFC 1071، ومحرك GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): طوابير مستقلة لكل نواة عبر `IFF_MULTI_QUEUE`، تفريغ GSO/GRO لـTCP/UDP عبر `IFF_VNET_HDR`، والتحكم عبر `AF_NETLINK` مع `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` مع `recvmsg_x` / `sendmsg_x` لإرسال واستقبال جماعي متجهي، بالإضافة إلى `ioctl` / `PF_ROUTE` في BSD.
- [itun_win](https://crates.io/crates/itun_win)：حلقة ذاكرة مشتركة عبر Wintun موصولة بانتظار الحزم في IOCP، مع ضبط `DadTransmits = 0` عبر IP Helper.
- [itun_mock](https://crates.io/crates/itun_mock)：بطاقة شبكة محاكاة ثنائية الاتجاه حتمية بدون امتيازات.
- [itun_mux](https://crates.io/crates/itun_mux)：جدول تحقّق من تراكب البادئات، وأدنى دلتا تحكم، وموزّع تدفّقات بمخزّن تدفّقات لنواة مفردة (مفعّل افتراضياً مع خاصية `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：ترفيع امتيازات وخدمات نظام عابرة للمنصات، إشراف على ترقية ساخنة للمكتبات الديناميكية والملفات القابلة للتنفيذ مع استرداد غير متزامن للإصدارات القديمة (مفعّل مع خاصية `hot`).

تُختار خلفيات المنصة في وقت الترجمة عبر المستعرات `PlatCtl` و`PlatQueue` و`open_plat`، ولا يوجد توزيع `dyn` في مسارات الحزم أو مسارات التحكم.

## العلاقة مع hio

وقت التشغيل والقنوات ومعالجة الإشارات موحَّدة في [hio](https://atomgit.com/net3/hio)، وتوزيع كتل الحزم موحَّد في [hio_buf](https://crates.io/crates/hio_buf).

تُفعّل هذه الحزمة خاصيتي `chan` و`signal` في hio:

- يستخدم `CtlHandle` قناة MPMC بدون قفل ووحدات إجابة لمرة واحدة من `hio::chan` لإيصال أوامر التحكم من أي نواة إلى نواة الجهاز.
- يستخدم `stop::ctrl_c` مراقبة إيقاف لمرة واحدة من `hio::signal`، ويتشارك نفس القفل (latch) مع خلفية إشارات العملية.

تُفعّل كل خلفية منصة خاصية `watch` على حدة، وتستخدم `hio::watch::wait_raw_fd` للانتظار حتى جاهزية وصف TUN أو وصلة التحكم أو حدث Wintun، دون استطلاع متكرر فارغ.

يعتمد كود الأعمال على `itun` فقط، دون الحاجة إلى اختيار أو ضبط محرّكات منصة hio مباشرة.

## طرق التشغيل

يستقبل `run_pinned` مرجعاً `&TunCfg` وإغلاقاً (closure) "يُنشئ شبكة افتراضية وفق الفهرس"، بينما يستقبل `serve_local` طابوراً مفتوحاً بالفعل ومستوى تحكماً ومستودع حزم وشبكة افتراضية واحدة.

### `serve_local`

يتملك الخيط الحالي طابوراً واحداً بشكل حصري، ويتناوب الإرسال والاستقبال في الجولة ذاتها، مما يناسب التحويل بنواة مفردة أو الاختبار أو الحالات التي يدير فيها المستدعي الخيوط بنفسه.

تُدفع قناة التحكم بالتزامن على نفس النواة، لذا يمكن لأوامر التحكم المقدَّمة محلياً أو بين نوى إيقاظ نواة التحكم دون الاعتماد على استطلاع مجدول.

### `run_pinned`

يُنفَّذ تثبيت النوى وفق `queue_cnt`. يُنشئ الإغلاق شبكة افتراضية لكل نواة وفق الفهرس؛ يُستدعى الإغلاق مرتين: قبل فتح الجهاز يُقرأ `Vnet::spec` فقط لرفض الهندسات غير الملائمة، ثم يُنشأ على تلك النواة مثيل تشغيل حقيقي. لا يجوز للمُنشئ احتيازة موارد حصرية لأن مثيل الاستكشاف يُستبعد فوراً.

تطابق عدد الطوابير مع عدد النوى:

- عندما يكون عدد الطوابير العائد من الخلفية مساوياً لعدد النوى، يملك كل نواة طابوراً حصرياً ويُشغّل الجهاز مباشرة.
- عندما تعرض الخلفية طابوراً واحداً فقط (`utun`، Wintun)، تحتفظ النواة 0 بالجهاز وتوزّع الحزم على سائر النوى وفق تجزئة التدفق.
- عندما لا يكون عدد الطوابير مساوياً لعدد النوى ولا يساوي 1 (أي 0، أو أكثر من واحد دون أن يساوي عدد النوى)، يُعتبر غير مدعوم من الخلفية ويُرجع خطأً مباشرةً بدلاً من تقسيم الطوابير المتبقية قسرياً على نوى متعددة.

مفتاح التوجيه في التوزيع هو تجزئة خماسية باتجاه واحد؛ الاتجاهان لنفس الاتصال يسقطان على نوى مختلفة، لذا يجب فصل حالة كل تدفق حسب الاتجاه.

عند امتلاء قناة المسار الموزّع، تُستعامل الحزم على أنها مرفوضة من بطاقة الشبكة دون تعطيل نواة التحكم. تشغل الردود الصاعدة لكل دفعة على الأكثر نحو `64 - 64/(عدد_النوى+1)`، تاركةً مساحةً لمخرج النواة ذاتها.

تستطلع مخرجات الاتصال المباشر ومالك التوزيع ونوى العمل بالتوازي مع الاستقبال/المصبّ: عند بقاء `poll_tun_tx` في حالة `Pending` لفترة طويلة، يستمر الاستقبال والاستجابة للإيقاف؛ ويجب أن يكون قابلاً للإلغاء. بعد إرجاع `Ok(0)`، يُنتظر حدث استقبال أو رد أو مصبّ تالي قبل الاستطلاع مجدداً.

### تحقّق الهندسة

تُحدّد `TunCfg` هندسة مخزن الاستقبال، ولا يمكن لـ`Vnet::spec` سوى طلب أقل. عندما يتجاوز التحفّظ للعنوان أو الذييل أو MTU القيمة المُضبوطة، يرفض `run_pinned` تلك الشبكة قبل فتح الجهاز، ولا يُسلّمها كتلة أضيق مما هو موعود.

لا يمكن لـ`serve_local` الوصول إلى `TunCfg`، وعملية المقارنة هذه تقع على عاتق المستدعي.

### الإيقاف والأخطاء

إنهاء أي نواة (بسبب خطأ أو أمر إيقاف) يبثّ الإيقاف إلى سائر النوى، ويتّفق سلوك الاتصال المباشر مع سلوك التوزيع.

بعد الانتهاء الكامل، يُرجع خطأ النواة الفاشلة ذات أدنى فهرس وليس الأولى زمنياً؛ `Closed` بديل احتياطي فقط، وعند وجود خطأ حقيقي يُرجع الخطأ الحقيقي.

لا يحمل `run_pinned` بنفسه معياري إيقاف، ومصدر الإيقاف لا يكتمل أبداً، لذا ينتهي بالخطأ فقط. للإيقاف النظيف استخدم `run_pinned_with_stop`، وبعد الانتهاء تسلك كل نواة مسار `on_detach` الطبيعي وتُرجع `Ok(())`.

## الإيقاف المنسّق

يستقبل `run_pinned_with_stop` مصنع إيقاف. يُستدعى المصنع لكل نواة مرة واحدة، لكن عند إكمال **أي** مستقبِل (future)، يبثّ المُشغِّل حدث الإيقاف إلى سائر النوى؛ إذن التخزين في `Notify::notify_one` يكفي لتغطية نافذة "لم يُستطلع بعد"، بينما تفقد `notify_waiters` الأحداث عند غياب المنتظرين.

يكتمل `itun::stop::ctrl_c` عند أول Ctrl+C، وعلى Unix يستجيب أيضاً لـ`SIGTERM`. يجب استطلاعه لأول مرة داخل وقت تشغيل hio ليُستعدّ؛ الخلفيات التي لا تستطيع استعداده تُبقي المستقبل معلقاً بشكل دائم، محافظاً على تشغيل الجهاز بدل تحويل غياب بنية الإشارات إلى إيقاف صامت.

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
  // يُستدعى المصنع لكل نواة مرة واحدة؛ إكمال أي مستقبل يوقف كل النوى.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

لا يوجد مستوى التحكم سوى على النواة الحاملة لملفوفة التحكم. تستمر هذه النواة بمعالجة الأوامر حتى تنتهي `on_detach` لسائر النوى؛ ينتظر إغلاق المنفذ بحد أقصى 5 ثوانٍ، بحيث تستطيع كل نواة تنظيف العناوين والمسارات داخل detach. لكن إرجاع الاستدعاء لا يزال يعتمد على انتهاء مستقبلات كل نوى، ولن يُلغى قسرياً إذا لم تُرجع الشبكة ذاتها أبداً.

يقبل `serve_local` أيضاً مستقبل `stop`. مثال كامل على الإيقاف في المحاكاة المحلية في `examples/ctrl_c.rs`.

عند الحاجة إلى الاستطلاع داخل حلقة عرض دون انتظار مستقبل، استخدم قفل `CtrlC` في [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // استعد Ctrl+C و SIGTERM على Unix داخل وقت تشغيل hio.
  if !sig.watch_shutdown() {
    // الخيط الحالي ليس داخل وقت تشغيل hio؛ الإشارات غير مستعدة.
    return;
  }
  loop {
    // اعرض إطاراً؛ كل إطار يقوم بعملية قراءة ذرّية واحدة فقط دون إنشاء مستقبل.
    if sig.hit() {
      break;
    }
  }
}
```

يتشارك `itun::stop::ctrl_c` و`hio_ctrl_c` نفس خلفية الإشارات. ما لم تُستدعَ `watch` / `watch_shutdown`، فإن احتفاظ القفل بحد ذاته لا يثبّت معالِجاً للعملية ولا يُحدث آثاراً جانبية عامة.

## التحكم الديناميكي

تسلّم كل نقطة دخول ملفوفة تحكم `CtlHandle` قابلة للنسخ إلى الشبكة الافتراضية. يمكن للمهامّ المحمّلة في الأسفل، أثناء تشغيل الجهاز، إضافة أو حذف عناوين ومسارات IPv6 افتراضية، أو تعديل MTU.

تقدّم الملفوفة أمراً وتنتظر تطبيقه من نواة التحكم: بلا أقفال على كامل المسار، يُنقل الأمر (move) بدلاً من نسخه، والطابور يُخصَص فقط عند التوسّع.

- الملفوفة المنشأة لتشغيل منتهٍ تُرجع `Closed` فوراً.
- الملفوفة المنشأة عندما لا يملك المُشغِّل بعد خدمة التحكم تنتظر التشغيل التالي، لأن ذلك هو الوقت الذي توجد فيه نواة التحكم وتعالج الأوامر.
- تُغلق خدمة التحكم الجيل الحالي عند انتهاء التشغيل وتفتح جيلاً فارغاً جديداً، لذا فإن أي تقديم متأخر في سباق يتلقى `Closed` بدلاً من عدم الإجابة أبداً.

## عرض الاستخدام

### شبكة افتراضية مخصصة والتحكم الديناميكي

نفّذ `Vnet` لمعالجة حزم IPv6 القادمة من النواة، واستخدم `CtlSink` لإضافة أو حذف العناوين والمسارات أو تعديل MTU وقت التشغيل:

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
    // اكتب العنوان الافتراضي IPv6 الأولي عند التثبيت.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // أضف علامة التغليف في النهاية المحجوزة مكاناً دون نقل بيانات الحمولة.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // عند الحزمة الأولى، أضف العناوين والمسارات وعدّل MTU دفعة واحدة؛ الدفعات اللاحقة لا تُكرّر استدعاءات النظام.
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

مثال كامل قابل للتشغيل في `examples/echo_mock.rs`.

### التشغيل المحلي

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

`MockTunPair` موجود في `itun::mock` ولا يُعاد تصديره من جذر الحزمة؛ بينما `CtlServer` و`serve_local` و`run_pinned_with_stop` تُستورد مباشرة من جذر `itun`.

### توزيع متعدد الشبكات الافتراضية على بطاقة شبكة واحدة

تستخدم وحدة `mux` المفعّلة افتراضياً جدول `ClaimTable` للتحقق من تراكب البادئات وإصدار أدنى دلتا تحكم، وتوزّع عبر `MuxRouter` وفق مخزن التدفّقات إلى الشبكة الافتراضية المقابلة:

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
  // المعامل الثالث هو MTU الخاص بالجهاز: يُستخدم لاستعادة القيمة عند مغادرة آخر شبكة أعلِمت MTU.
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

مثال كامل في `examples/mux_demo.rs`.

## الواجهات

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

يُشغّل طابوراً وشبكة افتراضية واحدة على النواة الحالية. يُتحقق أولاً أن `Vnet::spec` يمكن لحمله في كتل المستودع، ثم تُثبَّت الشبكة، ويتناوب الإرسال والاستقبال، وبعد الإيقاف أو الخطأ يُنفَّذ `on_detach`. تُبلَّغ أخطاء الحلقة أولوية، وإلا تُبلَّغ أخطاء النزع.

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

يُنفَّذ تثبيت النوى وفق `queue_cnt`، شبكة افتراضية واحدة لكل نواة. يختار `Placement` المعالج، والأولوية افتراضياً للنوى الفيزيائية عالية الأداء. بدون مصدر إيقاف، لا يُرجع إلا عند خطأ في الجهاز أو انتهاء نواة عمل التوزيع.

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

نفس `run_pinned` لكن كل نواة تحصل على مستقبل إيقاف؛ إكمال أيٍّ منها يبثّ الإيقاف وينتهي بـ`Ok(())`. يُفحص عدد النوى والبنية والهندسة قبل فتح الجهاز.

### `CtlServer::new`

يلفّ ملفوفة تحكم جهاز متزامنة مفتوحة مسبقاً. يجب ألا يزيد عدد أمثلة الخدمة عن واحد لكل نواة جهاز.

### `CtlServer::handle`

ينشئ `CtlHandle` يشير إلى جيل التحكم الحالي. بعد انتهاء التشغيل، تُرجع الأوامر المقدَّمة عبر هذه الملفوفة `Closed`؛ والملفووفات المنشأة قبل بدء التشغيل تنتظر التشغيل التالي.

### `CtlServer::ctl`

يستعير ملفوفة الجهاز المتزامنة التي تحتجزها الخدمة، ويمكن استخدامها للضبط قبل التشغيل أو القراءة بعد التشغيل.

### `CtlHandle`

ينفّذ `CtlSink`، بخصائص `'static + Send + Sync + Clone`. يُدخِل `submit` الأمر `CtlCmd` في طابور بدون قفل ويكتمل بعد تطبيقه في نواة التحكم؛ طرق العناوين والمسارات و MTU الاختصارية يوفرها `CtlSink`.

### `stop::ctrl_c`

ينتظر أول Ctrl+C، وعلى Unix ينتظر `SIGTERM` في آن واحد. يُستخدم كصانع لـ`run_pinned_with_stop` أو كمستقبل إيقاف لـ`serve_local`. عند غياب خلفية إشارات متاحة يبقى معلقاً بشكل دائم.

### `open_plat`

يفتح الجهاز وفق المنصة الهدف ويعيد `(PlatCtl, Vec<PlatQueue>)`. على Linux يُرفع الواجهة؛ على macOS يُفتح الطابور أولاً ثم يُبنى مستوى التحكم بالاسم؛ على Windows يُفتح أو يُنشأ محوّل Wintun وجلسة.

### `PlatCtl` / `PlatQueue`

أنواع ملفوفة التحكم والطابور المختارة في وقت الترجمة: على Linux هي `LinuxTunCtl` / `LinuxTunQueue`، وعلى macOS هي `MacTunCtl` / `MacTunQueue`، وعلى Windows هي `WinTunCtl` / `WinTunQueue`. تنفّذ الأولى `TunCtl` والثانية `TunQueue<Batch = PktBatch>`.

### `Error`

أخطاء طبقة الواجهة الخارجية: `Tun(TunError)` يحوّل فشل الاتفاقية، و`Io(std::io::Error)` يحوّل فشل نظام التشغيل في وقت التشغيل أو الجهاز.

### `Result`

`Result<T>` مستعار (alias) لـ`std::result::Result<T, Error>`، تستخدمه `serve_local` و`run_pinned` و`run_pinned_with_stop`.

## الخصائص الاختيارية

- `mux` (افتراضياً): يعيد تصدير `itun_mux` باسم `itun::mux`، لحمل شبكات افتراضية متعددة على بطاقة شبكة واحدة.
- `mock`: يعيد تصدير `itun_mock` باسم `itun::mock`، ويوفّر جهاز اختبار بدون امتيازات. `MockTunPair` لا يمكن استيراده إلا من هنا.
- `hot`: يعيد تصدير `elev` كما هو؛ يعيد تصدير `hotup` باسم `itun::hot`، و`hotup::abi` باسم `itun::abi`، لترفيع الامتيازات وخدمات النظام والترقية الساخنة للمكتبات الديناميكية والملفات القابلة للتنفيذ.
- `full`: يُفعّل `mux` و`hot` و`mock` في آن واحد.

## تفاصيل قياسات الأداء

${ ./bench/detail.md }

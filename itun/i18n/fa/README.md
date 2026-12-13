# itun

کتابخانهٔ پوشش‌دهندهٔ (فَسَد) کارت شبکهٔ مجازی IPv6 چندسکویی مبتنی بر [hio](https://atomgit.com/net3/hio).

اختلافات رابطۀ هسته در Linux، macOS و Windows را از کدِ کسب‌وکار پنهان می‌کند؛ حلقۀ ارسال/دریادادِ به هستهٔ CPU متصل، استخر بستهٔ تک‌هسته‌ای، کنترل آدرس و مسیر در زمان اجرا،و توانایی قرارگیری چندین شبکهٔ مجازی روی یک کارت شبکهٔ مجازی را فراهم می‌آورد。

برای پیاده‌سازی پروتکل‌های شبکه، تونل و انتقال، تنها وابستگی به این کِریت کافی است،و نیازی به انتخاب مستقیم بک‌اندِ پلتفرم نیست。

## بنچ‌مارک عملکرد

${ ./bench.md }

## ساختار ماژول‌ها

- [itun_trait](https://crates.io/crates/itun_trait): کنترل دستگاه IPv6، تغییر پویای آدرس/مسیر، و قراردادِ نامهم (آسنک) `TunQueue` و `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): استهر `PktPool` تک‌هسته‌ای با صفرگذاریِ صفر (پیش‌فرض ۱۲۸ بایت رزرو سر و ۳۲ بایت رزرو دم)، تحلیل/فیلتر IPv6، چک‌سام RFC 1071 و موتور GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): صف مستقل به‌ازای هر هسته با `IFF_MULTI_QUEUE`، آفلود GSO/GRO برای TCP/UDP با `IFF_VNET_HDR`، کنترل با `AF_NETLINK` و `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` همراه با `recvmsg_x` / `sendmsg_x` برای ارسال/دریادادِ دسته‌ای برداری و `ioctl` / `PF_ROUTE`ِ BSD.
- [itun_win](https://crates.io/crates/itun_win): حلقۀ حافظۀ مشترک Wintun متصل به IOCP برای انتظار بسته، و تنظیم `DadTransmits = 0` از طریق IP Helper.
- [itun_mock](https://crates.io/crates/itun_mock): کارت شبکهٔ شبیه‌سازی‌شدهٔ قطعی و دوطرفه بدون نیاز به امتیاز ویژه.
- [itun_mux](https://crates.io/crates/itun_mux): جدول تأیید هم‌پوشانی پیشوند، کمینهٔ افزایشی کنترل، و توزیع‌کنندۀ مبتنی بر کش جریان تک‌هسته‌ای (پیش‌فرض با ویژگی `mux` فعال است).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): ارتقای امتیاز و سرویس‌های سیستمی چندسکویی، نظارت بر ارتقای داغان (hot-upgrade) کتابخانه‌های پویا و فایل‌های اجرایی، و بازیابی نامهم نسخه‌های قدیمی (با ویژگی `hot` فعال است).

بک‌اندِ پلتفرم از طریق مستعارهای زمان کامپایل `PlatCtl`، `PlatQueue` و `open_plat` انتخاب می‌شود؛ نه مسیر بسته و نه مسیر کنترل، ارجاع (دی‌سپَتش) `dyn` ندارند.

## ارتباط با hio

رنتایم، کانال‌ها و پردازش سیگنال به [hio](https://atomgit.com/net3/hio) یکپارچه شده‌اند،و تخصیص بلوک‌های بسته به [hio_buf](https://crates.io/crates/hio_buf) یکپارچه شده‌اند。

این کِریت، ویژگی‌های `chan` و `signal` در hio را فعال می‌کند:

- `CtlHandle` از کانال MPMC بدون قفل در `hio::chan` و واحد تأیید تک‌باری استفاده می‌کند،و دستورات کنترل را از هر هسته‌ای به هستهٔ دستگاه می‌رساند。
- `stop::ctrl_c` از مشاهدهٔ تک‌باری توقف در `hio::signal` استفاده می‌کند و یک لچ مشترک با بک‌اند سیگنال فرآیند دارد.

هر بک‌اند پلتفرم ویژگی `watch` را فعال می‌کند و با `hio::watch::wait_raw_fd` برای آماده‌شدن توصیف‌کنندۀ TUN، سوکت کنترل یا رویداد Wintun انتظار می‌کند، بدون پُلی‌نگ حلوایی (بسی‌پُلینگ).

کدِ کسب‌وکار فقط به `itun` وابسته است و نیازی به انتخاب یا پیکربندی مستقیم درایور پلتفرم hio ندارد.

## روش‌های اجرا

`run_pinned` یک `&TunCfg` و یک کلسر «ایجاد شبکهٔ مجازی بر اساس شاخص» می‌گیرد؛ `serve_local` صف‌های بازشده، صفحهٔ کنترل، استخر بسته و یک شبکهٔ مجازی را دریافت می‌کند.

### `serve_local`

ردیف فعلی به‌صورت انحصاری یک صف را مالک است و ارسال/دریاداد در یک دور (اتِراسیون) در هم می‌آمیزد؛ مناسب برای فورواردینگ تک‌هسته‌ای، تست، یا صحنه‌هایی که فراخوان خودش رده‌ها را مدیریت می‌کند.

کانال کنترل به‌صورت هم‌زمان روی همان هسته در ران است؛ بنابراین دستورات کنترلِ محلی یا فراسین‌هسته‌ای هر دو می‌توانند هستهٔ کنترل را بیدار کنند،بدون اتکا به پُلی‌نگ دورانی。

### `run_pinned`

اجرا بر اساس `queue_cnt` به هسته‌ها چسبانده می‌شود。 شبکهٔ مجازی هر هسته توسط کلسر بر اساس شاخص ساخته می‌شود؛ کلسر دو بار فراخوانی می‌شود: قبل از باز کردن دستگاه فقط `Vnet::spec` خوانده می‌شود تا هندسه‌های بزرگ‌تر ظرفیت رد شوند،سپس روی همان هستهٔ واقعی نمونهٔ اجرایی ساخته می‌شود。 کُنستراکتور نباید منابع انحصاری را تصاحب کند،زیرا نمونهٔ کاوشی بلافاصله حذف می‌شود。

رابطهٔ تعداد صف‌ها با تعداد هسته‌ها:

- وقتی تعداد صف‌های برگشتی بک‌اند با تعداد هسته‌ها برابر باشد،هر هسته به‌صورت انحصاری یک صف دارد و مستقیماً دستگاه را ران می‌کند。
- وقتی بک‌اند فقط یک صف ارائه می‌دهد (`utun`، Wintun)، هستهٔ ۰ مالک دستگاه است،و بسته‌ها را بر اساس هش جریان به هسته‌های دیگر پخش (فَن‌اوت) می‌کند。
- اگر تعداد صف‌ها نه برابر تعداد هسته‌ها باشد و نه ۱ (یعنی ۰ یا بیشتر از یک ولی نه‌بهمثل تعداد هسته‌ها)،بک‌اند آن را پشتیبانی‌نشده می‌داند و بلافاصله خطا می‌دهد،به‌جای تقسیم اجباری صف‌های باقی‌مانده بین چند هسته。

کلید مسیریابی فَن‌اوت یک هش پنج‌تایی یک‌جهته است؛ دو جهت یک اتصال روی هسته‌های متفاوت قرار می‌گیرند،پس حالت هر جریان باید به تفکیک جهت نگهداری شود。

وقتی بافر کانال فَن‌اوت پر باشد،بسته‌ها مانند افتادۀ NIC رد می‌شوند و هستهٔ کنترل مسدود نمی‌شود。پاسخ‌های صعودی در هر دسته حداکثر حدود `64 - 64/(تعداد هسته‌ها+1)` اشغال می‌کنند تا برای خروجیِ خودِ این هسته جا بماند。

خروجی‌های مستقیم، مالک فَن‌اوت و هسته‌های کاری هم‌زمان با دریافت/پایین‌روِ بسته پُل می‌شوند: حتی اگر `poll_tun_tx` مدت طولانی `Pending` باشد،هنوز می‌توان بسته گرفت و به توقف پاسخ داد؛ باید لغوپذیر باشد。پس از بازگشت `Ok(0)`،پُل دوباره فقط با رسیدن دریافت، پاسخ یا رویداد پایین‌رو تکرار می‌شود。

### اعتبارسنجی هندسه

هندسۀ بافر دریافت بسته توسط `TunCfg` تعیین می‌شود،`Vnet::spec` فقط می‌تواند مقدار کمتری بخواهد。اگر رزرو سر، رزرو دم یا MTU از مقدار پیکربندی‌شده بیشتر باشد،`run_pinned` آن شبکه را قبل از باز کردن دستگاه رد می‌کند،و بلوک باریک‌تر از وعده به آن نمی‌دهد。

`serve_local` به `TunCfg` دسترسی ندارد،این مقایسۀ وظیفۀ فراخوان است。

### توقف و خطاها

پایان هر هسته (خطا یا توقف) باعث پخش رویداد توقف به هسته‌های باقی‌مانده می‌شود،رفتار در حالت مستقیم و فَن‌اوت یکسان است。

پس از پایان همه،خطای هستهٔ ناموفق با کوچک‌ترین شاخص بازگشت داده می‌شود،نه نخستین از نظر زمانی؛ `Closed` فقط به‌عنوان پشتیبان (فِل‌بَک) است و اگر خطای واقعی وجود داشته باشد،همان خطا برگشت داده می‌شود。

`run_pinned` خودش پارامتر توقف ندارد،منبع توقف هرگز کامل نمی‌شود،پس فقط با خطا پایان می‌یابد。برای توقف تمیز از `run_pinned_with_stop` استفاده کنید؛ پس از پایان،هر هسته از مسیر عادی `on_detach` عبور می‌کند و `Ok(())` برمی‌گرداند。

## توقف منظم (graceful shutdown)

`run_pinned_with_stop` یک کارخانهٔ توقف (استاپ فکتوری) می‌گیرد。کارخانه برای هر هسته یک‌بار فراخوانی می‌شود،اما به‌محوز **کامیابیِ** هر future،رانر رویداد توقف را به هسته‌های باقی‌مانده پخش می‌کند؛ مجوز ذخیره‌شدهٔ `Notify::notify_one` کافی است تا بازهٔ «هنوز poll نشده» را پوشش دهد،درحالی‌که `notify_waiters` در نبود منتظر رویداد را از دست می‌دهد。

`itun::stop::ctrl_c` در اولین فشار Ctrl+C تکمیل می‌شود و در Unix هم‌زمان به `SIGTERM` نیز پاسخ می‌دهد. این قابلیت تنها در اولین poll در حین اجرای hio فعال می‌شود؛ بک‌اندی که نتواند سیگنال‌ها را فعال کند، future را برای همیشه معلق نگه می‌دارد تا دستگاه همچنان در حال اجرا بماند، نه اینکه فقدان زیرساخت سیگنال به خاموشی بی‌صدا منجر شود.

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
  // کارخانه برای هر هسته یک‌بار فراخوانی می‌شود؛ کاملیِ هر future باعث توقف همهٔ هسته‌ها می‌شود。
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

صفحهٔ کنترل فقط روی هسته‌ای وجود دارد که دستگیرهٔ کنترل را در دست دارد。این هسته تا پایان `on_detach` هسته‌های دیگر دستورات را پردازش می‌کند؛ انتظار برای بستن پورت محدودیت ۵ ثانیه‌ای دارد،پس هر هسته می‌تواند در detach آدرس‌ها و مسیرها را پاکسازی کند。اما بازگشت فراخوان همچنان به پایانیِ future هر هسته وابسته است،و اگر شبکهٔ خود هرگز بازنگردد،لغو اجباری انجام نمی‌شود。

`serve_local` نیز یک `stop` future را می‌پذیرد。برای نمونهٔ کامل توقفِ محوشکل (مُک) محلی به `examples/ctrl_c.rs` مراجعه کنید。

وقتی در حلقۀ رندر نیاز به پُلی‌نگ بدون انتظار (await) future دارید، از لچ `CtrlC` در [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) استفاده کنید:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Ctrl+C و SIGTERM در Unix را درون رنتایم hio فعال (arm) می‌کند.
  if !sig.watch_shutdown() {
    // ردیف فعلی درون رنتایم hio نیست،سیگنال‌ها فعال نشده‌اند。
    return;
  }
  loop {
    // یک فریم رندر می‌شود؛ در هر فریم فقط یک خوانش اتمی انجام می‌شود،future‌ای ساخته نمی‌شود。
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` و `hio_ctrl_c` یک بک‌اند سیگنال مشترک دارند。تا زمانی که `watch` / `watch_shutdown` فراخوانی نشود،خودِ داشتن لچ پردازش‌کنندۀ سیگنال فرآیند نصب نمی‌کند،و عوارض جانبی سراسری ندارد。

## کنترل پویا

هر نقطهٔ ورودی یک `CtlHandle` قابل تکثیر (کلون) به شبکهٔ مجازی می‌دهد。وظایف پایین‌دستی می‌توانند در حین اجرای دستگاه،آدرس‌ها و مسیرهای مجازی IPv6 را افزودن/حذف کنند یا MTU را تنظیم کنند。

دستگیره یک دستور ارسال (سابمیت) و برای اعمال توسط هستهٔ کنترل انتظار می‌کند: تمام مسیر بدون قفل است،خود دستور جابجا (مُوو) می‌شود نه کپی،و صف فقط هنگام افزایش ظرفیت تخصیص می‌یابد。

- دستگیره‌ای که برای یک اجرای متوقف‌شده ساخته شده،بلافاصله `Closed` برمی‌گرداند。
- دستگیره‌ای که پیش از آنکه رانرِ سرویس کنترل وجود داشته باشد ساخته شود،برای اجرای بعدی انتظار می‌کند،زیرا آن لحظه هستهٔ کنترل وجود دارد و دستورات را پردازش می‌کند。
- سرویس کنترل در پایان اجرای فعلی نسل کنونی را می‌بندد و نسل خالی جدیدی باز می‌کند،بنابراین سابمیت‌های دیررس در نبرد (رِیس) نیز `Closed` دریافت می‌کنند،نه اینکه هرگز پاسخ ندهند。

## نمونهٔ استفاده

### شبکهٔ مجازی سفارشی و کنترل پویا

با پیاده‌سازی `Vnet` بسته‌های IPv6 را از هسته پردازش کنید و از طریق `CtlSink` در زمان اجرا آدرس، مسیر یا MTU را افزودن/حذف یا تنظیم کنید:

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
    // هنگام اتصال (مَون‌ت) آدرس‌های اولیهٔ IPv6 مجازی را بنویسید。
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // برچسب‌های کَپسول‌بندی را در دمِ رزروشده به‌صورت درجایی (in-place) پیوست کنید؛ نیازی به جابه‌جایی دیتای بار (پیلود) نیست。
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // در بستهٔ نخست،آدرس،مسیر و MTU را یک‌جا تنظیم کنید تا در دسته‌های بعدی فراخوانی سیستمی تکراری انجام نشود。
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

نمونهٔ کامل و قابل اجرا را در `examples/echo_mock.rs` ببینید。

### اجرای محلی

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

`MockTunPair` در `itun::mock` قرار دارد و در ریشهٔ کِریت با‌نویاری (ری-اکسپورت) نمی‌شود؛ `CtlServer`، `serve_local` و `run_pinned_with_stop` مستقیماً از ریشهٔ `itun` وارد می‌شوند。

### توزیع چند شبکهٔ مجازی روی یک کارت شبکه

ماژول `mux` (پیش‌فرض فعال) با `ClaimTable` هم‌پوشانی پیشوند را تأیید و کمینهٔ افزایشی کنترل را صادر می‌کند و از طریق کش جریان در `MuxRouter` بسته‌ها را به شبکهٔ مجازی مربوطه توزیع می‌کند:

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
  // پارامتر سوم،MTU خودِ دستگاه است: شبکهٔ آخرینِ اعلام‌کنندۀ MTU هنگام خروج از آن برای بازیابی استفاده می‌کند。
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

نمونهٔ کامل را در `examples/mux_demo.rs` ببینید。

## رابط‌ها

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

روی هستهٔ فعلی،یک صف و یک شبکهٔ مجازی را ران می‌کند。ابتدا تأیید می‌کند `Vnet::spec` را بلوک‌های استخر می‌توانند جابجا کنند،سپس شبکه را مَون‌ت،ارسال/دریاداد را در هم می‌آمیزد و پس از توقف یا خطا `on_detach` را اجرا می‌کند。ناکامی حلقه اولویت دارد،وگرنه ناکامی جداشدن (آندِتَچ) گزارش می‌شود。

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

اجرای چسبانده به هسته بر اساس `queue_cnt`،یک شبکهٔ مجازی برای هر هسته。`Placement` سی‌پی‌وی را انتخاب می‌کند و پیش‌فرض هسته‌های عملکردی فیزیکی را ترجیح می‌دهد。بدون منبع توقف،فقط با خطای دستگاه یا پایان هستهٔ کارگر فَن‌اوت بازگشت می‌دهد。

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

مانند `run_pinned`،اما هر هسته یک future توقف دریافت می‌کند؛ کاملیِ هرکدام،توقف را به بقیه پخش می‌کند و نتیجه `Ok(())` است。تعداد هسته،توپولوژی و هندسه قبل از باز کردن دستگاه بررسی می‌شوند。

### `CtlServer::new`

یک دستگیرهٔ کنترل دستگاه همگام (سینکرون) را که قبلاً باز شده،پوش می‌دهد (ورپ)۔ هر هستهٔ دستگاه فقط باید یک نمونهٔ سرویس داشته باشد。

### `CtlServer::handle`

`CtlHandle`ای را که به نسل فعلی کنترل اشاره می‌کند،می‌سازد。پس از پایان اجرا،سابمیت دستور توسط این دستگیره `Closed` برمی‌گرداند؛ دستگیره‌هایی که قبل از شروع اجرا ساخته شده‌اند برای اجرای بعدی انتظار می‌کشند。

### `CtlServer::ctl`

دستگیرهٔ همگام دستگاهِ مالکِ سرویس را به‌صورت قرضی (برو) می‌گیرد؛ قابل استفاده برای پیکربندی پیش از اجرا یا بازخوانی پس از اجرا。

### `CtlHandle`

پیاده‌سازی `CtlSink` با `'static + Send + Sync + Clone`۔ `submit` یک `CtlCmd` را وارد صف بدون قفل می‌کند و پس از اعمال توسط هستهٔ کنترل کامل می‌شود؛ روش‌های میانبر آدرس،مسیر و MTU توسط `CtlSink` فراهم می‌شوند。

### `stop::ctrl_c`

انتظار برای اولین Ctrl+C،و همزمان `SIGTERM` روی Unix۔ به‌عنوان کارخانهٔ `run_pinned_with_stop` یا future توقف `serve_local` استفاده می‌شود۔ در نبود بک‌اند سیگنال قابل‌دسترسی،برای همیشه معوق می‌ماند。

### `open_plat`

دستگاه را بر اساس پلتفرم مقصد باز می‌کند و `(PlatCtl, Vec<PlatQueue>)` برمی‌گرداند۔ Linux رابط را بالا می‌آورد؛ macOS ابتدا صف‌ها را باز و سپس با نامِ خود صفحهٔ کنترل را می‌سازد؛ Windows یک آَدپتور و نشست Wintun را باز یا ایجاد می‌کند。

### `PlatCtl` / `PlatQueue`

نوع‌های دستگیرهٔ کنترل و صفِ پلتفرم که در زمان کامپایل انتخاب می‌شوند: Linux → `LinuxTunCtl` / `LinuxTunQueue`،macOS → `MacTunCtl` / `MacTunQueue`،Windows → `WinTunCtl` / `WinTunQueue`۔ هر دو به‌ترتیب `TunCtl` و `TunQueue<Batch = PktBatch>` را پیاده‌سازی می‌کنند。

### `Error`

خطاهای سطح پوشش‌دهی (فَسَد): `Tun(TunError)` ناکامی قرارداد را منتقل می‌کند،`Io(std::io::Error)` ناکامی‌های عمل‌سیستمیِ رنتایم یا دستگاه را منتقل می‌کند。

### `Result`

`Result<T>` مستعار `std::result::Result<T, Error>` است؛ `serve_local`، `run_pinned` و `run_pinned_with_stop` از آن استفاده می‌کنند。

## ویژگی‌های اختیاری

- `mux` (پیش‌فرض): `itun_mux` را با نام `itun::mux` با‌نویاری می‌کند تا چند شبکهٔ مجازی روی یک کارت شبکه قرار گیرد。
- `mock`: `itun_mock` را با نام `itun::mock` با‌نویاری می‌کند و یک دستگاه آزمایش بدون امتیاز ویژه فراهم می‌آورد۔ `MockTunPair` فقط از اینجا وارد می‌شود。
- `hot`: `elev` را بدون تغییر با‌نویاری می‌کند؛ `hotup` را به‌عنوان `itun::hot` و `hotup::abi` را به‌عنوان `itun::abi` با‌نویاری می‌کند،برای ارتقای امتیاز،سرویس‌های سیستمی و ارتقای داغان کتابخانه‌های پویا و فایل‌های اجرایی。
- `full`: هم‌زمان `mux`، `hot` و `mock` را فعال می‌کند。

## جزئیات بنچ‌مارک عملکرد

${ ./bench/detail.md }

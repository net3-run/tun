# itun

کتێبخانەی دەرەکی کارتێکەری ڕێکخراوی IPv6 بۆ پلاتفۆرمە جیاوازەکان، کە بنەمای [hio](https://atomgit.com/net3/hio)ە.

جیاوازی ڕووکاری کێرنێل لە Linux، macOS و Windows لەسەر کۆدی کارپێوانەکە بوش دەکاتەوە و ئەمانە دەر دەخات: چۆری ڕەخاو/بەڵگەکردنی سەرکەوتوو بۆ کەرێن، پۆڵی پێکی کەرێنێکی تکتوو، کۆنترۆڵی ناونیشان و ڕێڕەوی ماوەی کارکردن، و توانای بارکردنی ڕێکخراوە ڕێکخراوە جیاوازەکان بەسەر کارتێکەرێکی ڕێکخراوێکی تکتوودا.

جێبەجێکردنی ڕێکخراو، توونێل و ڕەوتی ئاڵوگۆڕکردن تەنیا بە پێویستکردنی ئەم کڕێتە بەبێ هەڵبژاردنی ڕاستەوخۆی بکۆڵی پلاتفۆرم.

## پشکنینی کارکردن

${ ./bench.md }

## پێکهاتەی ماودوولەکان

- [itun_trait](https://crates.io/crates/itun_trait): کۆنترۆڵی ئامێری IPv6، گۆڕینی داینامیکی ناونیشان/ڕێڕەو، و ڕووکاری ئاسانکاریی `TunQueue` و `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): پۆڵی پێکی کەرێنێکی تکتوو بەبێ کۆپی `PktPool` (بنەڕەتی 128 بایت دەرفەشانی سەرەوە و 32 بایت دەرفەشانی خوارەوە)، ڕوونکردنەوە و ڕەتکردنەوەی IPv6، ڕاستکەرەوەی RFC 1071 و ئینجینی GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): ڕیزی جیاواز بۆ هەر کەرێنێک بە `IFF_MULTI_QUEUE`، دەرهێنانی GSO/GRO ی TCP/UDP بە `IFF_VNET_HDR`، کۆنترۆڵی `AF_NETLINK` و `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` لەگەڵ `recvmsg_x` / `sendmsg_x` بۆ ڕەخاو و بەڵگەکردنی ڤێکتۆری گروپی و `ioctl` / `PF_ROUTE` ی BSD.
- [itun_win](https://crates.io/crates/itun_win): دەرفەشانی هۆرمی هاوبەشی Wintun بە IOCP بۆ چاوەڕوانی پێک، ڕێکخستنی IP Helper بە `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): کارتێکەری ڕێکخراوی ڕووخساری دوسووی دیاریکراو بەبێ مافێ تایبەت.
- [itun_mux](https://crates.io/crates/itun_mux): خشتەی پشکنینی دووبارەبوونەوەی پێشەکی، کەمترین گۆڕانی کۆنترۆڵ و ڕووبڵاوکەرەوەی ڕاستوخۆی ڕەوتی کەرێنێکی تکتوو (بنەڕەتی لەگەڵ تایبەتمەندیی `mux` دەر دەکرێتەوە).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): بەرزکردنەوەی ماف و خزمەتگوزاری سیستەمی بۆ پلاتفۆرمە جیاوازەکان، چاودێری نوێکردنەوەی ڕاستوخۆی کتێبخانەی داینامیک و فایلە جێبەجێکراوەکان و گەڕانەوەی ئاسانکاریی وەشانی کۆن (لەگەڵ تایبەتمەندیی `hot` دەر دەکرێتەوە).

بڕیاری بکۆڵی پلاتفۆرم بە ناوی کۆمپایلکردنی `PlatCtl`، `PlatQueue`، `open_plat` ڕاست دەکرێتەوە؛ ڕێچکی پێک و ڕێچکی کۆنترۆڵ هەردوویان بڵاوکردنەوەی `dyn` نییە.

## پەیوەندی لەگەڵ hio

ماوەی کارکردن، ڕەوت و چاودێری سیگناڵ هەموویان یەکگرتوون لە [hio](https://atomgit.com/net3/hio)دا، و ڕەزامەندیی بلۆکی پێک هەموو لە [hio_buf](https://crates.io/crates/hio_buf)دا یەکگرتوون.

ئەم کڕێتە تایبەتمەندییەکانی `chan` و `signal` ی hio دەکاتەوە:

- `CtlHandle` ڕەوتی بەبێ قۆڵی MPMC و یەکەی وەڵامی یەکجار لە `hio::chan` بەکاردەهێنێت بۆ گەیاندنی ڕێسەی کۆنترۆڵ لە هەر کەرێنێکەوە بۆ کەرێنی ئامێر.
- `stop::ctrl_c` چاوەڕوانی وەستانێکی یەکجار لە `hio::signal` بەکاردەهێنێت و هەمان ڕاستوخۆ لەگەڵ بکۆڵی سیگناڵی پرۆسە بەش دەکات.

بکۆڵەکانی پلاتفۆرم هەر یەک تایبەتمەندیی `watch` دەکاتەوە و بە `hio::watch::wait_raw_fd` چاوەڕوانی ئامادەبوونی تێکستەری TUN، سوکێتی کۆنترۆڵ یان ڕووداوی Wintun دەکەن، بەبێ گەڕانی بەدۆڵ.

کۆدی کارپێوانەکە تەنیا لەسەر `itun` پێویست هەیە و پێویستی بە هەڵبژاردن یان ڕێکخستنی ڕاستەوخۆی هەدڕی پلاتفۆرمی hio نییە.

## ڕێگای جێبەجێکردن

`run_pinned` `&TunCfg` و کلۆسەرێکی "دروستکردنی ڕێکخراوی ڕێکخراو بەپێی ژمارەی خاڵ" وەردەگرێت؛ `serve_local` ڕیزی کردنەوەی، ڕووکاری کۆنترۆڵ، پۆڵی پێک و ڕێکخراوی ڕێکخراوێکی تکتوو وەردەگرێت.

### `serve_local`

هەدڕی ئێستا ڕیزی تکتووێک دەگرێت، ڕەخاو و بەڵگەکردن لە چۆری تکتوودا ناوەڕاست دەکرێنەوە، گونجاو بۆ ڕاستوخۆی کەرێنێکی تکتوو، تاقیکردنەوە یان دۆسییەکان کە پێوازەر هەدڕ بەخۆی دەڕەخێنێت.

ڕەوتی کۆنترۆڵ لەسەر هەمان کەرێن بە دواوە جێبەجێ دەکرێت، بۆیە ڕێسەی کۆنترۆڵی ڕەوتە یان ڕاستوخۆیی کەرێن هەموویان کەرێنی کۆنترۆڵ دەخەنەوە، بەبێ پێویستی گەڕانی کاتی.

### `run_pinned`

بەپێی `queue_cnt` هەر کەرێنێک سەربڕاوە. ڕێکخراوی ڕێکخراوی هەر کەرێنێک بە کلۆسەر بەپێی ژمارەی خاڵ دروست دەکرێت؛ کلۆسەر دوو جار فراوان دەکرێت: پێش کردنەوەی ئامێر تەنیا `Vnet::spec` دەخوێنرێتەوە بۆ ڕەتکردنەوەی ئەو شێوانەی ناکۆکن، و دواتر لەسەر هەر کەرێنێک نموونەی ڕاستەقینەی جێبەجێکراو دروست دەکرێت. دروستکەرەوە دەبێت مافێکی تەنیا وەرنەگرێت، چونکە نموونەی تاقیکردنەوە ڕاستەوخۆ دادەپارێزێت.

پەیوەندیی ژمارەی ڕیز و ژمارەی کەرێنەکان:

- کاتێک ژمارەی ڕیزەکانی گەڕاو بکۆڵ هەموو ژمارەی کەرێنەکان دەبێت، هەر کەرێنێک ڕیزی تکتووێکی تایبەتی هەیە و ڕاستەوخۆ ئامێر دەگەڕێنێتەوە.
- کاتێک بکۆڵ تەنیا ڕیزی تکتوویەک پیشان دەدات (`utun`، Wintun)، کەرێنی ژێڕ 0 ئامێر دەگرێت و بە هاشی ڕەوت پێکەکان بۆ کەرێنەکانی تر بڵاو دەکاتەوە.
- کاتێک ژمارەی ڕیزەکان نە ژمارەی کەرێنەکانە نە 1 (0، یان زۆرتر لە تکتوویەک بەڵام نە هەموو ژمارەی کەرێنەکان) وەک پشتیوانینەبوونی بکۆڵ دادەنرێت و ڕاستەوخۆ هەڵە دەگەڕێتەوە، نەک ڕەوتەکانی ماوە بۆ کەرێنەکانی تر دابنرێن.

ڕاستوخۆی ڕێڕەوی بڵاوکردنەوە هاشی پێنجتایبەی یەکئاڕاستەیە، هەردوو ئاڕاستەی هەمان پەیوەندی لە کەرێنە جیاوازەکاندا دادەنرێن، بۆیە بارگەی هەر ڕەوتێک بەپێی ئاڕاستە جیاواز دەکرێتەوە.

کاتێک ڕەوتی ڕەوتی بڵاوکردنەوە پڕ دەبێت، وەک هەڵاتنی پێک لە کارتێکەرەوە دەمێنرێتەوە و کەرێنی کۆنترۆڵ ناگیرێتەوە. وەڵامی سەرەوە لە هەر بچووکدا نزیکەی `64 - 64/(ژمارەی کەرێنەکان+1)` بەکار دەهێنێت، بۆشایی بۆ دەرچووی هەر کەرێنێک دەبهێڵێت.

دەرچووی ڕاستەوخۆ، خاوەنی بڵاوکردنەوە و کەرێنی کارکەر هەموویان لەگەڵ وەرگرتنی پێک/ڕەوتی خوارەوە بە دواوە ڕاستوخۆ دەکرێنەوە: کاتێک `poll_tun_tx` ماوەیەکی درێژ `Pending` دەیگرێت هێشتا پێک دەگرێتەوە و وەڵامی وەستان دەداتەوە؛ دەبێت دەستڕاویشتنی هەبێت. دوای گەڕاندنەوەی `Ok(0)`، دەبێت بۆ داهاتووی وەرگرتن، وەڵامدانەوە یان ڕووداوی خوارەوە چاوەڕوان بکرێت بۆ ڕاستوخۆگەڕانەوە.

### پشکنینی شێوا

شێواوی بۆشایی پێکی وەرگیراو بە `TunCfg` دیاری دەکرێت، `Vnet::spec` تەنیا دەکرێت کەمتر پێ بخوازێت. کاتێک دەرفەشانی سەرەوە، دەرفەشانی خوارەوە یان MTU زیاتر لە نرخە ڕێکخراوەکانە، `run_pinned` پێش کردنەوەی ئامێر ئەو ڕێکخراوە ڕەت دەکاتەوە و ناکات کە بلۆکی تەنگتر لەوەی ڕەزامەندبوون بۆی بدرێتەوە.

`serve_local` `TunCfg` وەرنابگرێت، ئەم بەراوردکردنە بەردەستە بۆ پێوازەر.

### وەستان و هەڵە

هەر کەرێنێک کە تەواو ببێت (هەڵە یان stop) وەستانی هەموو کەرێنەکانی تر بڵاو دەکاتەوە؛ ڕەفتاری ڕاستەوخۆ و بڵاوکردنەوە یەکسانە.

دوای تەواوبوونی هەموو، هەڵەی کەرێنی هەڵەدار لەگەڵ ژمارەی خاڵی کەمترین دەگەڕێتەوە، نەک ئەو کە کاتێکی زووتر بووە؛ `Closed` تەنیا وەک داهێنانە، کاتێک هەڵەی ڕاستەقینە هەبێت ئەو دەگەڕێتەوە.

`run_pinned` بەخۆی پارامتری وەستان نییە، سەرچاوەی stop هەرگیز تەواو نابێت، بۆیە تەنیا بە هەڵە کۆتایی دەهێنێت. بۆ وەستانێکی ڕووخسار `run_pinned_with_stop` بەکاربهێنە، دوای تەواوبوون هەر کەرێنێک ڕەفتاری ئاسایی `on_detach` دەکات و `Ok(())` دەگەڕێنێتەوە.

## وەستانێکی ڕووخسار

`run_pinned_with_stop` دروستکەرێکی وەستان وەردەگرێت. دروستکەر هەر کەرێنێک یەکجار فراوان دەکرێت، بەڵام کاتێک **هەر** فیوچەرێک تەواو بێت، ڕوونەر ڕووداوی وەستانی بۆ کەرێنەکانی تر بڵاو دەکاتەوە؛ ڕەزامەندیی گەڕانەوەی `Notify::notify_one` بەسە بۆ داهێنانی "هێشتا poll نەکراو"، لەکاتێک `notify_waiters` بۆ چاوەڕوانەی نییە ڕووداوەکە دەداتەوە.

`itun::stop::ctrl_c` لە یەکەم Ctrl+C تەواو دەبێت، لە Unix هەروەسا وەڵامی `SIGTERM` دەداتەوە. دەبێت لە ماوەی کارکردنی hioدا یەکەم poll بکرێت بۆ چالاککردن؛ بکۆڵێک کە نەتوانێت سیگناڵ چالاک بکات فیوچەر بۆ هەتاهەتە دەپارێزێت، بۆ پاراستنی کارکردنی ئامێر، نەک بەردەستنەبوونی ئامرازە سیگناڵەکان بگۆڕێت بۆ وەستانێکی بێدەنگ.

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
  // دروستکەر هەر کەرێنێک یەکجار فراوان دەکرێت؛ کاتێک هەر فیوچەرێک تەواو بێت هەموو کەرێنەکان وەستاون دەکرێن.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

ڕووکاری کۆنترۆڵ تەنیا لەسەر کەرێنی خاوەنی ستوۆنری کۆنترۆڵ دەردەکەوێت. ئەو کەرێنە هەمیشە فەرمان دەگەڕێنێتەوە تا `on_detach` ی کەرێنەکانی تر تەواو ببێت؛ چاوەڕوانی دابخستنەوەی پۆرت 5 چرکە بەرەسە، بۆیە هەر کەرێنێک دەتوانێت لە detachدا ناونیشان و ڕێڕەو ڕووخسار بکات. بەڵام وەرگەڕانەوەی فراوان پێویستە بۆ تەواوبوونی فیوچەری هەر کەرێنێک، کاتێک ڕێکخراوە بەخۆی هەرگیز نەگەڕێتەوە ناکرێت بە زۆر بۆتە ئەنجام.

`serve_local` هەروەسا فیوچەری `stop` قەبوڵ دەکات. نموونەی تەواوی وەستانی ڕووخساری ناوخۆیی لە `examples/ctrl_c.rs` دەکرێت.

کاتێک پێویستە لە چۆری ڕوونکردنەوەدا ڕاستوخۆ بکرێت بەبێ چاوەڕوانی فیوچەر، ڕاستوخۆی `CtrlC` ی [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) بەکاربهێنە:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Ctrl+C و Unix SIGTERM لە ماوەی کارکردنی hioدا چالاک دەکاتەوە.
  if !sig.watch_shutdown() {
    // هەدڕی ئێستا لە ماوەی کارکردنی hioدا نییە، سیگناڵ چالاک نەکراوە.
    return;
  }
  loop {
    // یەک چوارچێکە ڕوون دەکاتەوە؛ هەر چوارچێکە تەنیا یەک خوێندنەوەی ئاتۆمی دەکات، فیوچەر دروست ناکات.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` و `hio_ctrl_c` هەمان بکۆڵی سیگناڵ بەش دەکەن. ماوەی کە `watch` / `watch_shutdown` فراوان نەکرێن، خاوەنی ڕاستوخۆ بەخۆی پرۆسەری سیگناڵی پرۆسە نادات، و ڕەوتی گشتی نادات.

## کۆنترۆڵی داینامیک

هەر چاودەرێک ستوۆنری کۆپی `CtlHandle` بۆ ڕێکخراوی ڕێکخراو دەداتەوە. کارەکانی ژوورەوە دەتوانن لە ماوەی کارکردنی ئامێردا ناونیشان و ڕێڕەوی ڕێکخراوی IPv6 زیاد بکەن یان لاببەن، یان MTU ڕێک بخەن.

ستوۆنر ڕێسەیەک دەنێرێتەوە و چاوەڕوانی جێبەجێکردنی لای کەرێنی کۆنترۆڵ دەکات: هەموو ماوە بەبێ قۆڵ، ڕێسەکە بەخۆی جوڵاو دەکرێت نەک کۆپیکراو، ڕیز تەنیا لە بەرفرەوانی دا دروست دەکرێت.

- ستوۆنری بۆ کارێکی تەواوبووی دروستکراو ڕاستەوخۆ `Closed` دەگەڕێنێتەوە.
- ستوۆنری لە ماوەی کە ڕوونەرێک کۆنترۆڵی خزمەت نەگرتووە دروست دەکرێت، چاوەڕوانی کارکردنی داهاتوو دەکات، چونکە ئەو کاتەیە کەرێنی کۆنترۆڵ دەبێت و ڕێسەکان دەگەڕێنێتەوە.
- خزمەتی کۆنترۆڵ لە کۆتایی کارکردندا نسلەی ئێستا دادەخاتەوە و نسلەیەکی نوێی بەتاڵ دەکاتەوە، بۆیە ڕاستوخۆی درێژخایەندە لە ڕەقابتیش `Closed` وەردەگرێت، نەک هەرگیز وەڵام نەدرێت.

## نموونەی بەکارهێنان

### ڕێکخراوی ڕێکخراوی تایبەتمەند و کۆنترۆڵی داینامیک

جێبەجێکردنی `Vnet` بۆ کارپێکردنی پێکەکانی IPv6 لە کێرنێلەوە، و بە `CtlSink` لە ماوەی کارکردندا ناونیشان، ڕێڕەو زیاد بکات یان لاببەن یان MTU ڕێک بخەت:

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
    // لە کاتی سەرکەوتن ناونیشانی ڕێکخراوی IPv6 ی سەرەتایی نووسینەوە.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // نیشانەی ڕەوت لە دەرفەشانی خوارەوە لە شوێنەکانی خۆی زیاد بکە، پێویست بە جوڵاندنی داتای بار نییە.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // لە یەکەم پێکدا یەکجار ناونیشان، ڕێڕەو زیاد بکە و MTU ڕێک بخە، بچووکەکانی داهاتوو ڕاوێژکاری سیستەم دووبارە ناکەنەوە.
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

نموونەی تەواوی جێبەجێکراو لە `examples/echo_mock.rs` دەکرێت.

### کارکردنی ناوخۆیی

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

`MockTunPair` لە `itun::mock` دەبێت و لە ڕیشای کڕێتەوە ناکرێتەوە؛ `CtlServer`، `serve_local`، `run_pinned_with_stop` ڕاستەوخۆ لە ڕیشای `itun` دەکرێنەوە.

### ڕووبڵاوکردنەوەی ڕێکخراوە ڕێکخراوە جیاوازەکان بەسەر کارتێکەرێکی ڕێکخراوێکی تکتوودا

ماودوولی `mux` کە بنەڕەتی چالاکە خشتەی ڕاستکەری `ClaimTable` بەکاردەهێنێت بۆ پشکنینی دووبارەبوونەوەی پێشەکی و گەیاندنی کەمترین گۆڕانی کۆنترۆڵ، و بە `MuxRouter` بەپێی ڕاستوخۆی ڕەوت بڵاو دەکاتەوە بۆ ڕێکخراوە ڕێکخراوەی پەیوەندیدار:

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
  // سێیەم پارامتر MTU ی خۆی ئامێرە: کاتێک کۆتایی ڕێکخراو MTU ڕادەڵێت بەردەست دەبێت بۆ گەڕاندنەوە.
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

نموونەی تەواو لە `examples/mux_demo.rs` دەکرێت.

## ڕووکارەکان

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

لە کەرێنی ئێستادا ڕیزی تکتوویەک و ڕێکخراوی ڕێکخراوێکی تکتوو دەگەڕێنێتەوە. سەرەتا پشکنین `Vnet::spec` بتوانێت بە بلۆکی پۆڵ بار بکرێت، دواتر سەرکەوتنی ڕێکخراو، ڕەخاو/بەڵگەکردنی ناوەڕاست، و دوای وەستان یان هەڵە جێبەجێکردنی `on_detach`. هەڵەی چۆر بە سەریەکین هاتوو ڕاپۆرت دەکرێت، ئەگرنابێت هەڵەی دەرهێنان ڕاپۆرت دەکرێت.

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

بەپێی `queue_cnt` هەر کەرێنێک سەربڕاوە، هەر کەرێنێک ڕێکخراوی ڕێکخراوێکی تکتوو. `Placement` CPU هەڵدەبژێرێت، بنەڕەتی کەرێنی فیزیکیی کارکردن باڵاتر دەگرێت. کاتێک سەرچاوەی وەستان نییە، تەنیا لە کاتی هەڵەی ئامێر یان کۆتایی کەرێنی کارگێڕی بڵاوکردنەوە دەگەڕێتەوە.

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

هەمان `run_pinned`ە، بەڵام هەر کەرێنێک فیوچەرێکی وەستان وەردەگرێت؛ هەرێک تەواو بێت وەستان بۆ هەموو بڵاو دەکرێتەوە و بە `Ok(())` کۆتایی دەهێنێت. ژمارەی کەرێن، تۆپۆلۆژیا و شێوا هەموویان پێش کردنەوەی ئامێر پشکنین دەکرێن.

### `CtlServer::new`

ستوۆنری کۆنترۆڵی هەمڕۆی ئامێرێکی کردنەوەی وە دەگرێت. هەر کەرێنی ئامێرێک تەنیا یەک نموونەی خزمەت دەبێت.

### `CtlServer::handle`

`CtlHandle` بۆ نسلەی کۆنترۆڵی ئێستا دروست دەکات. دوای تەواوبوونی کارکردن ئەم ستوۆنرە ڕێسە دەنێرێتەوە و `Closed` دەگەڕێنێتەوە؛ ستوۆنری کە پێش دەستپێکردنی کارکردن دروست کرابێت چاوەڕوانی کارکردنی داهاتوو دەکات.

### `CtlServer::ctl`

ستوۆنری هەمڕۆی ئامێری خزمەت بە بەکارهێنانەوە دەخاتەڕێک، بۆ ڕێکخستنی پێش کارکردن یان خوێندنەوەی دوای کارکردن.

### `CtlHandle`

`CtlSink` جێبەجێ دەکات، `'static + Send + Sync + Clone`. `submit` `CtlCmd` بۆ ڕیزی بەبێ قۆڵ دەنێرێتەوە و دوای جێبەجێکردنی لای کەرێنی کۆنترۆڵ تەواو دەبێت؛ ڕێگایانە خێرایەکانی ناونیشان، ڕێڕەو و MTU لەلایەن `CtlSink` دەر دەکرێن.

### `stop::ctrl_c`

چاوەڕوانی یەکەم Ctrl+C دەکات، لە Unix هەروەسا چاوەڕوانی `SIGTERM` دەکات. وەک دروستکەری `run_pinned_with_stop` یان فیوچەری وەستانی `serve_local` بەکاردەهێنرێت. کاتێک بکۆڵی سیگناڵی بەردەست نییە بۆ هەتاهەتە دەپارێزێت.

### `open_plat`

بەپێی پلاتفۆڕمی دۆست ئامێر دەکرێتەوە و `(PlatCtl, Vec<PlatQueue>)` دەگەڕێنێتەوە. Linux ڕووکارەکە لەرزاندنەوە؛ macOS سەرەتا ڕیز دەکاتەوە و دواتر بە ناوێکی ڕووکاری کۆنترۆڵ دروست دەکات؛ Windows ئاداپتەری Wintun و چاودێری دەکاتەوە یان دروستی دەکات.

### `PlatCtl` / `PlatQueue`

جۆری ستوۆنری کۆنترۆڵ و ڕیزی پلاتفۆرم کە لە کاتی کۆمپایلکردن هەڵدەبژێردرێن: Linux بۆ `LinuxTunCtl` / `LinuxTunQueue`، macOS بۆ `MacTunCtl` / `MacTunQueue`، Windows بۆ `WinTunCtl` / `WinTunQueue`. هەردوویان بە پێی `TunCtl` و `TunQueue<Batch = PktBatch>` جێبەجێ دەکەن.

### `Error`

هەڵەی دەرەکی: `Tun(TunError)` شیکردنەوەی ڕووکار نەسەنکەر، `Io(std::io::Error)` شیکردنەوەی هەڵەی سیستەمی ئۆپەراتیڤی ماوەی کارکردن یان ئامێر.

### `Result`

`Result<T>` ناوی تر بۆ `std::result::Result<T, Error>`ە، `serve_local`، `run_pinned` و `run_pinned_with_stop` ئەمانە بەکاردەهێنن.

## تایبەتمەندییە هەڵبژێردارەکان

- `mux` (بنەڕەتی): `itun_mux` وەک `itun::mux` دەخاتەوە، بە کارتێکەرێکی ڕێکخراوێکی تکتوو ڕێکخراوە ڕێکخراوە جیاوازەکان دەگرێتەوە.
- `mock`: `itun_mock` وەک `itun::mock` دەخاتەوە، ئامێری تاقیکردنەوەی بەبێ ماف پێشکەش دەکات. `MockTunPair` تەنیا لەمێوە دەکرێت.
- `hot`: `elev` وەک خۆی دەخاتەوە؛ `hotup` وەک `itun::hot` دەخاتەوە، `hotup::abi` وەک `itun::abi` دەخاتەوە، بۆ بەرزکردنەوەی ماف، خزمەتگوزاری سیستەم، نوێکردنەوەی ڕاستوخۆی کتێبخانەی داینامیک و فایلە جێبەجێکراوەکان.
- `full`: هەموو `mux`، `hot` و `mock` هاوبەش دەچالاک دەکات.

## وردەکاریی پشکنینی کارکردن

${ ./bench/detail.md }

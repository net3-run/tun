# itun

[hio](https://atomgit.com/net3/hio) ئاساسىدا قۇرۇلغان كۆپ پىلاتفورمىلىق IPv6 ۋىرتۇئال تارماق كارتىسى فاساد كۇتۇپخانىسى.

بىزنېس كودىغا Linux، macOS ۋە Windows نىڭ يادرى ئىنتېرفېيسى پەرقىنى يوشۇرۇپ، يادرىغا باغلىنغان يۈكلەش/ئېلىش چەمبىرىكى، يەككە يادرى پاكېت كۆپۈرىكى، ئىجرا ۋاقتىدىكى ئادرېس ۋە يول تاللاش نىزىمىسىسى، ۋە بىر ۋىرتۇئال تارماق كارتىسى ئارقىلىق بىر قانچە ۋىرتۇئال تورنى قوللاش ئىمكىنىنى تەمىنلەيدۇ.

تور، توننىل ۋە ھەمىلەش پروتىئولى ئىجرا قىلىشى ئۈچۈن پەقەت بۇ crate غا تايانلاشلا يېتەرلىك، پىلاتفورمىلىق ئارقا قاتلامنى بىۋاسىتە تاللاش شەرت ئەمەس.

## ئىشلىتىش سۈرئەت تەھلىتىلىنىشى

${ ./bench.md }

## ماژۇل تۈزۈلۈشى

- [itun_trait](https://crates.io/crates/itun_trait)：IPv6 ئۈسكۈنىنى نىزىمىسلىشى، دىنامىك ئادرېس/يول تاللاش ئۆزگىرىشى، `TunQueue` ۋە `Vnet` ئاسىنخرون كېلىشىمى.
- [itun_pkt](https://crates.io/crates/itun_pkt)：نۇلغا تەڭشەلگەن يەككە يادرى `PktPool` (دېفولت 128 بايت بېشقا رېزېرۋ ۋە 32 بايت تۇيۇق رېزېرۋ)، IPv6 تاللاش ۋە سۈزۈلۈش، RFC 1071 تەكشۈرۈش يىلتىزى ۋە GRO/GSO دىۋىرى.
- [itun_linux](https://crates.io/crates/itun_linux)：`IFF_MULTI_QUEUE` ھەر يادرىگە ئايرىم تۈركۈم، `IFF_VNET_HDR` TCP/UDP GSO/GRO يۈك ئۆتۈرۈش، `AF_NETLINK` نىزىمىس ۋە `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` بىلەن `recvmsg_x` / `sendmsg_x` پارچىلىق ۋېكتورلۇق يۈكلەش/ئېلىش، BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win)：Wintun ئورتاق ھۆججەت ھالقا ئارقىلىق IOCP غا تۇتاش ۋە پاكېت سەپلىنىشى، IP Helper ئارقىلىق `DadTransmits = 0` قۇرۇلۇشى.
- [itun_mock](https://crates.io/crates/itun_mock)：ئالاھىدە ھوقۇقسىز، ئېنىق ئىككى تەرەپلىك سىمۇلىتسىيە تارماق كارتىسى.
- [itun_mux](https://crates.io/crates/itun_mux)：پرىفېكس ئۆز-ئارا تۇيۇلۇش تەكشۈرۈش جەدۋىلى، ئەڭ كىچىك نىزىمىس ئۆزگىرىش ۋە يەككە يادرى ئاقىم تېپىش بۆلگۈچى (دېفولت `mux` خۇسۇسىيىتى بىلەن قوزغىتىلىدۇ).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：كۆپ پىلاتفورمىلىق ھوقۇق ئۆستۈرۈش ۋە سىستېما مۇلازىمىتى، دىنامىك كۇتۇپخانا ۋە ئىجرا قىلىش فەيلىنىڭ جىلدا كۆتۈرۈش نەزەرىتى ۋە كۆنە ۋەرسىيەنىڭ ئاسىنخرون قايتۇرۇلۇشى (`hot` خۇسۇسىيىتى بىلەن قوزغىتىلىدۇ).

پىلاتفورمىلىق ئارقا قاتلاملارنى كونپىلىرلىنىش ۋاقتىدىكى ئالاۋە نام `PlatCtl`، `PlatQueue`، `open_plat` ئارقىلىق تاللايدۇ؛ پاكېت يولى ۋە نىزىمىس يولىدا `dyn` تارقىتىش يوق.

## hio بىلەن مۇناسىۋىتى

ئىجرا ۋاقتى، ئاقىم ۋە سىگنال بىر تەرەپ قىلىش ئاللىبۇرۇن [hio](https://atomgit.com/net3/hio) غا بىرلەشتۈرۈلگەن؛ پاكېت بۆلەك ماسىلاشتۇرۇش [hio_buf](https://crates.io/crates/hio_buf) غا بىرلەشتۈرۈلگەن.

بۇ crate hio نىڭ `chan` ۋە `signal` خۇسۇسىيىتىنى ئاچىدۇ:

- `CtlHandle` `hio::chan` نىڭ قۇلۇپسىز MPMC ئاقىمى ۋە بىر قېتىملىق جاۋاب بىرلىكىنى ئىشلىتىپ، نىزىمىس بۇيرۇقىنى ھەر قانداق يادرىدىن ئۈسكۈنى يادرىگە ئەۋەتىدۇ.
- `stop::ctrl_c` `hio::signal` نىڭ بىر قېتىملىق توختاش كۆزىتىشىنى ئىشلىتىدۇ، پروتسېس سىگنال ئارقا قاتلىمى بىلەن ئوخشاش بىر لىچنى ئورتاق ئىشلىتىدۇ.

پىلاتفورمىلىق ئارقا قاتلاملار ھەر ئۆزى `watch` خۇسۇسىيىتىنى ئاچىدۇ؛ `hio::watch::wait_raw_fd` ئارقىلىق TUN تەسۈپلىكى، نىزىمىس سوكتى ياكى Wintun ۋەقەسىنىڭ ئايازلۇقىنى سەپلىنىدۇ، بوش دەۋرلىك سەپلىنمەيدۇ.

بىزنېس كودى پەقەت `itun` غا تايانلىنىدۇ، hio نىڭ پىلاتفورمىلىق ھەرىكەتلىتىغۇچىسىنى بىۋاسىتە تاللاش ياكى تەڭشەش شەرت ئەمەس.

## ئىجرا ئۇسۇلى

`run_pinned` `&TunCfg` ۋە «تۆۋەن كۆرسەتكۈچ بويىچە ۋىرتۇئال تور قۇرۇش» بېلەنچۈكىنى قوبۇل قىلىدۇ؛ `serve_local` ئاللىبۇرۇن ئېچىلغان تۈركۈم، نىزىمىس تەرىپى، پاكېت كۆپۈرىكى ۋە بىر ۋىرتۇئال توردىن قۇرۇلغان.

### `serve_local`

ھازىرقى ئۇسلۇب بىر تۈرگۈمنى مۇستەقىل ئىگىلەيدۇ؛ يۈكلەش/ئېلىش ئوخشاش بىر دەۋردە ئالماشتۇرۇپ ئىجرا قىلىنىدۇ، يەككە يادرى يۆتكىلىشى، سىناق ياكى قوشۇن قىلغۇچ ئۇسلۇبىنى ئۆزى بوشقۇنلىق قىلىش قىلغۇچ قىلىنغان ئەھۋاللارغا ماس كېلىدۇ.

نىزىمىس ئاقىمى ئوخشاش يادرىدا پاراللېل ھەرىكەتلەندۈرىلىدۇ، شۇڭا يەرلىك ياكى يادرى ئارلىقىدا سۇنۇلغان نىزىمىس بۇيرۇقى نىزىمىس يادرىنى ئويغىتا ئالايدۇ، مۇنەۋۋەتلىك دەۋرلىك سەپلىنىشكە تايانمايدۇ.

### `run_pinned`

`queue_cnt` بويىچە يادرىغا باغلىپ ئىجرا قىلىنىدۇ. ھەر يادرىنىڭ ۋىرتۇئال تورى بېلەنچۈك ئارقىلىق تۆۋەن كۆرسەتكۈچ بويىچە قۇرۇلىدۇ؛ بېلەنچۈك ئىككى قېتىم قوشۇلىدۇ: ئۈسكۈنىنى ئېچىشتىن بۇرۇن پەقەت `Vnet::spec` نى ئوقۇپ سېغىلمىگەن گېئومېتىرىيەنى رىدۇ قىلىدۇ، ئاندىن شۇ يادرىدا ھەقىقىي ئىجرا بولىدىغان مىسالنى قۇرۇيدۇ. قۇرغۇچ قۇلۇپسىز رېسۇرسنى ئىگىلەپ بولمايدۇ، چۈنكى تەكشۈرۈش مىسالى ئازاردا تاشلىنىدۇ.

تۈركۈم سانى بىلەن يادرى سانىنىڭ ماس كېلىشى:

- ئارقا قاتلام قايتۇرغان تۈركۈم سانى يادرى سانىغا تەڭ بولسا، ھەر يادرى بىر تۈرگۈمنى مۇستەقىل ئىگىلەيدۇ، ئۈسكۈنىنى بىۋاسىتە ھەرىكەتلەندۈرىدۇ.
- ئارقا قاتلام پەقەت بىر تۈرگۈم كۆرسىتىدۇ (`utun`، Wintun) بولسا، 0-يادرى ئۈسكۈنىنى ئىگىلەيدۇ، ۋە ئاقىم هاشى بويىچە پاكېتلارنى قالغان يادرىلارغا تارقاتىدۇ.
- تۈركۈم سانى يادرى سانىمۇ بولمىسۇن، 1مۇ بولمىسۇن (0 ياكى تېخىمۇ كۆپ ئەمما يادرى سانىغا تەڭ ئەمەس) بولسا، ئارقا قاتلام قوللىمايدۇ دەپ بىۋاسىتە خاتالىق قايتۇرىدۇ، قالغان تۈرگۈملەرنى كۆپ يادرىغا زۆر مەجبۇرلاپ بۆلۈشتۈرمەيدۇ.

تارقاتقۇچنىڭ يول تاللاش ئاچقۇچى بىر تەرەپلىك بەش ئېلېمېنت هاشى؛ بىر ئۇلانمىنىڭ ئىككى يۆنىلىشى ئوخشىمىغان يادرىلارغا توغرا كېلىدۇ، شۇڭا ھەر ئاقىم ھالىتى يۆنىلىش بويىچە ئايرىلىشى كېرەك.

تارقاتقۇچ يولىنىڭ ئاقىمى تولاپ كەتسە، تارماق كارتىسى پاكېت يۈكسىرىشىدەك بىر تەرەپ قىلىنىدۇ، نىزىمىس يادرى توسۇلمايدۇ. ئۈستۈن تەرەپ جاۋابى ھەر پارتىيە ئەڭ كۆپ `64 - 64/(يادرى سانى+1)` نى بوشىتىدۇ، بۇ يادرىنىڭ ئۆزىنىڭ چىقىشىغا ئورۇن ساقلايدۇ.

بىۋاسىتە ئۇلانما، تارقاتقۇچ ئىگىسى ۋە خىزمەت يادرىنىڭ چىقىشى ھەممىسى پاكېت ئېلىش/تۆۋەن تەرەپ بىلەن پاراللېل دەۋرلىك سەپلىنىدۇ: `poll_tun_tx` ئۇزۇن ۋاقىت `Pending` بولسىمۇ يەنىلا پاكېت ئېلىپ توختاشقا جاۋاب بېرەلەيدۇ؛ ئۇ بىكار قىلىش مۇمكىن بولۇشى كېرەك. `Ok(0)` قايتۇرۇلغاندىن كېيىن، كېيىنكى پاكېت ئېلىش، جاۋاب پاكېتى ياكى تۆۋەن تەرەپ ۋەقەسى كەلگۈچە قايتا سەپلىنمەيدۇ.

### گېئومېتىرىيە تەكشۈرۈشى

پاكېت ئېلىش بۇفرىنىڭ گېئومېتىرىيەسى `TunCfg` تەرىپىدىن بەلگىلىنىدۇ، `Vnet::spec` پەقەت ئازراقلا سۈرەتسىز بىلەن تەلەپ قىلالايدۇ. بېشقا رېزېرۋ، تۇيۇق رېزېرۋ ياكى MTU قۇرۇلۇش قىممىتىدىن ئېشىپ كەتسە، `run_pinned` ئۈسكۈنىنى ئېچىشتىن بۇرۇن شۇ تورنى رىدۇ قىلىدۇ، ۋەدەدىن تار بۆلەكنى ئۇنىڭغا بەرمەيدۇ.

`serve_local` دا `TunCfg` گە ئېرىشەلمەيدۇ، بۇ تەكشۈرۈشنى قوشۇن قىلغۇچ ئۆزىگە ئالىدۇ.

### توختاش ۋە خاتالىقلار

ھەر قانداق يادرى تاماملاش (خاتالىق ياكى stop) قالغان يادرىلارنى توختىتىش ئېلانىنى تارقاتىدۇ، بىۋاسىتە ئۇلانما ۋە تارقاتقۇچ ھەرىكىتى بىر خىل.

ھەممىسى تاماملاشقاندىن كېيىن تۆۋەن كۆرسەتكۈچى ئەڭ كىچىك بولغان مەغلۇپ يادرىنىڭ خاتالىقى قايتۇرۇلىدۇ، ۋاقىت جەھەتتىن ئەڭ بۇرۇنقىسى ئەمەس؛ `Closed` پەقەت ئاستىدىن تۇتقۇچ سۈپىتىدە ئىشلىتىلىدۇ، ھەقىقىي خاتالىق بار بولسا ھەقىقىي خاتالىق قايتۇرىلىدۇ.

`run_pinned` ئۆزىدە توختاش پارامېتىرى يوق، stop مەنبەيى ھەرگىز تاماملانمايدۇ، شۇڭا پەقەت خاتالىق بىلەن تاماملىنالايدۇ. تازا توختاش كېرەك بولسا `run_pinned_with_stop` نى ئىشلىتىڭ، تاماملاشقاندىن كېيىن ھەر يادرى نورمال `on_detach` دىن ئۆتۈپ `Ok(())` قايتۇرىدۇ.

## مۇلايىم توختاش

`run_pinned_with_stop` بىر توختاش فابرىكىنى قوبۇل قىلىدۇ. فابرىكا ھەر يادرىگە بىر قېتىم قوشۇلىدۇ، ئەمما **ھەر قانداق بىر** future تاماملانسا، runner توختاش ۋەقەسىنى قالغان يادرىلارغا تارقاتىدۇ؛ `Notify::notify_one` نىڭ ساقلانغان رۇخسىتى «ھەلە poll قىلىنمىغان» دەرئەنى قاپلىيالايدۇ، ئەمما `notify_waiters` سەپلىنىۋاتقان بولمىسا ۋەقە يوقىلىدۇ.

`itun::stop::ctrl_c` بىرىنچى Ctrl+C دە تاماملىنىدۇ، Unix تېخى `SIGTERM` قا جاۋاب بېرىدۇ. ئۇ hio ئىجرا ۋاقتىدا بىرىنچى قېتىم poll قىلىنغاندا قوراللىنىدۇ؛ سىگنالنى قوراللىيالمىغان ئارقا قاتلام future نى مەڭگۈلۈك تۇتۇپ قالىدۇ، شۇنداقلا ئۈسكۈنىنى ئىشلەش ھالىتىدە ساقلايدۇ، يوق سىگنال قۇرۇلمىسىنى ساقىق توختاشقا ئايلاندۇرمايدۇ.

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
  // فابرىكا ھەر يادرىگە بىر قېتىم قوشۇلىدۇ؛ ھەر قانداق بىر future تاماملانسا ھەممە يادرى توختىتىلىدۇ.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

نىزىمىس تەرىپى پەقەت نىزىمىس دەستۈرىنى تۇتقان يادرىدا مەۋجۇت. شۇ يادرى قالغان يادرىلارنىڭ `on_detach` تاماملانغانغىچە بۇيرۇقلارنى بىر تەرەپ قىلىدۇ؛ پورت تاقىلىشىنى سەپلىنىش 5 سېكۇنت چەكلىكى بار، شۇڭا ھەر يادرى detach دا ئادرېس ۋە يول تاللاشنى تازىلىيالايدۇ. ئەمما قوشۇن قايتۇرۇلىشى ھەر يادرى future نىڭ تاماملىنىشىغا باغلىق، تور ئۆزى ھەرگىز قايتۇرمايسا زۆر بىكار قىلىنمايدۇ.

`serve_local` مۇ `stop` future نى قوبۇل قىلىدۇ. تولۇق يەرلىك سىمۇلىتسىيە توختاش مىسالى `examples/ctrl_c.rs` تە ۋار.

رەنگە بېرىش چەمبىرىكىدە future سەپلىنمەي دەۋرلىك سەپلىنمەك بولسا، [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) نىڭ `CtrlC` لىچىنى ئىشلىتىڭ:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio ئىجرا ۋاقتىدا Ctrl+C ۋە Unix SIGTERM نى قوراللىنىدۇ.
  if !sig.watch_shutdown() {
    // ھازىرقى ئۇسلۇب hio ئىجرا ۋاقتىدا ئەمەس، سىگنال قوراللىنمىغان.
    return;
  }
  loop {
    // بىر كادىر رەنگە بېرىدۇ؛ ھەر كادىردە پەقەت بىر قېتىم ئاتوملۇق ئوقۇش قىلىنىدۇ، future قۇرۇلمايدۇ.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ۋە `hio_ctrl_c` ئوخشاش بىر سىگنال ئارقا قاتلامنى ئورتاق ئىشلىتىدۇ. `watch` / `watch_shutdown` قوشۇلمىسا، لىچنى تۇتۇش ئۆزى پروتسېس قوشۇن بىر تەرەپ قىلغۇچنى ئورنىتمايدۇ، دۇنياۋى يان تەسىرمۇ پەيدا قىلمايدۇ.

## دىنامىك نىزىمىس

ھەر كىرىش يولى كۆچۈرۈشكە بولىدىغان `CtlHandle` نى ۋىرتۇئال تورغا بېرىدۇ. تۆۋەن ئاقىم ۋەزىپىلىرى ئۈسكۈنى ئىشلەۋاتقاندا ۋىرتۇئال IPv6 ئادرېس ۋە يول تاللاشنى قوشۇپ/چىقىرىۋېتىش، ياكى MTU نى تەڭشەش مۇمكىن.

دەستۇر بىر بۇيرۇقنى سۇنىپ نىزىمىس يادرىنىڭ قوللىنىشىنى سەپلىنىدۇ: ھەممە جەرياندا قۇلۇپ يوق، بۇيرۇق ئۆزى يۆتكەلىدۇ كۆچۈرۈلمەيدۇ، تۈركۈم پەقەت كېڭەيتىلگەندە ماسىلاشتۇرۇلىدۇ.

- تاماملانغان ئىجرا ئۈچۈن قۇرۇلغان دەستۇر دەسلەپتە `Closed` قايتۇرىدۇ.
- ھازىرچە runner نىزىمىس مۇلازىمىتىنى تۇتالماي تۇرغاندا قۇرۇلغان دەستۇر كېيىنكى ئىجرانى سەپلىنىدۇ، چۈنكى ئۇ ۋاقىت نىزىمىس يادرى مەۋجۇت ۋە بۇيرۇقنى بىر تەرەپ قىلىدىغان ۋاقىت.
- نىزىمىس مۇلازىمىتى ئىجرا تاماملانغاندا ھازىرقى دۆۋرنى تاقاپ يېڭى بوش دۆۋرنى ئاچىدۇ، شۇڭا مۇسابىقە ھالىتىدە كېچىككەن سۇنىشلارمۇ `Closed` ئالىدۇ، ھەرگىز جاۋابسىز قالمايدۇ.

## ئىشلىتىش كۆرسىتىلىشى

### ئۆز ۋىرتۇئال تەسىمەن تور ۋە دىنامىك نىزىمىس

`Vnet` نى ئىجرا قىلىپ يادرىدىن كەلگەن IPv6 پاكېتلىرىنى بىر تەرەپ قىلىدۇ، ۋە `CtlSink` ئارقىلىق ئىجرا ۋاقتىدا ئادرېس، يول تاللاشنى قوشۇپ/چىقىرىۋېتىش ياكى MTU نى تەڭشەيدۇ:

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
    // ئۇلغاندا دەسلەپكى ۋىرتۇئال IPv6 ئادرېسىنى يازىدۇ.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // رېزېرۋ قىلىنغان تۇيۇققا ئورنىدا قاپلاش بەلگىسىنى قوشىدۇ، مەزمۇننى يۆتكەشكە بولمايدۇ.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // بىرىنچى پاكېتتە ئادرېس، يول تاللاشنى قوشۇپ MTU نى بىر قېتىمدا تەڭشەيدۇ، كېيىنكى پارتىيەلەردە سىستېما قوشۇنى تەكرارلانمايدۇ.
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

تولۇق ئىجرا قىلىش مۇمكىن بولغان مىسال `examples/echo_mock.rs` تە ۋار.

### يەرلىك ئىجرا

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

`MockTunPair` `itun::mock` تە ۋار، crate ئۈستىدە قايتا ئېلان قىلىنمايدۇ؛ `CtlServer`، `serve_local`، `run_pinned_with_stop` بولسا ۋاسىتەسىز `itun` ئۈستىدىن كىرۈلىدۇ.

### كۆپ ۋىرتۇئال تور بىر تارماق كارتىسىنى ئورتاق ئىشلىتىپ ئاقىم بۆلۈش

دېفولت ئېچىلغان `mux` ماژۇلى `ClaimTable` ئارقىلىق پرىفېكس ئۆز-ئارا تۇيۇلۇشنى تەكشۈرۈپ ئەڭ كىچىك نىزىمىس ئۆزگىرىشنى تۆۋەن ئاقىمغا يۆتكەيدۇ، `MuxRouter` ئارقىلىق ئاقىم تېپىشى بويىچە ماس ۋىرتۇئال تورغا تارقاتىدۇ:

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
  // ئۈچىنچى پارامېتر ئۈسكۈنىنىڭ ئۆزىنىڭ MTU سى: ئاخىرقى MTU ئېلان قىلغان تور چىققاندا ئۇنى بىلەن قايتۇرىدۇ.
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

تولۇق مىسال `examples/mux_demo.rs` تە ۋار.

## ئىنتېرفېيس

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

ھازىرقى يادرىدا بىر تۈرگۈم ۋە بىر ۋىرتۇئال تورنى ھەرىكەتلەندۈرىدۇ. ئالدى بىلەن `Vnet::spec` نىڭ كۆپۈرەك بۆلەك قىلچىلىيالايدىغانلىقىنى تەكشۈرىدۇ، ئاندىن تورنى ئۇلايدۇ، يۈكلەش/ئېلىشنى ئالماشتۇرىدۇ، توختاش ياكى خاتالىقتىن كېيىن `on_detach` نى ئىجرا قىلىدۇ. چەمبەك خاتالىقى ئالدىراپلىق ئېلان قىلىنىدۇ، ئەكسىچە ئۇلتۇرۇش خاتالىقى ئېلان قىلىنىدۇ.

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

`queue_cnt` بويىچە يادرىغا باغلىپ ئىجرا قىلىنىدۇ، ھەر يادرىگە بىر ۋىرتۇئال تور. `Placement` CPU نى تاللايدۇ، دېفولتتا فىزىكىلىق ئىشلىتىش يادرىسىغا ئالدىراپلىق بېرىلىدۇ. توختاش مەنبەيى بولمىسا پەقەت ئۈسكۈنى خاتالىقى ياكى تارقاتقۇچ خىزمەت يادرىسى تاماملانغاندا قايتۇرىدۇ.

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

`run_pinned` بىلەن ئوخشايدۇ، ئەمما ھەر يادرىگە بىر توختاش future بېرىلىدۇ؛ ھەر قانداق بىرى تاماملانسا توختاش ئېلانى تارقاتىلىدۇ، `Ok(())` بىلەن تاماملىنىدۇ. يادرى سانى، توپولوگىيە ۋە گېئومېتىرىيە ھەممىسى ئۈسكۈنىنى ئېچىشتىن بۇرۇن تەكشۈرۈلىدۇ.

### `CtlServer::new`

ئاللىبۇرۇن ئېچىلغان ھەمخۇمۇر ئۈسكۈنى نىزىمىس دەستۈرىنى چۈشۈرىدۇ. ھەر ئۈسكۈنى يادرىسىدە پەقەت بىر مۇلازىمەت مىسالى بولۇشى كېرەك.

### `CtlServer::handle`

ھازىرقى نىزىمىس دۆۋرىنى نىشانىلاشقان `CtlHandle` قۇرۇيدۇ. ئىجرا تاماملانغاندىن كېيىن بۇ دەستۇر بۇيرۇق سۇنسا `Closed` قايتۇرىدۇ؛ ئىجرا باشلىنىشتىن بۇرۇن قۇرۇلغان دەستۇر كېيىنكى ئىجرانى سەپلىنىدۇ.

### `CtlServer::ctl`

مۇلازىمەت تۇتقان ھەمخۇمۇر ئۈسكۈنى دەستۈرىنى قارايدۇ، ئىجراتىن بۇرۇن تەڭشەش ياكى ئىجراتىن كېيىن قايتا ئوقۇشقا ئىشلىتىلىدۇ.

### `CtlHandle`

`CtlSink` نى ئىجرا قىلىدۇ، `'static + Send + Sync + Clone`. `submit` `CtlCmd` نى قۇلۇپسىز تۈرگۈمگە سۇنىپ نىزىمىس يادرى قوللانغاندىن كېيىن تاماملايدۇ؛ ئادرېس، يول تاللاش ۋە MTU نىڭ قولايلىق ئۇسۇللىرى `CtlSink` تەرىپىدىن تەمىنلىنىدۇ.

### `stop::ctrl_c`

بىرىنچى Ctrl+C نى سەپلىنىدۇ، Unix تە تېخى `SIGTERM` نى سەپلىنىدۇ. `run_pinned_with_stop` نىڭ فابرىكى ياكى `serve_local` نىڭ stop future سى سۈپىتىدە ئىشلىتىلىدۇ. ئىشلىتىش مۇمكىن بولغان سىگنال ئارقا قاتلام بولمىسا مەڭگۈلۈك تۇتۇپ قالىدۇ.

### `open_plat`

نىشان پىلاتفورمىغا ئاساسەن ئۈسكۈنىنى ئېچىپ `(PlatCtl, Vec<PlatQueue>)` قايتۇرىدۇ. Linux ئىنتېرفېيسنى ئالدىراپ قويىدۇ؛ macOS ئالدى بىلەن تۈرگۈمنى ئېچىپ ئاندىن ئۇنىڭ ئىسمى بىلەن نىزىمىس تەرىپىنى قۇرىدۇ؛ Windows Wintun ئاداپتېرى ۋە سەسسىيەنى ئېچىدۇ ياكى قۇرىدۇ.

### `PlatCtl` / `PlatQueue`

كونپىلىرلىنىش ۋاقتىدا تاللانغان پىلاتفورمىلىق نىزىمىس دەستۈرى ۋە تۈرگۈم تىپى: Linux ئۈچۈن `LinuxTunCtl` / `LinuxTunQueue`، macOS ئۈچۈن `MacTunCtl` / `MacTunQueue`، Windows ئۈچۈن `WinTunCtl` / `WinTunQueue`. ئىككىسى ماس ھالدا `TunCtl` ۋە `TunQueue<Batch = PktBatch>` نى ئىجرا قىلىدۇ.

### `Error`

فاساد قاتلام خاتالىقلىرى: `Tun(TunError)` ھەمىلىش كېلىشىمى مەغلۇپ بولۇشى، `Io(std::io::Error)` ئىجرا ۋاقتى ياكى ئۈسكۈنىنىڭ ئوپېراتسىيە سىستېمىسى مەغلۇپ بولۇشى.

### `Result`

`Result<T>` `std::result::Result<T, Error>` نىڭ ئالاۋە نامى، `serve_local`، `run_pinned` ۋە `run_pinned_with_stop` بۇنى ئىشلىتىدۇ.

## تاللاشقا بولىدىغان خۇسۇسىيەتلەر

- `mux` (دېفولت): `itun_mux` نى `itun::mux` سۈپىتىدە قايتا ئېلان قىلىدۇ، بىر تارماق كارتىسى ئارقىلىق كۆپ ۋىرتۇئال تورنى قوللايدۇ.
- `mock`: `itun_mock` نى `itun::mock` سۈپىتىدە قايتا ئېلان قىلىدۇ، ھوقۇقسىز سىناق ئۈسكۈنىسىنى تەمىنلەيدۇ. `MockTunPair` پەقەت بۇ يەردىن كىرۈلىدۇ.
- `hot`: `elev` نى ئىسسىن ئۆلچىدە قايتا ئېلان قىلىدۇ؛ `hotup` نى `itun::hot` سۈپىتىدە، `hotup::abi` نى `itun::abi` سۈپىتىدە قايتا ئېلان قىلىدۇ، ھوقۇق ئۆستۈرۈش، سىستېما مۇلازىمىتى، دىنامىك كۇتۇپخانا ۋە ئىجرا قىلىش فەيلىنىڭ جىلدا كۆتۈرۈشى ئۈچۈن.
- `full`: `mux`، `hot` ۋە `mock` نى بىرگە ئاچىدۇ.

## ئىشلىتىش سۈرئەت تەھلىتىلىنىش تەپسىلاتى

${ ./bench/detail.md }

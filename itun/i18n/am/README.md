# itun

በ [hio](https://atomgit.com/net3/hio) ላይ የተመሰረተ ዋሃደረ-ፕላትፎርም IPv6 ቨርቹዋል ኔትወርክ ካርድ ፋሳደ መጽሐፍ።

ኬርነል ግንኙነቶችን በሊኒክስ፣ ማክኦስ እና ዊንዶውስ መካከል ያለውን ልዩነት ከንግድ ኮድ ያቸው፤ ለኮር የተያያዘ የመቀበያ/የመላኪያ ዙር፣ የአንድ-ኮር ፓኬት ገጣሽ፣ በሮጌታይም ያለ አድራሻ እና መንገድ ቁጥር፣ እና በአንድ ቨርቹዋል ካርድ ላይ በርካታ ቨርቹዋል ኔትወርኮችን የመያዝ ችሎታ ይሰጣል።

የኔትወርክ፣ የቱናል እና የትራንስፖርት ፕሮቶኮል ዕሳራቶችን ለማፈጸም እነገ ለዚህ crate ብቻ መመላት ያስፈልጋል፤ ፕላትፎርም ባክ-ኤንድን በቀጥታ ማስገድብ አያስፈልግም።

## የፍጥነት ፈተና

${ ./bench.md }

## የሞጁል አቀማመጥ

- [itun_trait](https://crates.io/crates/itun_trait)፦ IPv6 መሳሪያ ቁጥር፣ ተለዋዋጭ አድራሻ/መንገድ ለውጦች፣ `TunQueue` እና `Vnet` አሲንክ ኪያነቶች።
- [itun_pkt](https://crates.io/crates/itun_pkt)፦ ዜሮ-ማጽፋት የአንድ-ኮር `PktPool` (ቋሚ 128 ባይት ግራንት ምክግብ እና 32 ባይት ታይል ምክግብ)፣ IPv6 ማብራሪያ እና ማጣሪያ፣ RFC 1071 checksum እና GRO/GSO አንጂን።
- [itun_linux](https://crates.io/crates/itun_linux)፦ `IFF_MULTI_QUEUE` ለእያንዳንዱ ኮር የተለየ ገጣሽ፣ `IFF_VNET_HDR` TCP/UDP GSO/GRO offload፣ `AF_NETLINK` ቁጥር እና `IFA_F_NODAD`።
- [itun_mac](https://crates.io/crates/itun_mac)፦ `utun` በ `recvmsg_x` / `sendmsg_x` ዋና-ምዕራፍ የተለያየ መቀበያ/መላኪያ እና BSD `ioctl` / `PF_ROUTE`።
- [itun_win](https://crates.io/crates/itun_win)፦ Wintun የተጋራ መታጠፊያ ርቢ ወደ IOCP ለፓኬት መጠበቅ፤ IP Helper `DadTransmits = 0` ያስገናዛታል።
- [itun_mock](https://crates.io/crates/itun_mock)፦ ያልተተ ወረፋ ያለው ሁለት-ክፍል የሙከራ ኮር።
- [itun_mux](https://crates.io/crates/itun_mux)፦ የፕረፊክስ መጣጣም ማረጋገጫ ጽሕፈታ፣ ትንሹ የቁጥር ቅናሽ እና የአንድ-ኮር ፍሎው ካሹ ዳይቬርተር (ቋሚ በ `mux` ባህሪ ይነሳል)።
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)፦ ውሃደረ ፕላትፎርም የመፈጸም ማሻሻያ እና የሲስተም አገልግሎት፣ የዳይናሚክ ሉብሪ እና የሚሰራ ፋይል hot-upgrade ክትትል እና የጥረት ቅጽ አሲንክ ማጣቀሻ (በ `hot` ባህሪ ይነሳል)።

ፕላትፎርም ባክ-ኤንዶች በኮምፒል-ግማር ስም `PlatCtl`፣ `PlatQueue`፣ `open_plat` ይመረጣሉ፤ ፓኬት መንገድም ቁጥር መንገድም `dyn` ድገብ የለውም።

## ከ hio ጋር ያለው ግንኙነት

ሮጌታይም፣ ሻናል እና ሲግናል ማቀዳጃ ወደ [hio](https://atomgit.com/net3/hio) ገና አልፈሉም፤ ፓኬት ብሎክ ማሰጣጣፊ ወደ [hio_buf](https://crates.io/crates/hio_buf) ገና አልፈሉም።

እነገ crate የhio `chan` እና `signal` ባህሪያት ይገልጣል፦

- `CtlHandle` የ `hio::chan` ያልተተ ጋራ MPMC ሻናል እና አንድ-ጊዜ መልስ ክፍል በመጠቀም ቁጥር ትዕዛዝን ከማንኛውም ኮር ወደ መሳሪያ ኮር ይልከታል።
- `stop::ctrl_c` የ `hio::signal` አንድ-ጊዜ ማቆሚያ ማዳረግን ይጠቀማል፣ ከፕሮሰስ ሲግናል ባክ-ኤንድ ጋር አንድ latch ይጋራል።

እያንዳንዱ ፕላትፎርም ባክ-ኤንድ የ `watch` ባህሪን ይገልጣል፣ `hio::watch::wait_raw_fd` በመጠቀም TUN ዴስክሪፕተር፣ ቁጥር ሶኬት ወይም Wintun ኤቨንት ዝግጁ እስከሆነ ድረስ ይጠበቃል፣ ባዶ ፖሊንግ አያደርግም።

ንግድ ኮድ `itun` ብቻ ላይ ይመሳሰል፤ hio ፕላትፎርም ዳሽን በቀጥታ መምረጥ ወይም ማስገደብ አያስፈልግም።

## የስራ ሂደቶች

`run_pinned` `&TunCfg` እና "በንጽጽር ቁጥር ቨርቹዋል ኔትወርክ መፍጠር" የሚል ክሎስር ይቀበላል፤ `serve_local` በፊት ከተከፈተ ገጣሽ፣ ቁጥር መረብ፣ ፓኬት ገጣሽ እና አንድ ቨርቹዋል ኔትወርክ ይቀበላል።

### `serve_local`

የአሁን ፕሮስ እጅግግ ባለታነት አንድ ገጣሽ ይይዛል፤ ማቅረብና መላክ በተመሳሳይ ዙር ውስጥ ይቀላቀላሉ፣ ለአንድ-ኮር ፊወርዲንግ፣ ለፈተና ወይም ላሁሉኛው በራሱ ፕሮስን የሚያስተዳደር ሁኔታ ጠቃሚ ነው።

ቁጥር ሻናል በተመሳሳይ ኮር ላይ በተመሳሳይ ጊዜ ይንቀሳቀሳል፣ ስለዚህ በአካባቢ ወይም ኮር-ኮር በተላከ ቁጥር ትዕዛዞች የቁጥር ኮሩን ሊያነሡ ይችላሉ፣ ከጊዜ ፖሊንግ ጋር አይደህድሩም።

### `run_pinned`

በ `queue_cnt` መሰረት ከኮር ጋር የተያያዘ ስራ። እያንዳንዱ ኮር ቨርቹዋል ኔትወርክ ክሎስሩ በንጽጽር ቁጥር ይፈጠራል፤ ክሎስሩ ሁለት ጊዜ ይጠራል፦ መሳሪያውን ከመክፈቱ በፊት `Vnet::spec` ብቻ ያነብ ከሚገባው በላይ ጂኦሜትሪን ለማግደል፣ ከዚያ በዚያ ኮር ላይ በጣም ዳግም የሚሰራውን መሳሪያ ይፈጥራል። ኮንስትረክተር በራሱ የተለየ ገበያን መያዝ አይችልም፣ ምክንያቱም የማስመርያው መሳሪያ ወዲያውኑ ይታጥቃል።

የገጣሾች ቁጥር ከኮሮች ቁጥር ጋር ያለው ግንኙነት፦

- ባክ-ኤንዱ ያመጣው የገጣሽ ቁጥር ከኮሮች ቁጥር እኩል ሲሆን፣ እያንዳንዱ ኮር ተገላቢጦሽ አንድ ገጣሽ ይይዛል እና መሳሪያውን በቀጥታ ይንቀሳቀሳል።
- ባክ-ኤንዱ አንድ ገጣሽ ብቻ ሲላክ (`utun`፣ Wintun)፣ ኮር 0 መሳሪያውን ይይዛል እና በፍሎው ሃሺ መሰረት ፓኬቶችን ወደ ሌሎቹ ኮሮች ይስቀጣል።
- የገጣሽ ቁጥር ከኮሮች ቁጥር ጋር እኩል ሳይሆን 1ም ሳይሆን (0 ወይም ከ1 በላይ ነው ነገር ግን ከኮሮች ቁጥር ጋር አይገጣጠም) ባክ-ኤንዱ አያጠቃም ሲባል ይቆጠራል፣ ቀጥተኛ ስህተት ይመልሳል፣ ወደላቸው ገጣሾችን ወደ ብዙ ኮሮች ግፊት በመሰጠት አይካፈልም።

የፋን-ኣውት ማስተላለጊያ ቁልፍ አንድ-ክፍል 5-tuple ሃሺ ነው፣ ከተመሳሳይ ኮነክሽን ሁለቱ ክፍሎች ወደ የተለያዩ ኮሮች ይወድቃሉ፣ ስለዚህ የእያንዳንዱ ፍሎ ሁኔታ በክፍል መለያ ተደርጎ መክፈል አለበት።

ፋን-ኣውት መስመር ሻናል ሲሞል ፓኬቶች በኮር መሰረት ይጠፋሉ፣ የቁጥር ኮሩን አይገደቡ። ከፍዋ መልስ በእያንዳንዱ ባች ከ `64 - 64/(ኮሮች ቁጥር+1)` በላይ አይሞቅም፣ ለዚያ ኮር ራሱ ኤግሬስ ቦታ ይተዋል።

ቀጥተኛ፣ ፋን-ኣውት owner እና የሥራ ኮሮች ኤግሬሶች ሁሉ ከማቅረብ/ከታች-ክፍል ጋር በተመሳሳይ ጊዜ ይገልጻሉ፦ `poll_tun_tx` ረጅም ጊዜ `Pending` ሲሆን ማቅረብና ማቆሚያ መልስ ገና ይቀጥላል፤ ማሰር ይገባል። `Ok(0)` ከመመልሱ በኋላ፣ ወደቀጣዩ ማቅረብ፣ መልስ ወይም ከታች ኤቨንት ድረስ ዳግም አይገልጽም።

### የጂኦሜትሪ ማረጋገጫ

የማቅረብ ቦፍር ጂኦሜትሪ በ `TunCfg` ይወሰናል፤ `Vnet::spec` ያነሰ ብቻ ሊጠይቅ ይችላል። የላይ-ክፍል ምክግብ፣ የታይል ምክግብ ወይም MTU ከተወሰነው ዋጋ በላይ ሲሆን፣ `run_pinned` መሳሪያውን ከመክፈቱ በፊት ኔትወርኩን ይገድባል፣ ከተገተፈው ያነሰ ብሎክ አያስገባውም።

`serve_local` `TunCfg` አይገኛውም፣ ይህን ማነጻጸር ላሁሉኛው ይቀራል።

### ማቆየት እና ስህተቶች

ማንኛውም ኮር ሲያ�ታ (ስህተት ወይም stop) ከተቀሩትን ኮሮች ማቆየት ይላካል፤ ቀጥተኛ እና ፋን-ኣውት ባህሪ አንድ ነው።

ሁሉም ከተጠቀሱ በኋላ ከሚያልቁት ኮሮች ውስጥ ከንጽጽር ቁጥር በጣም ዝቅተኛው ስህተት ይመልሳል፣ ጊዜው ዘጠተው የተፈጠረው ሳይሆን፤ `Closed` በግዢ ተደርጎ ብቻ ነው፣ ትክክል ስህተት ከነበረ ያ ተገባው ይመልሳል።

`run_pinned` በራሱ የማቆየት ፋሪሜተር የላብሟል፣ stop ምንጭ ገና አይጠበቅም፣ ስለዚህ በስህተት ብቻ ያጠናል። ጥፈት-ፈሳሽ ማቆየት ሲፈልግ `run_pinned_with_stop` ይጠቀሙ፤ ከተጠበቀ በኋላ እያንዳንዱ ኮር በተፈጥሮአዊ `on_detach` ይሄዳል እና `Ok(())` ይመልሳል።

## የተረዳጅ ማቆየት

`run_pinned_with_stop` የማቆየት ፋክቶሪ ይቀበላል። ፋክቶሪው በእያንዳንዱ ኮር አንድ ጊዜ ይጠራል፣ ነገር ግን **ማንኛውም** future ሲጠና፣ ራነሩ ማቆየት ኤቨንቱን ወደ ከተቀሩት ኮሮች ይላካል፤ `Notify::notify_one` የተገኘ ፈቃድ "እስካልተገለጸ" ጊዜን ለመግባባት በቂ ነው፣ እግን `notify_waiters` ተመጣጣኝ ሳለ ኤቨንትን ያጣል።

`itun::stop::ctrl_c` የመጀመሪያውን Ctrl+C ሲገባ ይጠናል፣ በUnix ላይ `SIGTERM`ንም ይቀበላል። በ hio ሮጌታይም ውስጥ በመጀመሪያው ጊዜ ሲገልጽ ብቻ ይጠጋጋል፤ ሲግናል ማስገናዛቻ የሌላታቸው ባክ-ኤንዶች futureን ገና አይቆጥብም፣ ከዚያ መሳሪያው ገና እንዲሰራ ያደርጋል፣ የሌላቹ ሲግናል መሣሪያዎችን ወደ ጠረ-ጠረ ማቆየት ሳይቀይራቸው።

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
  // ፋክቶሪው በእያንዳንዱ ኮር አንድ ጊዜ ይጠራል፤ ማንኛውም future ሲጠና ሁሉንም ኮሮች ይቆም።
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

ቁጥር መረብ የሚገኘው ቁጥር ህንጻ ያላቸው ኮር ላይ ብቻ ነው። ዚያ ኮር ከተቀሩት ኮሮች `on_detach` እስኪጠና ድረስ ትዕዛዞችን ይቀጥላል፤ ፖርት መዝጋት ማስታጸብ 5 ሰከንድ ገደብ አለው፣ ስለዚህ እያንዳንዱ ኮር በ detach ውስጥ አድራሻዎችን እና መንገዶችን መጠፋት ይችላል። ነገር ግን ጥሪው መመለሱ እስካስቀራረቁ ኮሮች future ጠብቆ መጨረስ ላይ ነው፣ ኔትወርኩ በራሱ ገና ሳይመለስ በግፊት አይቆሰም።

`serve_local` እንዲሁ `stop` future ይቀበላል። ሙሉውን የአካባቢ ሙከራ ማቆየት ምሳሌ በ `examples/ctrl_c.rs` ይመልከቱ።

በሪነደሪንግ ዙር ውስጥ ፖል ማድረግ ሳይጠበቅ future ሲፈልግ [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) `CtrlC` latch ይጠቀሙ፦

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // በ hio ሮጌታይም ውስጥ Ctrl+C እና Unix SIGTERM ይጠግታል።
  if !sig.watch_shutdown() {
    // የአሁን ፕሮስ በ hio ሮጌታይም ውስጥ ስለአለ ሲግናል አይጠገቱም።
    return;
  }
  loop {
    // አንድ ፍሬም ይረዳ፣ በእያንዳንዱ ፍሬም አንድ የአቶሚክ ክፍተት ብቻ ይጠቀማል፣ future አይፈጠርም።
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` እና `hio_ctrl_c` አንድ የሲግናል ባክ-ኤንድ ይጋራሉ። `watch` / `watch_shutdown` ከተጠቀሙ በስተቀር፣ latch መያዝ በራሱ ፕሮስ ሐንደሪ አይጭም፣ ዋና-ጠቀላላ ሳይድ-ፊኬትም አይፈጥርም።

## ተለዋዋጭ ቁጥር

እያንዳንዱ መግቢያ ጥገ-ባለት `CtlHandle` ወደ ቨርቹዋል ኔትወርክ ያስገኛል። ዝቅተኛ-ክፍል ሥራዎች በመሳሪያው እያሰራበት ጊዜ ቨርቹዋል IPv6 አድራሻዎችን እና መንገዶችን ማክበር ወይም መቀነስ፣ ወይም MTUን ማስተካከል ይችላሉ።

ህንጻው ትዕዛዝን በመልካት ሲጠብቅ የቁጥር ኮሩ ይተግበራል፤ በሙሉ ዘመና አልባት፣ ትዕዛዙ በራሱ ይፈናጣል ከመቻቻል ይልቅ፣ ገጣሹ በሁለፊት ሲያደግ ብቻ ይመደባል።

- ለጠብቅሶ መረጃ መረብ ይፈጥራል።
- ራነር ቁጥር አገልግሎቱን ከመያዙ በፊት ያፈጸመ ህንጻ ወደ ቀጣዩ ሥራ ይጠበቃል፣ ምክንያቱም ዚያ ጊዜ የቁጥር ኮሩ ላይ ነው ትዕዛዞችን የሚቀጥረው።
- ቁጥር አገልግሎቱ ሥራው ሲጠና ገና ያለውን ጊዜ ይዘጋል እና ባዶ አዲስ ጊዜ ይክፈታል፣ ስለዚህ በራስ-ግጭት ውስጥ ተዘግፎ የሚመጣ ትዕዛዝ `Closed` ይቀበላል፣ ከገና መልስ ሳይሰጥ ይልቅ።

## የጠቀሜያ ምሳሌ

### የተፈጠረ ቨርቹዋል ኔትወርክ እና ተለዋዋጭ ቁጥር

`Vnet` በመፈጠር ከኬርነል የሚመጡ IPv6 ፓኬቶችን ያቅዱ፣ እና በ `CtlSink` በሮጌታይም አድራሻዎችን፣ መንገዶችን ማክበር/መቀነስ ወይም MTUን ማስተካከል፦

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
    // በማጣበቅ ጊዜ መጀመሪያ ቨርቹዋል IPv6 አድራሻ ይጻፍ።
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // በተያዘው ታይል ውስጥ ከራሱ ቦታ ግድብ ምልክት ይጨምር፣ የጭነት ዳታን በመቀየር አያስፈልግም።
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // በመጀመሪያ ፓኬት አድራሻ፣ መንገድ ሁሉንም በአንድ ጊዜ ጨምሮ MTUን ያስተካክላል፣ ቀጣዩ ባች ሲስተም ጥሪን አይደግምም።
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

ሙሉ ሊሰራ የሚችል ምሳሌ በ `examples/echo_mock.rs` ይመልከቱ።

### የአካባቢ ሥራ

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

`MockTunPair` በ `itun::mock` ውስጥ ነው፣ በክሬት ሥረት ተደርጎ አይፀረቅም፤ `CtlServer`፣ `serve_local`፣ `run_pinned_with_stop` ነገር ግን ከ `itun` ሥረት በቀጥታ ይገቡታል።

### በርካታ ቨርቹዋል ኔትወርኮች አንድ ኔትወርክ ካርድን በማከፋፈል መያዝ

ቋሚ-ነቅሚያ ያለው `mux` ሞጁል `ClaimTable` በመጠቀም የፕረፊክስ መጣጣም ያረጋግጣል እና ትንሹን የቁጥር ቅናሽ ይልካል፣ በ `MuxRouter` በፍሎ ካሹ መሰረት ወደ ተመጣጣኛው ቨርቹዋል ኔትወርክ ይስቀጣል፦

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
  // ሶስተኛው ፋሪሜተር የመሳሪያው ራሱ MTU ነው፦ የመጨረሻው MTUን የገልጸ ኔትወርክ ሲወጣ በዚህ ይገጣጥማል።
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

ሙሉ ምሳሌ በ `examples/mux_demo.rs` ይመልከቱ።

## መገቢያ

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

በአሁኑ ኮር አንድ ገጣሽ እና አንድ ቨርቹዋል ኔትወርክ ይንቀሳቀሳል። መጀመሪያ `Vnet::spec` በገጣሽ ብሎክ ሊሸፍን እንደሆነ ይረጋገጣል፣ ከዚያ ኔትወርኩ ይጣበቃል፣ መቀበያ/መላኪያ ይቀላቀላል፣ ሲቆም ወይም ስህተት ሲፈጠር `on_detach` ይገኛል። ዙር ስህተት በመጀመሪያ ይገልጻል፣ ከሌሎች የማጣበቅ ስህተት ይገልጻል።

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

በ `queue_cnt` መሰረት ከኮር ጋር የተያያዘ ሥራ፣ እያንዳንዱ ኮር አንድ ቨርቹዋል ኔትወርክ። `Placement` CPUን ይመርጣል፣ ቋሚ አካላዊ ፐርፎርማንስ ኮሮችን በመጀመሪያ ይምረጣል። ማቆየት ምንጭ ሳለ የመሳሪያ ስህተት ወይም ፋን-ኣውት የሥራ ኮር ሲጠና ብቻ ይመለሳል።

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

ከ `run_pinned` ጋር ተመሳሳይ ነው፣ ነገር ግን እያንዳንዱ ኮር የማቆየት future ያገኛል፤ ማንኛውም ሲጠና ማቆየት ይላካል እና `Ok(())` ይጠናል። የኮሮች ቁጥር፣ ቶፖሎጂ እና ጂኦሜትሪ ሁሉም መሳሪያውን ከመክፈቱ በፊት ይፈተሳሉ።

### `CtlServer::new`

በፊት ከተከፈተ ሲንክሮነስ የመሳሪያ ቁጥር ህንጻ ይጠብቃል። እያንዳንዱ የመሳሪያ ኮር አንድ የአገልግሎት ተዋኛ ብቻ ይኖረዋል።

### `CtlServer::handle`

ወደ ገና ያለው ቁጥር ጊዜ የሚያመለክት `CtlHandle` ይፈጥራል። ሥራው ከጨረረ ህንጻው ትዕዛዝ ሲጠቃ `Closed` ይመልሳል፤ ሥራው ከመጀመሩ በፊት የተፈጠረ ህንጻ ቀጣዩን ሥራ ይጠበቃል።

### `CtlServer::ctl`

አገልግሎቱ የያዘው ሲንክሮነስ የመሳሪያ ህንጻን በመጠቀም፣ ሥራውን ከመጀመሩ በፊት ለማስተካከል ወይም ከጨረሱ በኋላ ለማንበብ ይጠቅማል።

### `CtlHandle`

`CtlSink`ን ያስከትላል፣ `'static + Send + Sync + Clone`። `submit` `CtlCmd`ን ወደ ያልተተ ጋራ ገጣሽ ያስገባል እና በቁጥር ኮር ሲተገበር ይጠናል፤ አድራሻ፣ መንገድ እና MTU ምቹ ዘዴዎች በ `CtlSink` ይሰጣሉ።

### `stop::ctrl_c`

የመጀመሪያውን Ctrl+C ይጠበቃል፣ በUnix ላይ `SIGTERM`ንም ይጠበቃል። ከ `run_pinned_with_stop` ፋክቶሪ ወይም ከ `serve_local` stop future ጋር ይጠቀማል። ተገኝ የሲግናል ባክ-ኤንድ ሳለ ገና ይቆላል።

### `open_plat`

ወደ ዓላማዊ ፕላትፎርም መሳሪያውን ይክፈታል እና `(PlatCtl, Vec<PlatQueue>)` ይመልሳል። Linux መገቢያውን ይነሳል፤ macOS መጀመሪያ ገጣሹን ይክፈታል ከዚያ ከስሙ የቁጥር መረብ ይፈጥራል፤ Windows Wintun አጨዋ እና ኣገሣጅ ይክፈታል ወይም ይፈጥራል።

### `PlatCtl` / `PlatQueue`

በኮምፒል-ግማር የተመረጡ የፕላትፎርም ቁጥር ህንጻ እና ገጣሽ አይነቶች፦ Linux ለ `LinuxTunCtl` / `LinuxTunQueue`፣ macOS ለ `MacTunCtl` / `MacTunQueue`፣ Windows ለ `WinTunCtl` / `WinTunQueue`። ሁለቱም በተቀመጡበት `TunCtl` እና `TunQueue<Batch = PktBatch>` ያስከትሉ።

### `Error`

የፋሳደ ደረጃ ስህተቶች፦ `Tun(TunError)` የኪያነት ስህተቶችን ያስተላለፋል፣ `Io(std::io::Error)` የሮጌታይም ወይም የመሳሪያ ኦፕሬቲንግ ሲስተም ስህተቶችን ያስተላለፋል።

### `Result`

`Result<T>` `std::result::Result<T, Error>` ስም-ስሜላ ነው፣ `serve_local`፣ `run_pinned` እና `run_pinned_with_stop` ይጠቀማሉት።

## አማራጭ ባህሪያት

- `mux` (ቋሚ)፦ `itun_mux`ን ወደ `itun::mux` ዳግም ያስፈጸማል፣ በአንድ ኔትወርክ ካርድ ላይ ብዙ ቨርቹዋል ኔትወርኮችን ይያዛል።
- `mock`፦ `itun_mock`ን ወደ `itun::mock` ዳግም ያስፈጸማል፣ ያልተተ ሙከራ መሣሪያ ይሰጣል። `MockTunPair` ከዚህ ብቻ ይገባል።
- `hot`፦ `elev`ን እንደሚመጣ ዳግም ያስፈጸማል፤ `hotup`ን ወደ `itun::hot` እና `hotup::abi`ን ወደ `itun::abi` ዳግም ያስፈጸማል፣ ለመፈጸም ማሻሻያ፣ የሲስተም አገልግሎት፣ የዳይናሚክ ሉብሪ እና የሚሰራ ፋይል hot-upgrade።
- `full`፦ `mux`፣ `hot` እና `mock`ን በአንድ ጊዜ ያነቃል።

## የፍጥነት ፈተና ዝርዝር

${ ./bench/detail.md }

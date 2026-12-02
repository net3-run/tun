# itun

[hio](https://atomgit.com/net3/hio)-ভিত্তিক ক্ৰ'ষ-মঞ্চ IPv6 ভাৰ্টুৱেল নেটকাৰ্ড ফেচ্এড লাইব্ৰেৰী।

Linux, macOS আৰু Windows-ৰ কেনেৰেল ইণ্টাৰ্ফেছ পাৰ্থক্যক ব্যৱসায়িক কোডৰ পৰা ঢকাই ৰাখে; কোৰ-বন্ধন কৰা প্ৰেৰণ/গ্ৰহণ চক্ৰ, একক-কোৰ পেকেট পুল, চলাচলকালীন ঠিকনা আৰু ৰাউট নিয়ন্ত্ৰণ, আৰু এটা ভাৰ্টুৱেল নেটকাৰ্ডে বহুতো ভাৰ্টুৱেল নেটৱৰ্ক ধৰি ৰাখিব পাৰা ক্ষমতা প্ৰদান কৰে।

নেটৱৰ্ক, টানেল আৰু ট্ৰান্সপ'ৰ্ট প্ৰ'ট'কল প্ৰতিষ্ঠা কৰিবলৈ কেৱল এই ক্ৰেটটোত নিৰ্ভৰ কৰিলেই যথেষ্ট; প্ল্যাটফ'ৰম ব্যাকএণ্ড পোনপোনে বাছি ল'ব নালাগে।

## প্ৰেফৰ্মেন্স বেন্চমাৰ্ক

${ ./bench.md }

## ম'ডুল গঠন

- [itun_trait](https://crates.io/crates/itun_trait)ঃ IPv6 ডিভাইছ নিয়ন্ত্ৰণ, গতিশীল ঠিকনা/ৰাউট পৰিৱৰ্তন, `TunQueue` আৰু `Vnet` এচিঙ্ক ক'ণ্ট্ৰেক্ট।
- [itun_pkt](https://crates.io/crates/itun_pkt)ঃ শূন্য-ক্লিৰ একক-কোৰ `PktPool` (চৰ্ততঃক্ৰমে ১২৮ বাইট হেডাৰ সংৰক্ষণ আৰু ৩২ বাইট টেইল সংৰক্ষণ), IPv6 বিশ্লেষণ/ফিল্টাৰিং, RFC 1071 চেকচাম আৰু GRO/GSO ইঞ্জিন।
- [itun_linux](https://crates.io/crates/itun_linux)ঃ `IFF_MULTI_QUEUE` প্ৰতি-কোৰ স্বতন্ত্ৰ কুই, `IFF_VNET_HDR` TCP/UDP GSO/GRO অফল'ড, `AF_NETLINK` নিয়ন্ত্ৰণ আৰু `IFA_F_NODAD`।
- [itun_mac](https://crates.io/crates/itun_mac)ঃ `utun` সৈতে `recvmsg_x` / `sendmsg_x` বত্চ ভেক্টাৰাইজড I/O আৰু BSD `ioctl` / `PF_ROUTE`।
- [itun_win](https://crates.io/crates/itun_win)ঃ Wintun শেৱাৰ্ড মেমাৰিং ৰিং IOCP প্ৰতিদাৱী পেকেটলৈ সংযোগ, IP Helper-ত `DadTransmits = 0` সংলগ্ন।
- [itun_mock](https://crates.io/crates/itun_mock)ঃ অ-আনুগতিক নিৰ্ণায়ক দ্বিমুখী সিমুলেটেড নেটকাৰ্ড।
- [itun_mux](https://crates.io/crates/itun_mux)ঃ প্ৰিফিক্স ওভাৰলাপ প্ৰমাণীকৰণ তালিকা, ন্যূনতম নিয়ন্ত্ৰণ বৃদ্ধি আৰু একক-কোৰ ফ্ল' ক'চে বিভাজনকাৰী (চৰ্ততঃক্ৰমে `mux` বৈশিষ্ট্যৰ সৈতে সচল কৰা হয়)।
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)ঃ ক্ৰ'ষ-মঞ্চ আনুগতিক উন্নয়ন আৰু চিষ্টেম সেৱা, গতিশীল লাইব্ৰেৰী আৰু এক্সেক'উটেবল হ'ট-আপগ্ৰেড নজৰৰাখি, পুৰণি সংস্কৰণৰ এচিঙ্ক পুনৰুদ্ধাৰ (`hot` বৈশিষ্ট্যৰ সৈতে সচল)।

প্ল্যাটফ'ৰম ব্যাকএণ্ড কম্পাইল-সময় এলিয়েছ `PlatCtl`, `PlatQueue`, `open_plat` দ্বাৰা বাছি লোৱা হয়; পেকেট পাথ আৰু নিয়ন্ত্ৰণ পাথ দুটোতেই `dyn` ডিপাচ নাই।

## hio-ৰ সৈতে সম্পৰ্ক

ৰাণ্টাইম, চেণেল আৰু সংকেত প্ৰচলন [hio](https://atomgit.com/net3/hio)-ত সঙ্কীৰ্ণ কৰা হৈছে; ব্লক অল'কেশ্যন [hio_buf](https://crates.io/crates/hio_buf)-ত সঙ্কীৰ্ণ কৰা হৈছে।

এই ক্ৰেটে hio-ৰ `chan` আৰু `signal` বৈশিষ্ট্য সচল কৰেঃ

- `CtlHandle`-য়ে `hio::chan`-ৰ ল'ক-ফ্ৰি MPMC চেণেল আৰু এক-প্ৰশ্ন উত্তৰ একক ব্যৱহাৰ কৰি যিকোনো কোৰৰ পৰা ডিভাইছ কোৰলৈ নিয়ন্ত্ৰণ আদেশ পঠিয়াই দিছে।
- `stop::ctrl_c`-য়ে `hio::signal`-ৰ এক-প্ৰশ্ন থামন পৰ্যবেক্ষণ ব্যৱহাৰ কৰে, প্ৰ'চাৰ্ছ সংকেত ব্যাকএণ্ডৰ সৈতে একেটা লাচ শেৰ কৰি।

প্ৰতিটো প্ল্যাটফ'ৰম ব্যাকএণ্ডে `watch` বৈশিষ্ট্য সচল কৰি `hio::watch::wait_raw_fd` ব্যৱহাৰ কৰি TUN বৰ্ণনা, নিয়ন্ত্ৰণ ছ'কেট বা Wintun ঘটনা প্ৰস্তুত হোৱাৰ অপেকা কৰে, খালী-প'লিঙ নকৰি।

ব্যৱসায়িক কোডে কেৱল `itun`-ত নিৰ্ভৰ কৰে, hio-ৰ প্ল্যাটফ'ৰম ড্ৰাইভাৰ পোনপোনে বাছি ল'ব বা কনফিগুৰ কৰিব প্ৰয়োজন নাই।

## চলাচলৰ পদ্ধতি

`run_pinned`-এ `&TunCfg` আৰু এটা "ইণ্ডেক্সৰ পৰা ভাৰ্টুৱেল নেটৱৰ্ক সৃষ্টি" কৰা ক্ল'জাৰ গ্ৰহণ কৰে; `serve_local`-এ ইতিমধ্যে খোলা কুই, নিয়ন্ত্ৰণ প্লেন, পেকেট পুল আৰু এটা ভাৰ্টুৱেল নেটৱৰ্ক গ্ৰহণ কৰে।

### `serve_local`

বৰ্তমান থ্ৰেডে এটা কুই এককভাৱে প্ৰতিটি কৰে; প্ৰেৰণ/গ্ৰহণ একেটা ৰাউণ্ডত মিশিত, একক-কোৰ ফ'ৱাৰ্ডিং, পৰীক্ষা বা কলৰে থ্ৰেড নিজস্বভাৱে পৰিচালনা কৰা পৰিস্থিতিৰ বাবে উপযুক্ত।

নিয়ন্ত্ৰণ চেণেল একেটা কোৰত সমান্তৰালভাৱে চালিত, সেয়ে স্থানীয় বা ক্ৰছ-কোৰ প্ৰেৰিত নিয়ন্ত্ৰণ আদেশ নিয়ন্ত্ৰণ কোৰ পুনৰ্গত কৰিব পাৰে, সময়-নিৰ্ধাৰিত প'লিঙত নিৰ্ভৰ নকৰি।

### `run_pinned`

`queue_cnt` অনুসৰি কোৰ-বন্ধন কৰি চলে। প্ৰতিটো কোৰৰ ভাৰ্টুৱেল নেটৱৰ্ক ক্ল'জাৰে ইণ্ডেক্স অনুসৰি সৃষ্টি কৰে; ক্ল'জাৰ দুবাৰ ক'ল কৰা হয়ঃ ডিভাইছ খোলাৰ আগতে কেৱল `Vnet::spec` পঢ়ি খাপ নোখোৱা জ্যামিতিক বিত্ৰণ কৰা হয়, তাৰ পিছত সেই কোৰত প্ৰকৃত চলনশীল উদাহৰণ সৃষ্টি কৰা হয়। কন্সট্ৰাক্টৰে একক সম্পদ অৰ্জিত নকৰা উচিত, কাৰণ প্ৰ'ব উদাহৰণ কালি পেলি দিয়া হয়।

কুই সংখ্যা আৰু কোৰ সংখ্যাৰ সম্পৰ্কঃ

- ব্যাকএণ্ডে ঘূৰাই দিয়া কুই সংখ্যা কোৰ সংখ্যাৰ সমান হ'লে, প্ৰতিটো কোৰে এককভাৱে এটা কুই প্ৰতিটি কৰে আৰু পোনপোনে ডিভাইছ চালিত কৰে।
- ব্যাকএণ্ডে কেৱল এটা কুই প্ৰদৰ্শন কৰাৰ সময়ত (`utun`, Wintun), ০ নং কোৰে ডিভাইছ ধৰি ৰাখে আৰু ফ্ল' হেছ অনুসৰি বাকী কোৰলৈ পেকেট ফেণ-আউট কৰে।
- কুই সংখ্যা কোৰ সংখ্যা ন'হয় নাই ১ ন'হয় (০, বা এতকৈ বেছি কিন্তু কোৰ সংখ্যাৰ সমান ন'হয়) হ'লে ব্যাকএণ্ডে সমৰ্থন নকৰা বুলি গণ্য কৰা হয়; পোনপটীয়াকৈ ত্ৰুটি প্ৰদৰ্শন কৰা হয়, বাকী কুই কেইবাটাও কোৰলৈ ঝাপি দিয়াৰ সলনি।

ফেণ-আউট ৰাউটিং কী একমুখী ৫-টুপল হেছ; একেটা সংযোগৰ দুটা দিশ বেলেগ বেলেগ কোৰলৈ যায়, সেয়ে প্ৰতি-ফ্ল' স্থিতি দিশ অনুসৰি পৃথক কৰিব লাগে।

ফেণ-আউট লিংকৰ চেণেল ভৰাত নেটকাৰ্ড পেকেট-ড্ৰ'প হিচাপে হেঁচা কৰা হয়, নিয়ন্ত্ৰণ কোৰ ব্ল'ক নকৰি। আপষ্ট্ৰীম প্ৰতিক্ৰিয়া প্ৰতি বত্চত সৰ্বাধিক প্ৰায় `64 - 64/(কোৰ_সংখ্যা+1)` ব্যৱহাৰ কৰে, এই কোৰৰ নিজৰ এগ্ৰেজৰ বাবে স্থান ৰাখে।

প্ৰত্যক্ষ, ফেণ-আউট owner, আৰু ৱৰ্কাৰ কোৰৰ এগ্ৰেজ পেকেট-গ্ৰহণ/ডাউনষ্ট্ৰীমৰ সৈতে সমান্তৰালভাৱে প'ল কৰেঃ `poll_tun_tx` দীৰ্ঘকাল `Pending` হ'লেও পেকেট গ্ৰহণ আৰু থামনৰ প্ৰতিক্ৰিয়া কৰিব পাৰে; ই বাতিলযোগ্য হ'ব লাগিব। `Ok(0)` ঘূৰাই দিয়াৰ পিছত, পৰৱৰ্তী পেকেট-গ্ৰহণ, উত্তৰ বা ডাউনষ্ট্ৰীম ঘটনাৰ অপেকা কৰি পুনৰ প'ল কৰা হয়।

### জ্যামিতিক প্ৰমাণীকৰণ

গ্ৰহণ বাফাৰৰ জ্যামিতি `TunCfg`-য়ে নিৰ্ধাৰণ কৰে; `Vnet::spec`-এ কেৱল কম পৰিমাণ বিচৰাব পাৰে। হেডাৰ সংৰক্ষণ, টেইল সংৰক্ষণ বা MTU কনফিগাৰিত মানতকৈ বেছি হ'লে, `run_pinned`-এ ডিভাইছ খোলাৰ আগতেই সেই নেটৱৰ্ক বিত্ৰণ কৰে, প্ৰতিশোধতকৈ সৈতে ব্লক পৰিৱৰ্ত নকৰি।

`serve_local`-এ `TunCfg` পাব নোৱাৰে; এই তুলনা কলৰৰ দায়িত্ব।

### থামন আৰু ত্ৰুটি

যিকোনো কোৰ শেষ হ'লে (ত্ৰুটি বা stop) বাকী কোৰবোলাই থামন বিজ্ঞাপন কৰা হয়; প্ৰত্যক্ষ আৰু ফেণ-আউট চলাচল সমান।

সকলো শেষ হোৱাৰ পিছত, সৰ্বনিম্ন ইণ্ডেক্সযুক্ত বিফল কোৰৰ ত্ৰুটি ঘূৰাই দিয়া হয়, সময়ত প্ৰথমটো নহয়; `Closed` কেৱল ফল-ব্যাক হিচাপে, প্ৰকৃত ত্ৰুটি থাকিলে প্ৰকৃত ত্ৰুটি ঘূৰাই দিয়া হয়।

`run_pinned`-ত নিজে থামন পৰামিতি নাই, stop উৎস কেতিয়াও সম্পূৰ্ণ নহয়, সেয়ে ত্ৰুটিৰেই শেষ হব পাৰে। শূদ্ধ থামনৰ বাবে `run_pinned_with_stop` ব্যৱহাৰ কৰক; শেষ হোৱাৰ পিছত প্ৰতিটো কোৰে সাধাৰণ `on_detach` যায় আৰু `Ok(())` ঘূৰাই দি।

## মৰমী থামন

`run_pinned_with_stop`-এ এটা থামন ফেক্টৰি গ্ৰহণ কৰে। ফেক্টৰি প্ৰতি কোৰে এবাৰ ক'ল কৰা হয়, কিন্তু **যিকোনো** future সম্পূৰ্ণ হ'লে, ৰানাৰে থামন ঘটনা বাকী কোৰবোলাই বিজ্ঞাপন কৰে; `Notify::notify_one`-ৰ সংগ্ৰহিত পৰমিতি "অপ'লড" উইণ্ড' কবৰ কৰিবলৈ যথেষ্ট, কিন্তু `notify_waiters`-এ অপেক্ষাকাৰী নথাকিলে ঘটনা হেৰুৱাই দিব।

`itun::stop::ctrl_c` প্ৰথম Ctrl+C-ত সম্পূৰ্ণ হয়, Unix-ত `SIGTERM`-ৰ সৈতেও প্ৰতিক্ৰিয়া কৰে। ই hio ৰাণ্টাইম-ত প্ৰথম প'ল কৰিলেহে শস্ত্ৰীভূত হয়; সংকেত শস্ত্ৰীভূত নকৰা ব্যাকএণ্ডে future-ক স্থায়ীভাৱে বান্ধি ৰাখে, সেয়ে ডিভাইছ চলি থাকে, সংকেত পৰিকাৰ্ণ নথাকাক নিঃশব্দ থামনলৈ নকৰি।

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
  // ফেক্টৰি প্ৰতি কোৰে এবাৰ ক'ল কৰা হয়; যিকোনো future সম্পূৰ্ণ হ'লে সকলো কোৰে থামে।
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

নিয়ন্ত্ৰণ প্লেন নিয়ন্ত্ৰণ হেণ্ডল ধৰি থকা কোৰতহৈ থাকে। সেই কোৰে বাকী কোৰবোৰৰ `on_detach` শেষ হ'লকেলৈকে আদেশ প্ৰ'চাৰ কৰি ৰাখে; প'ৰ্ট বন্ধ হোৱাৰ অপেকাত ৫ ছেকেণ্ডৰ সীমা থাকে, সেয়ে প্ৰতিটো কোৰে detach-ত ঠিকনা আৰু ৰাউট পৰিষ্কাৰ কৰিব পাৰে। কিন্তু ক'ল ঘূৰাই দিয়া প্ৰতিটো কোৰৰ future শেষ হ'লে নহ'লে নহয়, নেটৱৰ্ক নিজে কেতিয়াও ঘূৰা নাপালে ঝাপি বাতিল নকৰা হয়।

`serve_local`-এও `stop` future গ্ৰহণ কৰে। সম্পূৰ্ণ স্থানীয় মোক থামন উদাহৰণৰ বাবে `examples/ctrl_c.rs` চাওক।

ৰেন্ডাৰ চক্ৰত future-ৰ অপেকা নকৰাকৈ প'ল কৰিব প্ৰয়োজন হ'লে, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)-ৰ `CtrlC` লাচ ব্যৱহাৰ কৰকঃ

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio ৰাণ্টাইম-ত Ctrl+C আৰু Unix SIGTERM শস্ত্ৰীভূত কৰা।
  if !sig.watch_shutdown() {
    // বৰ্তমান থ্ৰেড hio ৰাণ্টাইম-ত নাই, সংকেত শস্ত্ৰীভূত নহয়।
    return;
  }
  loop {
    // এটা ফ্ৰেম ৰেন্ডাৰ কৰা; প্ৰতি ফ্ৰেমত কেৱল এটা এট'মিক ৰিড কৰা, future সৃষ্টি নকৰা।
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` আৰু `hio_ctrl_c` একেটা সংকেত ব্যাকএণ্ড শেৰ কৰে। `watch` / `watch_shutdown` ক'ল নকৰা জাতিলৈ, লাচ ধৰি ৰাখি নিজে প্ৰ'চাৰ্ছ হেণ্ডলাৰ ইনষ্টল নকৰে, আৰু গ্ল'বেল পাৰ্শ্ব-প্ৰভাৱ সৃষ্টি নকৰে।

## গতিশীল নিয়ন্ত্ৰণ

প্ৰতিটো প্ৰৱেশ-দ্বাৰে ক্ল'নেবল `CtlHandle` ভাৰ্টুৱেল নেটৱৰ্কলৈ হেৰাই দিয়ে। ডাউনষ্ট্ৰীম টাস্কবোৰে ডিভাইছ চলি থাকোঁতে ভাৰ্টুৱেল IPv6 ঠিকনা আৰু ৰাউট যোগ/মচা কৰিব পাৰে, বা MTU সমন্বয় কৰিব পাৰে।

হেণ্ডলে এটা আদেশ প্ৰেৰণ কৰি নিয়ন্ত্ৰণ কোৰে প্ৰয়োগ কৰাৰ অপেকা কৰেঃ পূৰণ্ণ ল'ক-ফ্ৰি, আদেশ নিজে স্থানান্তৰিত, ক'পিত নহয়, কুই কেৱল সম্প্ৰসাৰণৰ সময়ত অল'কেশ্যন কৰা হয়।

- ইতিমধ্যে শেষ হোৱা চলাচলৰ বাবে সৃষ্টি কৰা হেণ্ডলে পোনপটীয়াকৈ `Closed` ঘূৰাই দিয়ে।
- কোনো ৰানাৰে নিয়ন্ত্ৰণ সেৱা ধৰি নথাকোতে সৃষ্টি কৰা হেণ্ডলে পৰৱৰ্তী চলাচলৰ অপেকা কৰে, কাৰণ সেইমহিয়াতেহে নিয়ন্ত্ৰণ কোৰ থাকে আৰু আদেশ প্ৰ'চাৰ কৰে।
- নিয়ন্ত্ৰণ সেৱাই চলাচল শেষত বৰ্তমান প্ৰজন্ম বন্ধ কৰি নতুন খালী প্ৰজন্ম খোলে, সেয়ে ৰেচত পিছত উপস্থিত প্ৰেৰণবোৰেও `Closed` পায়, কেতিয়াও উত্তৰ নাপোৱাৰ সলনি।

## ব্যৱহাৰ প্ৰদৰ্শন

### নিজে নিৰ্মিত ভাৰ্টুৱেল নেটৱৰ্ক আৰু গতিশীল নিয়ন্ত্ৰণ

`Vnet` প্ৰতিষ্ঠা কৰি কেনেৰেলৰ পৰা অহা IPv6 পেকেট প্ৰ'চাৰ কৰক, আৰু `CtlSink` ব্যৱহাৰ কৰি চলাচলকালীন ঠিকনা, ৰাউট যোগ/মচা বা MTU সমন্বয় কৰকঃ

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
    // মাউণ্ট কৰোঁতে প্ৰাৰম্ভিক ভাৰ্টুৱেল IPv6 ঠিকনা লিখক।
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // সংৰক্ষিত টেইলত ইন-প্লেচ এনকেপচুলেশ্যন মৰ্কাৰ যোগ কৰক, পেইল'ড ডাটা স্থানান্তৰৰ প্ৰয়োজন নাই।
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // প্ৰথম পেকেটত এপাই ঠিকনা, ৰাউট যোগ কৰি MTU সমন্বয় কৰক, পৰৱৰ্তী বত্চবোৰে পুনৰ পদ্ধতি পিছলি নকৰে।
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

সম্পূৰ্ণ চলনশীল উদাহৰণৰ বাবে `examples/echo_mock.rs` চাওক।

### স্থানীয় চলাচল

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

`MockTunPair` `itun::mock`-ত থাকে, ক্ৰেট ৰুটত পুনৰ-প্ৰদান কৰা নহয়; `CtlServer`, `serve_local`, `run_pinned_with_stop` পোনপটীয়াকৈ `itun` ৰুটৰ পৰা প্ৰৱেশ কৰা হয়।

### বহু ভাৰ্টুৱেল নেটৱৰ্ক একেটা নেটকাৰ্ড সাব্যস্ত বিভাজন

চৰ্ততঃক্ৰমে সচল `mux` ম'ডুলে `ClaimTable` ব্যৱহাৰ কৰি প্ৰিফিক্স ওভাৰলাপ প্ৰমাণীকৰণ কৰে আৰু ন্যূনতম নিয়ন্ত্ৰণ বৃদ্ধি পঠিয়াই দিয়ে, `MuxRouter`-ৰ জৰিয়তে ফ্ল' ক'চ অনুসৰি প্ৰাসংগিক ভাৰ্টুৱেল নেটৱৰ্কলৈ বিতৰণ কৰেঃ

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
  // তৃতীয় পৰামিতি হ'ল ডিভাইছৰ নিজৰ MTU: MTU ঘোষণা কৰা আটাইতকৈ শেষ নেটৱৰ্কৰ যোৱাৰ সময়ত ইয়াৰে পুনৰুদ্ধাৰ কৰা হয়।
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

সম্পূৰ্ণ উদাহৰণৰ বাবে `examples/mux_demo.rs` চাওক।

## ইণ্টাৰ্ফেছ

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

বৰ্তমান কোৰত এটা কুই আৰু এটা ভাৰ্টুৱেল নেটৱৰ্ক চালিত কৰে। প্ৰথমে `Vnet::spec` পুল ব্লকে ধৰিব পাৰে নে প্ৰমাণীকৰণ কৰে, তাৰ পিছত নেটৱৰ্ক মাউণ্ট কৰে, প্ৰেৰণ/গ্ৰহণ মিশিত কৰে, থামন বা ত্ৰুটিৰ পিছত `on_detach` চলাই। চক্ৰ-বিফলতা প্ৰথমে প্ৰদৰ্শন কৰা হয়, নহ'লে আনমাউণ্ট বিফলতা প্ৰদৰ্শন কৰা হয়।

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

`queue_cnt` অনুসৰি কোৰ-বন্ধন কৰি চলে, প্ৰতি কোৰত এটা ভাৰ্টুৱেল নেটৱৰ্ক। `Placement`-এ CPU বাছি লয়, চৰ্ততঃক্ৰমে ভৌতিক প্ৰেফৰ্মেন্স কোৰ প্ৰাধান্য পায়। থামন উৎস নথাকোতে কেৱল ডিভাইছ ত্ৰুটি বা ফেণ-আউট ৱৰ্কাৰ কোৰ শেষ হ'লেহে ঘূৰাই দিব পাৰে।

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

`run_pinned`-ৰ দৰে, কিন্তু প্ৰতি কোৰে এটা থামন future পায়; যিকোনো সম্পূৰ্ণ হ'লে থামন বিজ্ঞাপন কৰা হয়, `Ok(())`-ৰে শেষ হয়। কোৰ সংখ্যা, ট'প'ল'জি আৰু জ্যামিতি সকলো ডিভাইছ খোলাৰ আগতে পৰীক্ষা কৰা হয়।

### `CtlServer::new`

ইতিমধ্যে খোলা সিংক্ৰন ডিভাইছ নিয়ন্ত্ৰণ হেণ্ডল এটা এনকলপ কৰে। প্ৰতিটো ডিভাইছ কোৰত কেৱল এটা সেৱা উদাহৰণ থাকিব লাগে।

### `CtlServer::handle`

বৰ্তমান নিয়ন্ত্ৰণ প্ৰজন্মলৈ সূচকী `CtlHandle` সৃষ্টি কৰে। চলাচল শেষ হোৱাৰ পিছত এই হেণ্ডলৰ আদেশ প্ৰেৰণে `Closed` ঘূৰাই দিয়ে; চলাচল আৰম্ভৰ আগতে সৃষ্টি কৰা হেণ্ডলে পৰৱৰ্তী চলাচলৰ অপেকা কৰে।

### `CtlServer::ctl`

সেৱাই ধৰি থকা সিংক্ৰন ডিভাইছ হেণ্ডল ব'ৰ'উ কৰে, চলাচলৰ আগতে কনফিগুৰেশ্যন বা চলাচলৰ পিছত পুনৰ্-পঢ়াৰ বাবে ব্যৱহাৰযোগ্য।

### `CtlHandle`

`CtlSink` প্ৰতিষ্ঠা, `'static + Send + Sync + Clone`। `submit`-এ `CtlCmd` ল'ক-ফ্ৰি কুইত স্থাপন কৰে আৰু নিয়ন্ত্ৰণ কোৰে প্ৰয়োগ কৰাৰ পিছত সম্পূৰ্ণ কৰে; ঠিকনা, ৰাউট আৰু MTU-ৰ বাবে চট-উপায় পদ্ধতি `CtlSink`-য়ে প্ৰদান কৰে।

### `stop::ctrl_c`

প্ৰথম Ctrl+C-ৰ অপেকা কৰে, Unix-ত `SIGTERM`-ৰ সৈতেও অপেকা কৰে। `run_pinned_with_stop`-ৰ ফেক্টৰি বা `serve_local`-ৰ stop future হিচাপে ব্যৱহাৰ কৰা হয়। উপলব্ধ সংকেত ব্যাকএণ্ড নথাকোতে স্থায়ীভাৱে বান্ধি থাকে।

### `open_plat`

নিৰ্ধাৰিত প্ল্যাটফ'ৰম অনুসৰি ডিভাইছ খোলে আৰু `(PlatCtl, Vec<PlatQueue>)` ঘূৰাই দিয়ে। Linux-এ ইণ্টাৰফেছ ওপৰলৈ আনে; macOS-এ প্ৰথমে কুই খোলে তাৰ নামৰ পৰা নিয়ন্ত্ৰণ প্লেন স্থাপন কৰে; Windows-এ Wintun এডাপ্টাৰ আৰু ছেচন খোলে বা সৃষ্টি কৰে।

### `PlatCtl` / `PlatQueue`

কম্পাইল-সময় বাছি লোৱা প্ল্যাটফ'ৰম নিয়ন্ত্ৰণ হেণ্ডল আৰু কুই প্ৰকাৰঃ Linux-ৰ বাবে `LinuxTunCtl` / `LinuxTunQueue`, macOS-ৰ বাবে `MacTunCtl` / `MacTunQueue`, Windows-ৰ বাবে `WinTunCtl` / `WinTunQueue`। দুটোই প্ৰতিলিপিত `TunCtl` আৰু `TunQueue<Batch = PktBatch>` প্ৰতিষ্ঠা কৰে।

### `Error`

ফেচ্এড স্তৰ ত্ৰুটিঃ `Tun(TunError)` ক'ণ্ট্ৰেক্ট বিফলতা প্ৰেৰণ কৰে, `Io(std::io::Error)` ৰাণ্টাইম বা ডিভাইছৰ OS বিফলতা প্ৰেৰণ কৰে।

### `Result`

`Result<T>` হ'ল `std::result::Result<T, Error>`-ৰ এলিয়েছ; `serve_local`, `run_pinned` আৰু `run_pinned_with_stop`-এ ই ব্যৱহাৰ কৰে।

## বিকল্প বৈশিষ্ট্য

- `mux` (চৰ্ততঃক্ৰমে)ঃ `itun_mux` ক `itun::mux` হিচাপে পুনৰ-প্ৰদান কৰে, একেটা নেটকাৰ্ডত বহুতো ভাৰ্টুৱেল নেটৱৰ্ক ধৰি ৰাখে।
- `mock`ঃ `itun_mock` ক `itun::mock` হিচাপে পুনৰ-প্ৰদান কৰে, অ-আনুগতিক পৰীক্ষা ডিভাইছ প্ৰদান কৰে। `MockTunPair` কেৱল ইয়াৰ পৰাই প্ৰৱেশ কৰিব পাৰি।
- `hot`ঃ `elev` মূল ৰূপত পুনৰ-প্ৰদান কৰে; `hotup` ক `itun::hot` হিচাপে পুনৰ-প্ৰদান কৰে, `hotup::abi` ক `itun::abi` হিচাপে পুনৰ-প্ৰদান কৰে, আনুগতিক উন্নয়ন, চিষ্টেম সেৱা, গতিশীল লাইব্ৰেৰী আৰু এক্সেক'উটেবল হ'ট-আপগ্ৰেডৰ বাবে।
- `full`ঃ `mux`, `hot` আৰু `mock` একেলগে সচল কৰে।

## প্ৰেফৰ্মেন্স বেন্চমাৰ্ক বিৱৰণ

${ ./bench/detail.md }

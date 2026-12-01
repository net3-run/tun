# itun

[hio](https://atomgit.com/net3/hio) पर आधारित क्रॉस-प्लेटफ़ॉर्म IPv6 वर्चुअल नेटवर्क कार्ड फैसाद लाइब्रेरी।

बिज़नेस कोड से Linux, macOS और Windows के कर्नेल इंटरफ़ेस अंतर छुपाता है; कोर-बाउंड I/O लूप, सिंगल-कोर पैकेट पूल, रनटाइम एड्रेस और राउट नियंत्रण, तथा एक वर्चुअल NIC के माध्यम से कई वर्चुअल नेटवर्क संभालने की क्षमता प्रदान करता है।

नेटवर्क, टানেल और ट्रांसपोर्ट प्रोटोकॉल कार्यान्वयन के लिए केवल इस crate पर निर्भरता आवश्यक है; सीधे प्लेटफ़ॉर्म बैकएंड चुनना ज़रूरी नहीं।

## प्रदर्शन मूल्यांकन

${ ./bench.md }

## मॉड्यूल संरचना

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 डिवाइस नियंत्रण, गतिशील एड्रेस/राउट परिवर्तन, `TunQueue` और `Vnet` एसींक्रोनस कंट्रैक्ट।
- [itun_pkt](https://crates.io/crates/itun_pkt): शून्य-क्लियरिंग सिंगल-कोर `PktPool` (डिफ़ॉल्ट 128-बाइट हेड रिज़र्वेशन और 32-बाइट टेल रिज़र्वेशन), IPv6 पार्सिंग फ़िल्टर, RFC 1071 चेकसम और GRO/GSO इंजन।
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` प्रत्येक कोर के लिए स्वतंत्र क्यू, `IFF_VNET_HDR` TCP/UDP GSO/GRO ऑफ़लोड, `AF_NETLINK` नियंत्रण और `IFA_F_NODAD`।
- [itun_mac](https://crates.io/crates/itun_mac): `utun` के साथ `recvmsg_x` / `sendmsg_x` बैच वेक्टेराइज़्ड I/O और BSD `ioctl` / `PF_ROUTE`।
- [itun_win](https://crates.io/crates/itun_win): Wintun शेअर्ड मेमोरी रिंग से IOCP में पैकेट प्रतिक्षता, IP Helper कॉन्फ़िगरेशन `DadTransmits = 0`।
- [itun_mock](https://crates.io/crates/itun_mock): बिना विशेष अधिकार के निर्धारित द्वि-दिशात्मक सिमुलेटेड NIC।
- [itun_mux](https://crates.io/crates/itun_mux): प्रीफ़िक्स ओवरलैप सत्यापन टेबल, न्यूनतम नियंत्रण इंक्रीमेंट और सिंगल-कोर स्ट्रीम कैश राउटर (डिफ़ॉल्ट `mux` फ़ीचर के साथ री-नेबल)।
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): क्रॉस-प्लेटफ़ॉर्म प्रिविलेज एस्केलेशन और सिस्टम सर्विस, डायनेमिक लाइब्रेरी और एक्ज़ीक्यूटेबल फ़ाइल हॉट अपग्रेड नज़रबंदी व पुरानी संस्करणों की एसींक्रोनस रिकवरी (`hot` फ़ीचर के साथ री-नेबल)।

प्लेटफ़ॉर्म बैकएंड को कम्पाइल-टाइम एलियास `PlatCtl`, `PlatQueue`, `open_plat` द्वारा चुना जाता है; पैकेट पाथ और कंट्रोल पाथ दोनों में `dyn` डिस्पैच नहीं होता।

## hio के साथ संबंध

रनटाइम, चैनल और सिग्नल प्रोसेसिंग [hio](https://atomgit.com/net3/hio) में एकीकृत हैं, पैकेट ब्लॉक एलोकेशन [hio_buf](https://crates.io/crates/hio_buf) में एकीकृत है।

यह crate hio के `chan` और `signal` फ़ीचर एनेबल करता है:

- `CtlHandle` `hio::chan` के लॉक-फ्री MPMC चैनल और एक-बार उत्तर इकाई का उपयोग कर किसी भी कोर से डिवाइस कोर तक नियंत्रण निर्देश पहुँचाता है।
- `stop::ctrl_c` `hio::signal` की एक-बार शटडाउन वॉचिंग का उपयोग करता है और प्रोसेस सिग्नल बैकएंड के साथ एक ही लैच साझा करता है।

प्रत्येक प्लेटफ़ॉर्म बैकएंड अपना `watch` फ़ीचर एनेबल करता है और `hio::watch::wait_raw_fd` का उपयोग कर TUN डिस्क्रिप्टर, कंट्रोल सोकेट या Wintun इवेंट तैयार होने की प्रतीक्षा करता है — बेकार पोलिंग नहीं।

बिज़नेस कोड केवल `itun` पर निर्भर करता है; hio के प्लेटफ़ॉर्म ड्राइवर को सीधे चुनना या कॉन्फ़िगर करना ज़रूरी नहीं।

## कार्यप्रकार

`run_pinned` `&TunCfg` और एक "इंडेक्स के अनुसार वर्चुअल नेटवर्क बनाए" क्लोज़र स्वीकार करता है; `serve_local` पहले से खुले क्यू, कंट्रोल प्लेन, पैकेट पूल और एक वर्चुअल नेटवर्क स्वीकार करता है।

### `serve_local`

वर्तमान थ्रेड एक क्यू का अद्वितीय मालिक है; भेजना और प्राप्त करना एक ही राउंड में अंतरंगत होते हैं — सिंगल-कोर फॉरवर्डिंग, टेस्टिंग, या कॉलर द्वारा स्वयं थ्रेड प्रबंधन की स्थितियों के लिए उपयुक्त।

कंट्रोल चैनल एक ही कोर पर संयुक्त रूप से चलता है, इसलिए स्थानीय या क्रॉस-कोर सबमिटेड कंट्रोल निर्देश कंट्रोल कोर को जागृत कर सकते हैं — टाइमर-आधारित पोलिंग की आवश्यकता नहीं।

### `run_pinned`

`queue_cnt` के अनुसार कोर-बाउंड चाल। प्रत्येक कोर का वर्चुअल नेटवर्क क्लोज़र द्वारा इंडेक्स के अनुसार बनाया जाता है; क्लोज़र दो बार कॉल होता है: डिवाइस खोलने से पहले केवल `Vnet::spec` पढ़कर फिट न होने वाली ज्यामिति अस्वीकार करना, फिर उसी कोर पर वास्तविक चालू इंस्टेंस बनाना। कॉन्स्ट्रक्टर अद्वितीय संपदा का उपयोग नहीं कर सकता, क्योंकि प्रोब इंस्टेंस तुरंत डिलीट कर दी जाती है।

क्यू की संख्या और कोर की संख्या का संबंध:

- जब बैकएंड द्वारा लौटाए गए क्यू की संख्या कोर की संख्या के बराबर हो, तो प्रत्येक कोर एक क्यू का अद्वितीय मालिक होता है और डिवाइस को सीधे चलाता है।
- जब बैकएंड केवल एक क्यू प्रकट करे (`utun`, Wintun), तो कोर-0 डिवाइस का मालिक होता है और स्ट्रीम हैश के आधार पर पैकेट बाकी कोर पर फैनाउट करता है।
- क्यू की संख्या न कोर की संख्या हो न 1 (0, या एक से अधिक परंतु कोर संख्या के बराबर नहीं) — इसे बैकएंड द्वारा समर्थित नहीं माना जाता है, सीधे त्रुटि दी जाती है, शेष क्यू को कई कोर पर जबरदस्ती बाँटना नहीं।

फैनाउट का राउटिंग की एकतरफा पाँच-टुपल हैश है; एक ही कनेक्शन के दोनों दिशाएँ भिन्न कोर पर पहुँचती हैं, इसलिए प्रत्येक स्ट्रीम की स्थिति दिशा-वार अलग रखनी होगी।

फैनाउट लिंक में चैनल भरने पर NIC ड्रॉप की तरह संभाला जाता है, कंट्रोल कोर ब्लॉक नहीं होता। अपस्ट्रीम रिप्लाई प्रति बैच में अधिकतम लगभग `64 - 64/(कोर_संख्या+1)` जगह लेता है, ताकि इसी कोर के अपने आउटगोइंग को जगह मिले।

डायरेक्ट, फैनाउट owner और वर्क कोर का आउटगोइंग सभी पैकेट-रिसीप/डाउनस्ट्रीम के साथ संयुक्त रूप से पोल होते हैं: `poll_tun_tx` दीर्घकालिक `Pending` होने पर भी पैकेट मिलते हैं और शटडाउन का जवाब देते हैं; यह कैंसल करने योग्य होना चाहिए। `Ok(0)` लौटने के बाद, अगली रिसीप, रिप्लाई या डाउनस्ट्रीम इवेंट आने तक पुनः पोलिंग नहीं होती।

### ज्यामितीय सत्यापन

रिसीव बफ़र की ज्यामिति `TunCfg` निर्धारित करता है; `Vnet::spec` केवल कम माँग सकता है। हेड रिज़र्वेशन, टेल रिज़र्वेशन या MTU कॉन्फ़िग्यூरेटेड मान से अधिक होने पर, `run_pinned` डिवाइस खोलने से पहले ही उस नेटवर्क को अस्वीकार कर देता है — वचन से भी संकरा ब्लॉक नहीं देता।

`serve_local` को `TunCfg` नहीं मिलता; यह तुलना कॉलर की ज़िम्मेदारी है।

### शटडाउन और त्रुटियाँ

यदि कोई भी कोर समाप्त हो (त्रुटि या stop), तो बाकी कोरों को रुकने का संकेत ब्रॉडकास्ट होता है; डायरेक्ट और फैनाउट दोनों में व्यवहार समान है।

सभी समाप्ति के बाद न्यूनतम इंडेक्स वाली विफल कोर की त्रुटि लौटाई जाती है, समय के अनुसार सबसे पहले वाली नहीं; `Closed` केवल फॉलबैक है, वास्तविक त्रुटि मौजूद हो तो वही लौटाई जाती है।

`run_pinned` में स्वयं कोई शटडाउन पैरामीटर नहीं है; stop स्रोत कभी पूर्ण नहीं होता, इसलिए केवल त्रुटि से समाप्ति संभव है। स्वच्छ शटडाउन चाहिए तो `run_pinned_with_stop` उपयोग करें; समाप्ति पर प्रत्येक कोर सामान्य `on_detach` से गुज़रकर `Ok(())` लौटाता है।

## सुंदर शटडाउन

`run_pinned_with_stop` एक शटडाउन फ़ैक्ट्री स्वीकार करता है। फ़ैक्ट्री प्रत्येक कोर के लिए एक बार कॉल होती है, परंतु **किसी एक** future पूर्ण होते ही runner शेष कोरों को रुकने का इवेंट ब्रॉडकास्ट कर देता है; `Notify::notify_one` का स्टोर्ड पर्मिस "अभी poll नहीं हुआ" विंडो का आच्छादन करता है, जबकि `notify_waiters` केवल प्रतीक्षाकर्ताओं के अनुपस्थित होने पर इवेंट खो देता है।

`itun::stop::ctrl_c` प्रथम Ctrl+C पर पूर्ण होता है; Unix पर `SIGTERM` का भी समानांतर उत्तर देता है। इसे hio रनटाइम में प्रथम poll पर ही एक्टिवेट करना अनिवार्य है; सिग्नल एक्टिवेट न कर सकने वाला बैकएंड future को स्थायी रूप से लटका देता है, जिससे डिवाइस चलता रहता है — अनुपस्थित सिग्नल संरचना को मौन शटडाउन में बदलना नहीं।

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
  // फ़ैक्ट्री प्रत्येक कोर के लिए एक बार कॉल होती है; कोई भी future पूर्ण होते ही सभी कोर रुक जाते हैं।
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

कंट्रोल प्लेन केवल उस कोर पर मौजूद है जहाँ कंट्रोल हैंडल है। वह कोर बाकी कोरों के `on_detach` समाप्त होने तक आदेश संभालता रहता है; पोर्ट बंद होने की प्रतीक्षा में 5 सेकंड की सीमा है, इसलिए प्रत्येक कोर detach में एड्रेस और राउट साफ़ कर सकता है। परंतु कॉल की वापसी सभी कोरों के future समाप्त होने पर निर्भर करती है; नेटवर्क स्वयं कभी वापस न लौटे तो उसे ज़बरदस्ती रद्द नहीं किया जाता।

`serve_local` भी `stop` future स्वीकार करता है। पूर्ण स्थानीय सिमुलेटेड शटडाउन उदाहरण `examples/ctrl_c.rs` में देखें।

रेंडरिंग लूप में future की प्रतीक्षा किए बिना पोलिंग करनी हो तो [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) का `CtrlC` लैच उपयोग करें:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio रनटाइम के भीतर Ctrl+C और Unix SIGTERM एक्टिवेट करें।
  if !sig.watch_shutdown() {
    // वर्तमान थ्रेड hio रनटाइम में नहीं है, सिग्नल एक्टिवेट नहीं हुआ।
    return;
  }
  loop {
    // एक फ़्रेम रेंडर करें; प्रति फ़्रेम केवल एक एटोमिक रीड, कोई future नहीं।
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` और `hio_ctrl_c` एक ही सिग्नल बैकएंड साझा करते हैं। जब तक `watch` / `watch_shutdown` कॉल न किया जाए, लैच रखने से प्रोसेस हैंडलर इंस्टॉल नहीं होता और कोई वैश्विक पार्सिड इफ़ेक्ट नहीं उत्पन्न होता।

## गतिशील नियंत्रण

प्रत्येक प्रवेश द्वार वर्चुअल नेटवर्क को क्लोनेबल `CtlHandle` देता है। डाउनस्ट्रीम टास्क डिवाइस चालू रहने के दौरान वर्चुअल IPv6 एड्रेस और राउट जोड़-हटाने या MTU समायोजित कर सकते हैं।

हैंडल एक निर्देश सबमिट करता है और कंट्रोल कोर द्वारा लागू होने की प्रतीक्षा करता है: पूरी प्रक्रिया लॉक-फ्री, निर्देश स्वयं मूव किया जाता है कॉपी नहीं, क्यू केवल एक्सपेंड होने पर एलोकेट होता है।

- समाप्त चाल के लिए बनाए गए हैंडल तुरंत `Closed` लौटाते हैं।
- जब तक कोई runner कंट्रोल सर्विस धारण न करे, तब तक बनाए गए हैंडल अगली चाल की प्रतीक्षा करते हैं, क्योंकि तभी कंट्रोल कोर मौजूद होता है और निर्देश संभालता है।
- कंट्रोल सर्विस चाल समाप्ति पर वर्तमान पीढ़ी बंद कर एक खाली नई पीढ़ी खोलता है, इसलिए रेस में देर से आए सबमिशन को भी `Closed` मिलता है, कभी-न-उत्तर नहीं।

## उपयोग प्रदर्शन

### कस्टम वर्चुअल नेटवर्क और गतिशील नियंत्रण

`Vnet` कार्यान्वित कर कर्नेल से आने वाले IPv6 डेटापैकेट संभालें, और `CtlSink` के माध्यम से रनटाइम में एड्रेस/राउट जोड़-हटाने या MTU समायोजित करें:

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
    // माउंट पर प्रारंभिक वर्चुअल IPv6 एड्रेस लिखें।
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // रिज़र्व टेल में इं-प्लेस एंकाप्सुलेशन मार्कर जोड़ें, पेलेडेटा मूव की ज़रूरत नहीं।
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // प्रथम पैकेट पर एक बार एड्रेस, राउट जोड़ें और MTU समायोजित करें; बाद की बैच में सिस्टम कॉल दोहराएँ नहीं।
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

पूर्ण चालू उदाहरण `examples/echo_mock.rs` में देखें।

### स्थानीय चाल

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

`MockTunPair` `itun::mock` में स्थित है, crate रूट पर री-एक्सपोर्ट नहीं; `CtlServer`, `serve_local`, `run_pinned_with_stop` सीधे `itun` रूट से इम्पोर्ट होते हैं।

### बहु-वर्चुअल नेटवर्क एकल NIC साझा विभाजन

डिफ़ॉल्ट री-नेबल `mux` मॉड्यूल `ClaimTable` से प्रीफ़िक्स ओवरलैप सत्यापित कर न्यूनतम कंट्रोल इंक्रीमेंट भेजता है, और `MuxRouter` द्वारा स्ट्रीम-कैश के आधार पर संगत वर्चुअल नेटवर्क पर डेलीवर्ट करता है:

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
  // तीसरा पैरामीटर डिवाइस का अपना MTU है: अंतिम नेटवर्क जो MTU घोषित करता है, उसकी छूट पर इसे रिस्टोर किया जाता है।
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

पूर्ण उदाहरण `examples/mux_demo.rs` में देखें।

## इंटरफ़ेस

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

वर्तमान कोर पर एक क्यू और एक वर्चुअल नेटवर्क चलाएँ। पहले `Vnet::spec` का सत्यापन करें कि पूल ब्लॉक वह संभाल सकता है, फिर नेटवर्क माउंट करें, भेज-ले अंतरंगत करें, रुकने या त्रुटि पर `on_detach` चलाएँ। लूप विफलता पहले रिपोर्ट होती है, अन्यथा अनमाउंट विफलता।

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

`queue_cnt` के अनुसार कोर-बाउंड चाल, प्रत्येक कोर पर एक वर्चुअल नेटवर्क। `Placement` CPU चुनता है, डिफ़ॉल्ट में भौतिक परफ़ॉर्मन्स कोर प्राथमिकता। शटडाउन स्रोत न होने पर केवल डिवाइस त्रुटि या फैनाउट वर्क कोर समाप्ति पर वापसी।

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

`run_pinned` से समान, पर प्रत्येक कोर को एक शटडाउन future मिलता है; किसी भी पूर्ण होने पर रुकने का ब्रॉडकास्ट, `Ok(())` समाप्ति। कोर संख्या, टोपोलॉजी और ज्यामिति डिवाइस खोलने से पहले जाँची जाती हैं।

### `CtlServer::new`

एक पहले से खुले सिंक्रनस डिवाइस कंट्रोल हैंडल को लपेटता है। प्रत्येक डिवाइस कोर पर केवल एक सर्विस इंस्टेंस होना चाहिए।

### `CtlServer::handle`

वर्तमान कंट्रोल पीढ़ी की ओर इशारा करने वाला `CtlHandle` बनाएँ। चाल समाप्ति के बाद इस हैंडल से निर्देश सबमिट करने पर `Closed` मिलता है; चाल से पहले बनाए गए हैंडल अगली चाल की प्रतीक्षा करते हैं।

### `CtlServer::ctl`

सर्विस द्वारा धारित सिंक्रनस डिवाइस हैंडल को उधार लें; चाल से पहले कॉन्फ़िगरेशन या चाल के बाद रीड-बैक के लिए उपयोगी।

### `CtlHandle`

`CtlSink` कार्यान्वित करें, `'static + Send + Sync + Clone`। `submit` `CtlCmd` को लॉक-फ्री क्यू में डालता है और कंट्रोल कोर द्वारा लागू होने पर पूर्ण होता है; एड्रेस, राउट और MTU के शॉर्टकट मेथड `CtlSink` प्रदान करता है।

### `stop::ctrl_c`

प्रथम Ctrl+C की प्रतीक्षा; Unix पर `SIGTERM` की भी एक साथ। `run_pinned_with_stop` का फ़ैक्ट्री या `serve_local` का stop future के रूप में उपयोग। उपलब्ध सिग्नल बैकएंड न होने पर स्थायी रूप से लटका रहता है।

### `open_plat`

लक्ष्य प्लेटफ़ॉर्म के अनुसार डिवाइस खोलें और `(PlatCtl, Vec<PlatQueue>)` लौटाएँ। Linux इंटरफ़ेस अप करता है; macOS पहले क्यू खोलता है फिर उसके नाम से कंट्रोल प्लेन बनाता है; Windows Wintun एडैप्टर और सेशन खोलता या बनाता है।

### `PlatCtl` / `PlatQueue`

कम्पाइल-टाइम चयनित प्लेटफ़ॉर्म कंट्रोल हैंडल और क्यू टाइप: Linux के लिए `LinuxTunCtl` / `LinuxTunQueue`, macOS के लिए `MacTunCtl` / `MacTunQueue`, Windows के लिए `WinTunCtl` / `WinTunQueue`। दोनों क्रमशः `TunCtl` और `TunQueue<Batch = PktBatch>` कार्यान्वित करते हैं।

### `Error`

फैसाद-स्तर त्रुटियाँ: `Tun(TunError)` कंट्रैक्ट विफलता अग्रसर, `Io(std::io::Error)` रनटाइम या डिवाइस OS विफलता अग्रसर।

### `Result`

`Result<T>` `std::result::Result<T, Error>` का एलियास है; `serve_local`, `run_pinned` और `run_pinned_with_stop` इसका उपयोग करते हैं।

## वैकल्पिक फ़ीचर

- `mux` (डिफ़ॉल्ट): `itun_mux` को `itun::mux` के रूप में री-एक्सपोर्ट, एक NIC पर कई वर्चुअल नेटवर्क।
- `mock`: `itun_mock` को `itun::mock` के रूप में री-एक्सपोर्ट, बिना विशेष अधिकार के टेस्ट डिवाइस। `MockTunPair` केवल यहीं से इम्पोर्ट किया जा सकता है।
- `hot`: `elev` को वैयवहारीक रूप में री-एक्सपोर्ट; `hotup` को `itun::hot` और `hotup::abi` को `itun::abi` के रूप में री-एक्सपोर्ट, प्रिविलेज एस्केलेशन, सिस्टम सर्विस, डायनेमिक लाइब्रेरी और एक्ज़ीक्यूटेबल फ़ाइल हॉट अपग्रेड के लिए।
- `full`: `mux`, `hot` और `mock` एक साथ एनेबल।

## प्रदर्शन मूल्यांकन विवरण

${ ./bench/detail.md }

# itun

[hio](https://atomgit.com/net3/hio) वर आधारित क्रॉस-प्लॅटफॉर्म IPv6 व्हर्च्युअल नेटवर्क इंटरफेस façade लाइब्ररी.

व्यवहार्या कोडकडे Linux, macOS व Windows चे कर्नल इंटरफेस फरक छद्म करून, कोअरला बांधलेला रिसीव-ट्रांसमिट लूप, सिंगल-कोअर पॅकेट पूल, रनटाइम अ‍ॅड्रेस व राउट नियंत्रण, तसेच एका व्हर्च्युअल नेटवर्क इंटरफेसवर एकपेक्षा जास्त व्हर्च्युअल नेटवर्क धारण करण्याची क्षमता प्रदान करते.

नेटवर्क, टनेल व ट्रान्सपोर्ट प्रोटोकॉल अंमलबजावणीसाठी फक्त या crate वर अवलंबून राहणे पुरेसे आहे, प्लॅटफॉर्म बॅकएंड थेट निवडण्याची गरज नाही.

## प्रदर्शन मूल्यांकन

${ ./bench.md }

## मॉड्यूल रचना

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 उपकरण नियंत्रण, डायनॅमिक अ‍ॅड्रेस/राउट बदल, `TunQueue` व `Vnet` असिंक करार.
- [itun_pkt](https://crates.io/crates/itun_pkt): शून्य-क्लिअर सिंगल-कोअर `PktPool` (डिफॉल्ट 128 बाइट हेडर रिझर्व्ह व 32 बाइट टेल रिझर्व्हसह), IPv6 पार्सिंग फिल्टर, RFC 1071 चेकसम व GRO/GSO इंजिन.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` प्रत्येक कोअरसाठी स्वतंत्र क्यु, `IFF_VNET_HDR` TCP/UDP GSO/GRO अनलोड, `AF_NETLINK` नियंत्रण व `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` सह `recvmsg_x` / `sendmsg_x` बॅच वेक्टराइझ्ड रिसीव-ट्रांसमिट व BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun शेअर्ड मेमोरी रिंग द्वारे IOCP वर पॅकेट इन्टेस्ट, IP Helper द्वारे `DadTransmits = 0` कॉन्फिगरेशन.
- [itun_mock](https://crates.io/crates/itun_mock): प्रिव्हिजिलेज नसलेले निर्णायक दोन्ही दिशांतील सिम्युलेटेड नेटवर्क इंटरफेस.
- [itun_mux](https://crates.io/crates/itun_mux): प्रीफिक्स ओव्हरलॅप्ह व्हॅलिडेशन टाबल, किमान कंट्रोल इन्क्रमेंट व सिंगल-कोअर फ्लो कॅश डिव्हायर्टर (डिफॉल्ट `mux` फीचुरसह सुरू).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): क्रॉस-प्लॅटफॉर्म प्रिव्हिजिलेज उन्नती व सिस्टम सेवा, डायनॅमिक लायब्ररी व इक्झिक्युटेबल फाइल हॉट अपग्रेड निरीक्षण व जुन्या आवृत्तींचे असिंक रिकव्हरी (`hot` फीचुरसह सुरू).

प्लॅटफॉर्म बॅकएंड कम्पायल-टाइम अल्यास `PlatCtl`, `PlatQueue`, `open_plat` द्वारे निवडले जाते; पॅकेट पाठ व कंट्रोल पाठ दोघांतही `dyn` डिस्पॅचिंग नाही.

## hio सह संबंध

रनटाइम, चॅनेल व सिग्नल प्रोसेसिंग आता [hio](https://atomgit.com/net3/hio) मध्ये एकीकृत झाले आहे, पॅकेट ब्लॉक अ‍ॅलोकेशन [hio_buf](https://crates.io/crates/hio_buf) मध्ये एकीकृत झाले आहे.

या crate मध्ये hio चे `chan` व `signal` फीचर्स सुरू केले जातात:

- `CtlHandle` हे `hio::chan` चे लॉक-फ्री MPMC चॅनेल व वन-टाइम रिस्पॉन्स युनिट वापरून कोणत्याही कोअरमधून उपकरण कोअरकडे कंट्रोल कमांड पाठवते.
- `stop::ctrl_c` हे `hio::signal` चे वन-टाइम shutdown-निरीक्षण वापरते, प्रक्रिया सिग्नल बॅकएंडशी त्याच लॅच शेअर करते.

प्रत्येक प्लॅटफॉर्म बॅकएंड स्वतः `watch` फीचर सुरू करून `hio::watch::wait_raw_fd` वापरून TUN डिस्क्रिप्टर, कंट्रोल सोकेट किंवा Wintun इव्हेंट रेडी होण्याची वाट पाहते, बездम पोलींग करत नाही.

व्यवहार्या कोड फक्त `itun` वर अवलंबून असतो, hio चे प्लॅटफॉर्म ड्रायव्ह थेट निवडण्याची किंवा कॉन्फिगर करण्याची गरज नाही.

## चालवण्याची पद्धत

`run_pinned` हे `&TunCfg` व इंडेक्सनुसार व्हर्च्युअल नेटवर्क तयार करण्याचा क्लोजर स्वीकारते; `serve_local` हे आधीपासून खुले केलेल्या क्यु, कंट्रोल प्लेन, पॅकेट पूल व एक व्हर्च्युअल नेटवर्क स्वीकारते.

### `serve_local`

सध्याचा थ्रेड एका क्युला एक्स्ट्रक्लूझिव्हपणे धारण करतो, रिसीव व ट्रांसमिट एकाच राउंडमध्ये एकांतरात होतात, सिंगल-कोअर फॉरवार्डिंग, टेस्टिंग किंवा कॉलर स्वतः थ्रेड व्यवस्थापन करणाऱ्या परिस्थितींसाठी योग्य.

कंट्रोल चॅनेल त्याच कोअरवर समांतरपणे चालवले जाते, त्यामुळे स्थानिक किंवा क्रॉस-कोअर सबमिट केलेली कंट्रोल कमांड कंट्रोल कोअर जागारीत करते, टाइमर-आधारित पोलींगवर अवलंबून नसते.

### `run_pinned`

`queue_cnt` नुसार कोअर बायंड करून चालवले जाते. प्रत्येक कोअरचे व्हर्च्युअल नेटवर्क क्लोजर इंडेक्सनुसार तयार करते; क्लोजर दोनदा कॉल केले जाते: उपकरण उघडण्यापूर्वी फक्त `Vnet::spec` वाचून फिट न होणारी ज्यॉमेट्री नाकारली जाते, त्यानंतर त्या कोअरवर खरंच चालणारा इन्स्टन्स तयार केला जातो. कंस्ट्रक्टर एक्स्ट्रक्लूझिव्ह संसाधन आरक्षित करू नये, कारण प्रोब इन्स्टन्स त्वरित टाकून देला जातो.

क्यु संख्या व कोअर संख्येतील संबंध:

- बॅकएंडकडून परतलेली क्यु संख्या कोअर संख्येशी समान असताना, प्रत्येक कोअरला स्वतंत्र क्यु मिळते व उपकरण थेट चालवले जाते.
- बॅकएंडने फक्त एक क्यु उघडली असताना (`utun`, Wintun), कोअर 0 उपकरण धारण करतो व फ्लो हॅशनुसार पॅकेट इतर कोअरकडे फॅनआउट करते.
- क्यु संख्या कोअर संख्याही नसेल आणि 1ही नसेल (0, किंवा 1 पेक्षा जास्त पण कोअर संख्येइतकी नसेल) तर बॅकएंड सपोर्ट नसल्याचा उल्लेख करून थेट त्रुटी दाखवली जाते, उरलेल्या क्यु इतर कोअरमध्ये लावून देत नाही.

फॅनआउट राउटिंग की एक-दिशात्मक फाइव्ह-ट्युपल हॅश असते, एकाच कनेक्शनची दोन दिशा वेगवेगळ्या कोअरवर जातात, त्यामुळे प्रति-फ्लो स्टेट दिशा-आधारितपणे वेगळी ठेवावी लागते.

फॅनआउट लिंकच्या चॅनेल फुल झाल्यावर नेटवर्क इंटरफेसनुसार पॅकेट ड्रॉप केले जातात, कंट्रोल कोअर ब्लॉक होत नाही. अपस्ट्रीम रिप्लाय प्रत्येक बॅचमध्ये जास्तीत जास्ट सुमारे `64 - 64/(कोअरसंख्या+1)` जगह घेतात, स्वतःच्या कोअरच्या आउटगोला जागा ठेवण्यासाठी.

डायरेक्ट, फॅनआउट owner व व्हायरकॉअरचे आउटगो सर्व रिसीव/डाउनस्ट्रीमसह समांतर पोलींग करतात: `poll_tun_tx` लांब काळ `Pending` असतानाही पॅकेट मिळवतात व shutdown प्रतिसाद देतात; ते कॅन्सल करायला हवे. `Ok(0)` परतल्यानंतर, पुढील रिसीव, रिप्लाय किंवा डाउनस्ट्रीम इव्हेंटपर्यंत पुन्हा पोलींग होत नाही.

### ज्यॉमेट्री व्हॅलिडेशन

रिसीव बफरची ज्यॉमेट्री `TunCfg` ने ठरवली जाते, `Vnet::spec` फक्त किमान मागू शकते. हेडर रिझर्व्ह, टेल रिझर्व्ह किंवा MTU कॉन्फिग व्हॅलू पेक्षा जास्त असल्यास `run_pinned` उपकरण उघडण्यापूर्वीच त्या नेटवर्कला नाकारते, कमिटेड पेक्षा कंखच्या ब्लॉक देत नाही.

`serve_local` ला `TunCfg` उपलब्ध नसते, ही तुलना कॉलरच्या जबाबदाऱ्येत आहे.

### shutdown व त्रुटी

कोणताही कोअर समाप्त झाल्यावर (त्रुटी किंवा stop) इतर कोअरना थांबण्याचा निर्देश प्रसारित केला जातो, डायरेक्ट व फॅनआउट दोन्ही एकसारखे वागतात.

सर्व समाप्त झाल्यावर सर्वात लहान इंडेक्स असलेल्या अपयशी कोअरची त्रुटी परतते, काळानुसार पहिली त्रुटी नसून; `Closed` फक्त बॅकस्टॉप म्हणून, खरी त्रुटी असल्यास खरी त्रुटी परतते.

`run_pinned` मध्ये स्वतः stop पॅरामीटर नाही, stop स्रोत कधीही पूर्ण होत नाही, त्यामुळे फक्त त्रुटीने समाप्त होऊ शकते. स्वच्छ shutdown हवी असल्यास `run_pinned_with_stop` वापरा, समाप्तीनंतर प्रत्येक कोअर सामान्य `on_detach` करून `Ok(())` परतवतो.

## उत्तम shutdown

`run_pinned_with_stop` हे एका stop फॅक्टरी स्वीकारते. फॅक्टरी प्रत्येक कोअरसाठी एकदा कॉल होते, पण **कोणताही एक** future पूर्ण झाल्यावरच runner इतर कोअरना stop इव्हेंट प्रसारित करते; `Notify::notify_one` चे स्टोअर्ड परमिट "अजून poll झालेले नाही" या विंडोला पुरेसे आहे, तर `notify_waiters` वर एकही वाचक नसल्यास इव्हेंट हरवतो.

`itun::stop::ctrl_c` पहिल्या Ctrl+C वर पूर्ण होतो, Unix वर `SIGTERM` लाही प्रतिसाद देतो. ते hio रनटाइममध्ये पहिल्या poll वरच अ‍ॅक्टिव्हेट होते; सिग्नल अ‍ॅक्टिव्हेट करू शकणारा बॅकएंड नसल्यास future कायमस्तराने लहंगले राहते, ज्यामुळे उपकरण चालू राहते, गमावलेल्या सिग्नल इन्फ्रास्ट्रक्चरला खणकशुद्ध shutdown करण्याऐवजी.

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
  // फॅक्टरी प्रत्येक कोअरसाठी एकदा कॉल होते; कोणताही एक future पूर्ण झाल्यावर सर्व कोअर थांबतात.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

कंट्रोल प्लेन फक्त कंट्रोल हैंडल धारण करणाऱ्या कोअरवर असते. त्या कोअर इतर कोअरच्या `on_detach` समाप्त होईपर्यंत कमांड प्रोसेस करत राहते; पोर्ट बंद होण्याची वाट पाहण्यास 5 सेकंदची मर्यादा आहे, त्यामुळे प्रत्येक कोअर detach मध्ये अ‍ॅड्रेस व राउट क्लिअ करू शकतो. पण कॉल परतणे सगळ्या कोअरच्या future समाप्त होण्यावर अवलंबून असते, नेटवर्क स्वतः कधीही परतत नसेल तर त्याला जबरदस्त कॅन्सल केले जात नाही.

`serve_local` मध्येही `stop` future स्वीकारले जाते. पूर्ण लोकल सिम्युलेशन shutdown उदाहरण `examples/ctrl_c.rs` मध्ये आहे.

रेंडरिंग लूपमध्ये future वाट पाहून पोलींग करायचे नसल्यास [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) च्या `CtrlC` लॅच वापरा:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio रनटाइममध्ये Ctrl+C व Unix SIGTERM अ‍ॅक्टिव्हेट करत.
  if !sig.watch_shutdown() {
    // सध्याचा थ्रेड hio रनटाइममध्ये नाही, सिग्नल अ‍ॅक्टिव्हेट नाही.
    return;
  }
  loop {
    // एक फ्रेम रेंडर करत; प्रत्येक फ्रेममध्ये फक्त एक अ‍ॅटोमिक वाचन, future तयार केला जात नाही.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` व `hio_ctrl_c` एकच सिग्नल बॅकएंड शेअर करतात. `watch` / `watch_shutdown` कॉल करत नसेल तर लॅच धारण करणे स्वतः प्रक्रिया हँडलर इन्स्टॉल करत नाही, नुसते ग्लोबल साईड-इफेक्टही उद्भवत नाही.

## डायनॅमिक कंट्रोल

प्रत्येक प्रवेशबिंदू क्लोन करता येणारा `CtlHandle` व्हर्च्युअल नेटवर्ककडे देतो. डॉउनस्ट्रीम टास्क उपकरण चालू असताना व्हर्च्युअल IPv6 अ‍ॅड्रेस व राउट जोडू/काढू शकतात, किंवा MTU समायोजित करू शकतात.

हैंडल एक कमांड सबमिट करून कंट्रोल कोअरला लागू होण्याची वाट पाहते: संपूर्ण प्रक्रिया लॉक-फ्री, कमांड स्वतः मोव होते कॉपी होत नाही, क्यु फक्त एक्सपँशन वेळी अ‍ॅलॉक होते.

- आधीच समाप्त झालेल्या चालू सत्रासाठी तयार केलेला हैंडल त्वरित `Closed` परतवतो.
- runner कंट्रोल सेवा धारण करत नसताना तयार केलेला हैंडल पुढील चालू सत्राची वाट पाहतो, कारण तेच कंट्रोल कोअर आहे जिथे कमांड प्रोसेस होतात.
- कंट्रोल सेवा चालू सत्र समाप्तीवर सध्याची जनरेशन बंद करून रिकामी नवीन जनरेशन उघडते, त्यामुळे रेसमध्ये विलंबाने पोहोचलेली सबमिशनही `Closed` मिळवते, कायम नसत्या उत्तराऐवजी.

## वापराची демонस्ट्रेशन

### कस्टम व्हर्च्युअल नेटवर्क व डायनॅमिक कंट्रोल

`Vnet` अमलबजावणी करून कर्नलमधून येणाऱ्या IPv6 पॅकेट प्रोसेस करा, व `CtlSink` द्वारे रनटाइममध्ये अ‍ॅड्रेस, राउट जोडू/काढू किंवा MTU समायोजित करा:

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
    // माउंट करताना प्रारंभिक व्हर्च्युअल IPv6 अ‍ॅड्रेस लिहित.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // रिझर्व्ह टेलमध्ये इन-प्लेस एन्कॅपसुलेशन मार्कर जोडत, पेयलोड डेटा हलवण्याची गरज नाही.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // पहिल्या पॅकेटला एकदाच अ‍ॅड्रेस, राउट जोडून MTU समायोजित करत, पुढील बॅचमध्ये परत सिस्टम कॉल होत नाही.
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

पूर्ण चालू उदाहरण `examples/echo_mock.rs` मध्ये आहे.

### लोकल चालवायचे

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

`MockTunPair` हे `itun::mock` मध्ये आहे, crate रूटवर re-export नाही; `CtlServer`, `serve_local`, `run_pinned_with_stop` तर थेट `itun` रूटमधून इम्पोर्ट होतात.

### एक नेटवर्क इंटरफेसवर अधिकृतपणे एकपेक्षा जास्त व्हर्च्युअल नेटवर्क डिव्हाइजन

डिफॉल्ट सुरू असलेला `mux` मॉड्यूल `ClaimTable` वापरून प्रीफिक्स ओव्हरलॅप्ह व्हॅलिडेट करून किमान कंट्रोल इन्क्रमेंट डिलिव्हर करतो, `MuxRouter` द्वारे फ्लो कॅशनुसार संबंधित व्हर्च्युअल नेटवर्ककडे वितरित करतो:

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
  // तिसरा पॅरामीटर उपकरणाचा स्वतःचा MTU आहे: शेवटचा MTU घोषित करणारा नेटवर्क गेल्यावर त्यावरून पुनर्स्थापना होते.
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

पूर्ण उदाहरण `examples/mux_demo.rs` मध्ये आहे.

## इंटरफेस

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

सध्याच्या कोअरवर एक क्यु व एक व्हर्च्युअल नेटवर्क चालवतो. आधी `Vnet::spec` पूल ब्लॉकने धारण करता येईल की नाही ते तपासून, मग नेटवर्क माउंट करून, रिसीव-ट्रांसमिट एकांतर करून, थांबले किंवा त्रुटी झाल्यावर `on_detach` चालवतो. लूप अपयशाची त्रुटी आधी दर्शवली जाते, नसल्यास अनमाउंट अपयश दर्शवले जाते.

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

`queue_cnt` नुसार कोअर बायंड करून चालवतो, प्रत्येक कोअरला एक व्हर्च्युअल नेटवर्क. `Placement` ने CPU निवड, डिफॉल्ट फिजिकल परफॉर्मेंस कोअर प्राधान्याने. stop स्रोत नसल्यास फक्त उपकरण त्रुटी किंवा फॅनआउट व्हायरकॉअर समाप्तीपर्यंत परतत नाही.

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

`run_pinned` सारखे, पण प्रत्येक कोअरला एक stop future मिळतो; कोणताही एक पूर्ण झाल्यावर stop प्रसारित करून `Ok(())` ने समाप्त. कोअर संख्या, टोपोलॉजी व ज्यॉमेट्री सर्व उपकरण उघडण्यापूर्वी तपासले जाते.

### `CtlServer::new`

आधीपासून खुले असलेले सिंक डिव्हाइस कंट्रोल हैंडल पाॅकेज करते. प्रत्येक डिव्हाइस कोअरवर फक्त एक सेवा इन्स्टन्स असावे.

### `CtlServer::handle`

सध्याच्या कंट्रोल जनरेशनकडे इशारा करणारा `CtlHandle` तयार करतो. चालू सत्र समाप्त झाल्यावर हा हैंडल कमांड सबमिट करल्यास `Closed` परतवतो; चालू सत्र सुरू होण्यापूर्वी तयार केलेला हैंडल पुढील चालू सत्राची वाट पाहतो.

### `CtlServer::ctl`

सेवा धारण करणाऱ्या सिंक डिव्हाइस हैंडलचे लोन करतो, चालू सत्र आधी कॉन्फिगरेशन किंवा चालू सत्र नंतर रीडबॅकसाठी वापरता येते.

### `CtlHandle`

`CtlSink` अमलबजावणी, `'static + Send + Sync + Clone`. `submit` हे `CtlCmd` लॉक-फ्री क्युमध्ये टाकून कंट्रोल कोअरवर लागू झाल्यावर पूर्ण होते; अ‍ॅड्रेस, राउट व MTU च्या शॉर्टकट पद्धती `CtlSink` प्रदान करते.

### `stop::ctrl_c`

पहिल्या Ctrl+C वर वाट पाहतो, Unix वर `SIGTERM` लाही वाट पाहते. `run_pinned_with_stop` ची फॅक्टरी किंवा `serve_local` चे stop future म्हणून वापरतो. उपलब्ध सिग्नल बॅकएंड नसल्यास कायमस्तराने लहंगले राहते.

### `open_plat`

लक्षित प्लॅटफॉर्मनुसार उपकरण उघडून `(PlatCtl, Vec<PlatQueue>)` परतवतो. Linux इंटरफेस अप करते; macOS आधी क्यु उघडते नंतर त्यांच्या नावाने कंट्रोल प्लेन तयार करते; Windows Wintun ऍडॅप्टर व सेशन उघडतो किंवा तयार करतो.

### `PlatCtl` / `PlatQueue`

कम्पायल-टाइम निवडलेले प्लॅटफॉर्म कंट्रोल हैंडल व क्यु टाइप: Linux साठी `LinuxTunCtl` / `LinuxTunQueue`, macOS साठी `MacTunCtl` / `MacTunQueue`, Windows साठी `WinTunCtl` / `WinTunQueue`. दोन्ही अनुक्रमे `TunCtl` व `TunQueue<Batch = PktBatch>` अमलबजावणी करतात.

### `Error`

façade स्तराची त्रुटी: `Tun(TunError)` करार अपयश प्रसारित करते, `Io(std::io::Error)` रनटाइम किंवा डिव्हाइसचे OS अपयश प्रसारित करते.

### `Result`

`Result<T>` हे `std::result::Result<T, Error>` चे अल्यास आहे, `serve_local`, `run_pinned` व `run_pinned_with_stop` याचे वापरतात.

## वैकल्पिक फीचर्स

- `mux` (डिफॉल्ट): `itun_mux` ला `itun::mux` म्हणून re-export करतो, एका नेटवर्क इंटरफेसवर अधिकृतपणे एकपेक्षा जास्त व्हर्च्युअल नेटवर्क धारण करतो.
- `mock`: `itun_mock` ला `itun::mock` म्हणून re-export करतो, प्रिव्हिजिलेज नसलेले टेस्ट डिव्हाइस प्रदान करते. `MockTunPair` फक्त इथून इम्पोर्ट करता येते.
- `hot`: `elev` तसेच re-export करतो; `hotup` ला `itun::hot` म्हणून, `hotup::abi` ला `itun::abi` म्हणून re-export करतो, प्रिव्हिजिलेज उन्नती, सिस्टम सेवा, डायनॅमिक लायब्ररी व इक्झिक्युटेबल फाइल हॉट अपग्रेडसाठी.
- `full`: `mux`, `hot` व `mock` सर्व एकत्र सुरू करतो.

## प्रदर्शन मूल्यांकन तपशील

${ ./bench/detail.md }

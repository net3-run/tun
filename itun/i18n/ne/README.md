# itun

[hio](https://atomgit.com/net3/hio) मा आधारित क्रस-प्लेटफर्म IPv6 भर्चुअल NIC फासाड लाइब्रेरी।

व्यवसायिक कोडलाई Linux, macOS र Windows का कर्नेल इन्टरफेस भिन्नताबाट टाढा राख्दै, कोर-पिन गरिएका प्रसारण/प्राप्ति लूप, एकल-कोर प्याकेट पूल, रनटाइम ठेगाना तथा रूट नियन्त्रण, र एउटै भर्चुअल NIC मा धेरै भर्चुअल नेटवर्क चलाउन सक्ने क्षमता प्रदान गर्दछ।

नेटवर्क, टनेल र ट्रान्सपोर्ट प्रोटोकलका कार्यान्वयनहरूलाई यस crate मा मात्र निर्भर रहनुपर्छ; प्लेटफर्म ब्याकएन्ड प्रत्यक्ष रूपमा छान्नु आवश्यक हुँदैन।

## प्रदर्शन मूल्याङ्कन

${ ./bench.md }

## मोड्युल संरचना

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 डिभाइस नियन्त्रण, गतिशील ठेगाना/रूट परिवर्तन, `TunQueue` र `Vnet` असिंक सम्झौताहरू।
- [itun_pkt](https://crates.io/crates/itun_pkt): शून्य-सफाइ नगर्ने एकल-कोर `PktPool` (पूर्वनिर्धारित 128 बाइट हेड रिजर्भ र 32 बाइट टेल रिजर्भ), IPv6 पार्सिङ र फिल्टरिङ, RFC 1071 चेकसम तथा GRO/GSO इन्जिन।
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` प्रति-कोर स्वतन्त्र क्यु, `IFF_VNET_HDR` TCP/UDP GSO/GRO अफलोड, `AF_NETLINK` नियन्त्रण र `IFA_F_NODAD`।
- [itun_mac](https://crates.io/crates/itun_mac): `utun` सँग `recvmsg_x` / `sendmsg_x` ब्याच भेक्टराइज्ड प्रसारण/प्राप्ति तथा BSD `ioctl` / `PF_ROUTE`।
- [itun_win](https://crates.io/crates/itun_win): Wintun साझा मेमोरी रिङलाई IOCP मा जोडेर प्याकेटको प्रतीक्षा गर्ने, IP Helper मार्फत `DadTransmits = 0` कन्फिगर गर्ने।
- [itun_mock](https://crates.io/crates/itun_mock): विशेषाधिकार नचाहिने निर्धारणिक द्विदिशात्मक सिमुलेटेड NIC।
- [itun_mux](https://crates.io/crates/itun_mux): प्रिफिक्स ओभरल्याप प्रमाणीकरण तालिका, न्यूनतम नियन्त्रण परिवर्तन र एकल-कोर फ्लो क्यास डिमल्टिप्लेक्सर (पूर्वनिर्धारित रूपमा `mux` फिचरसँग सक्षम)।
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): क्रस-प्लेटफर्म विशेषाधिकार वृद्धि र प्रणाली सेवाहरू, डायनामिक लाइब्रेरी तथा कार्यान्वयनयोग्य फाइलहरूको हट अपग्रेड सुपरिवेक्षण र पुराना संस्करणहरूको असिंक पुनःप्राप्ति (`hot` फिचरसँग सक्षम)।

प्लेटफर्म ब्याकएन्ड कम्पाइल-टाइम उपनाम `PlatCtl`, `PlatQueue`, `open_plat` मार्फत छानिन्छ; प्याकेट पथ र नियन्त्रण पथ दुवैमा `dyn` डिस्प्याच हुँदैन।

## hio सँगको सम्बन्ध

रनटाइम, च्यानल र सिग्नल ह्यान्डलिङ [hio](https://atomgit.com/net3/hio) मा एकीकृत गरिएको छ, प्याकेट ब्लक आवंटन [hio_buf](https://crates.io/crates/hio_buf) मा एकीकृत गरिएको छ।

यस crate ले hio का `chan` र `signal` फिचरहरू सक्षम गर्दछ:

- `CtlHandle` ले `hio::chan` को लक-रहित MPMC च्यानल र वन-सट उत्तर स्लट प्रयोग गरेर नियन्त्रण निर्देशहरू कुनै पनि कोरबाट डिभाइस कोरमा पठाउँछ।
- `stop::ctrl_c` ले `hio::signal` को वन-सट शटडाउन अवलोकन प्रयोग गर्दछ र प्रक्रिया सिग्नल ब्याकएन्डसँग उही ल्याच साझा गर्दछ।

प्रत्येक प्लेटफर्म ब्याकएन्डले `watch` फिचर सक्षम गरेर `hio::watch::wait_raw_fd` मार्फत TUN डिस्क्रिप्टर, नियन्त्रण सकेट वा Wintun घटना तयार हुन कुर्छ; खाली घुम्ने पोलिङ गर्दैन।

व्यवसायिक कोड `itun` मा मात्र निर्भर हुन्छ; hio का प्लेटफर्म ड्राइभरहरू प्रत्यक्ष रूपमा छान्नु वा कन्फिगर गर्नु आवश्यक हुँदैन।

## चलाउने तरिका

`run_pinned` ले `&TunCfg` र “इन्डेक्सअनुसार भर्चुअल नेटवर्क सिर्जना गर्ने” क्लोजर लिन्छ; `serve_local` ले पहिल्यै खोलिएको क्यु, नियन्त्रण प्लेन, प्याकेट पूल र एउटा भर्चुअल नेटवर्क लिन्छ।

### `serve_local`

हालको थ्रेडले एउटा क्युमा एकाधिकार राख्छ, प्रसारण र प्राप्ति उही चक्रमा एकैपटक अन्तरक्रिया गर्छन्; यो एकल-कोर फरवार्डिङ, परीक्षण वा कलरले आफैं थ्रेड व्यवस्थापन गर्ने परिस्थितिमा उपयुक्त छ।

नियन्त्रण च्यानल उही कोरमा समवर्ती रूपमा चलाइन्छ, त्यसैले स्थानीय वा क्रस-कोरबाट पेस गरिएका नियन्त्रण निर्देशहरूले नियन्त्रण कोरलाई जगाउन सक्छन्; निर्धारित समयको पोलिङमा निर्भर हुँदैन।

### `run_pinned`

`queue_cnt` अनुसार कोरमा पिन गरेर चलाइन्छ। प्रत्येक कोरको भर्चुअल नेटवर्क क्लोजरले इन्डेक्सअनुसार सिर्जना गर्छ; क्लोजर दुई पटक कल हुन्छ: डिभाइस खोल्नुअघि नफिट हुने ज्योमेट्री अस्वीकार गर्न `Vnet::spec` मात्र पढिन्छ, त्यसपछि त्यही कोरमा वास्तवमा चल्ने इन्स्ट्यान्स सिर्जना गरिन्छ। प्रोब इन्स्ट्यान्स तुरुन्तै खारेज गरिने भएकाले कन्स्ट्रक्टरले एकाधिकार स्रोतहरू कब्जा गर्नु हुँदैन।

क्यु संख्या र कोर संख्याबीचको सम्बन्ध:

- ब्याकएन्डले फर्काएको क्यु संख्या कोर संख्यासँग बराबर भएमा प्रत्येक कोरले एउटा क्युमा एकाधिकार राख्छ र डिभाइसलाई प्रत्यक्ष रूपमा चलाउँछ।
- ब्याकएन्डले एउटा मात्र क्यु उपलब्ध गराउँदा (`utun`, Wintun), 0 नम्बर कोरले डिभाइस समात्छ र फ्लो ह्यासका आधारमा प्याकेटहरू बाँकी कोरहरूमा फ्यानआउट गर्छ।
- क्यु संख्या न कोर संख्यासँग बराबर होस् न 1 (0, वा एकभन्दा बढी तर कोर संख्यासँग बराबर नहुने) भएमा ब्याकएन्डले समर्थन नगरेको मानेर सीधै त्रुटि दिइन्छ; बाँकी क्युहरूलाई धेरै कोरमा जबर्जस्ती विभाजन गरिँदैन।

फ्यानआउटको रूटिङ कुञ्जी एक-दिशात्मक पाँच-टपल ह्यास हो; उही जडानका दुवै दिशा फरक कोरमा पर्छन्, त्यसैले प्रति-फ्लो स्थिति दिशाअनुसार अलग राख्नुपर्छ।

फ्यानआउट लिंकको च्यानल भरिएमा NIC ले प्याकेट खारेज गरेसरह व्यवहार गरिन्छ, नियन्त्रण कोर अवरुद्ध हुँदैन। अपलिङ्क जवाफहरूले प्रति ब्याच अधिकतम करिब `64 - 64/(कोर संख्या+1)` ओगट्छन्, जसले आफ्नै कोरको निर्गमका लागि ठाउँ छोड्छ।

प्रत्यक्ष जडान, फ्यानआउट owner र वर्कर कोरहरूका निर्गम सबै प्याकेट प्राप्ति/डाउनलिङ्कसँग समवर्ती रूपमा पोल हुन्छन्: `poll_tun_tx` लामो समय `Pending` रहँदा पनि प्याकेट प्राप्त गर्न र शटडाउनमा प्रतिक्रिया दिन सकिन्छ; यो रद्दयोग्य हुनैपर्छ। `Ok(0)` फर्काएपछि अर्को प्याकेट प्राप्ति, जवाफी प्याकेट वा डाउनलिङ्क घटनासम्म कुर्नुपर्छ, त्यसपछि मात्र पुनः पोल गरिन्छ।

### ज्योमेट्री प्रमाणीकरण

प्याकेट प्राप्त गर्ने बफरको ज्योमेट्री `TunCfg` ले निर्धारण गर्छ, `Vnet::spec` ले त्यसभन्दा कम मात्र माग्न सक्छ। हेड रिजर्भ, टेल रिजर्भ वा MTU कन्फिगर गरिएको मानभन्दा बढी भएमा `run_pinned` ले डिभाइस खोल्नुअघि नै त्यो नेटवर्क अस्वीकार गर्छ र वाचा गरिएकोभन्दा संकीर्ण ब्लक दिँदैन।

`serve_local` ले `TunCfg` प्राप्त गर्न सक्दैन, त्यसैले यो तुलना गर्ने जिम्मेवारी कलरको हुन्छ।

### शटडाउन र त्रुटिहरू

कुनै पनि कोर समाप्त भएमा (त्रुटि वा stop) बाँकी कोरहरूलाई रोक्ने सूचना प्रसारण हुन्छ; प्रत्यक्ष जडान र फ्यानआउटको व्यवहार उही हुन्छ।

सबै समाप्त भएपछि समयमा सबैभन्दा पहिले भएको त्रुटि होइन, न्यूनतम इन्डेक्स भएको असफल कोरको त्रुटि फर्काइन्छ; `Closed` केवल फलब्याक हो, वास्तविक त्रुटि भएमा वास्तविक त्रुटि नै फर्काइन्छ।

`run_pinned` आफैंसँग शटडाउन प्यारामिटर राख्दैन, stop स्रोत कहिल्यै पूरा हुँदैन, त्यसैले यो त्रुटिसँग मात्र समाप्त हुन सक्छ। सफा शटडाउन चाहिएमा `run_pinned_with_stop` प्रयोग गर्नुहोस्; समाप्त भएपछि प्रत्येक कोरले सामान्य `on_detach` पछ्याउँछ र `Ok(())` फर्काउँछ।

## ग्रेसफुल शटडाउन

`run_pinned_with_stop` ले एउटा शटडाउन फ्याक्टरी लिन्छ। फ्याक्टरी प्रति कोर एक पटक कल हुन्छ, तर **कुनै पनि एउटा** future पूरा भएपछि runner ले बाँकी कोरहरूमा रोक्ने घटना प्रसारण गर्छ; `Notify::notify_one` को सञ्चित अनुमतिले “अझै poll नभएको” अवधि समेट्न पर्याप्त हुन्छ, जबकि `notify_waiters` ले कुर्ने कोही नभएमा घटना गुमाउँछ।

`itun::stop::ctrl_c` पहिलो Ctrl+C मा पूरा हुन्छ र Unix मा `SIGTERM` लाई पनि प्रतिक्रिया दिन्छ। यो आर्म हुन hio रनटाइमभित्र पहिलो पटक poll हुनैपर्छ; सिग्नल आर्म गर्न नसक्ने ब्याकएन्डले future लाई स्थायी रूपमा पेन्डिङ राख्छ, जसले डिभाइस चलिरहन दिन्छ र सिग्नल सुविधाको अभावलाई मौन शटडाउनमा बदल्दैन।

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
  // फ्याक्टरी प्रति कोर एक पटक कल हुन्छ; कुनै पनि future पूरा भएपछि सबै कोर रोकिन्छन्।
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

नियन्त्रण प्लेन नियन्त्रण ह्यान्डल समात्ने कोरमा मात्र हुन्छ। बाँकी कोरहरूको `on_detach` सकिएसम्म त्यस कोरले आदेशहरू प्रक्रिया गरिरहन्छ; पोर्ट बन्द हुन कुर्ने समयको 5 सेकेन्ड सीमा भएकाले प्रत्येक कोरले detach भित्र ठेगाना र रूटहरू सफा गर्न सक्छ। तर कल कहिले फर्किने भन्ने कुरा अझै पनि प्रत्येक कोरको future समाप्त हुने-नहुनेभर निर्भर हुन्छ; नेटवर्क आफैं कहिल्यै फर्किएन भने पनि त्यसलाई जबर्जस्ती रद्द गरिँदैन।

`serve_local` ले पनि `stop` future स्वीकार गर्छ। पूर्ण स्थानीय सिमुलेटेड शटडाउन उदाहरण `examples/ctrl_c.rs` मा हेर्नुहोस्।

रेन्डरिङ लूपमा future नकुर्ने गरी पोल गर्नुपर्दा [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) को `CtrlC` ल्याच प्रयोग गर्नुहोस्:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio रनटाइमभित्र Ctrl+C र Unix SIGTERM आर्म गरिन्छ।
  if !sig.watch_shutdown() {
    // हालको थ्रेड hio रनटाइमभित्र छैन, सिग्नलहरू आर्म भएका छैनन्।
    return;
  }
  loop {
    // एउटा फ्रेम रेन्डर गरिन्छ; प्रत्येक फ्रेममा एक पटक मात्र एटोमिक रिड गरिन्छ, future सिर्जना गरिँदैन।
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` र `hio_ctrl_c` ले उही सिग्नल ब्याकएन्ड साझा गर्छन्। `watch` / `watch_shutdown` नकल गरेसम्म ल्याच समात्नु मात्रले प्रक्रिया ह्यान्डलर स्थापना गर्दैन वा कुनै विश्वव्यापी दुष्प्रभाव सिर्जना गर्दैन।

## गतिशील नियन्त्रण

प्रत्येक प्रविष्टिले क्लोन गर्न मिल्ने `CtlHandle` भर्चुअल नेटवर्कलाई दिन्छ। डाउनस्ट्रिम कार्यहरूले डिभाइस चलिरहँदा भर्चुअल IPv6 ठेगाना र रूटहरू थप्न वा हटाउन, अथवा MTU समायोजन गर्न सक्छन्।

ह्यान्डलले एउटा निर्देश पेस गर्छ र नियन्त्रण कोरले लागू गर्न कुर्छ: सम्पूर्ण प्रक्रिया लक-रहित हुन्छ, निर्देश आफैं सारिन्छ प्रतिलिपि बनाइँदैन, क्युले विस्तार गर्दा मात्र आवंटन गर्छ।

- पहिल्यै समाप्त भएको रनका लागि सिर्जना गरिएको ह्यान्डलले तुरुन्तै `Closed` फर्काउँछ।
- कुनै runner ले नियन्त्रण सेवा नसमातेको अवस्थामा सिर्जना गरिएको ह्यान्डलले अर्को रन कुर्छ, किनकि त्यही बेला नियन्त्रण कोर अस्तित्वमा आउँछ र निर्देशहरू प्रक्रिया गर्छ।
- नियन्त्रण सेवाले रन समाप्त हुँदा हालको जेनरेसन बन्द गर्छ र खाली नयाँ जेनरेसन खोल्छ, त्यसैले दौडमा पछि आएका पेसहरूले पनि `Closed` प्राप्त गर्छन्, कहिल्यै उत्तर नआउने अवस्था हुँदैन।

## प्रयोग प्रदर्शन

### कस्टम भर्चुअल नेटवर्क र गतिशील नियन्त्रण

कर्नेलबाट आएका IPv6 प्याकेटहरू प्रक्रिया गर्न `Vnet` कार्यान्वयन गर्नुहोस् र `CtlSink` मार्फत रनटाइममै ठेगाना, रूट थप्न/हटाउन वा MTU समायोजन गर्नुहोस्:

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
    // माउन्ट गर्दा प्रारम्भिक भर्चुअल IPv6 ठेगाना लेखिन्छ।
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // रिजर्भ गरिएको टेलमा इन-प्लेस एनक्याप्सुलेसन मार्कर थपिन्छ, पेलोड डेटा सार्नु आवश्यक हुँदैन।
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // पहिलो प्याकेटमा एक पटक मात्र ठेगाना र रूट थपिएर MTU समायोजन गरिन्छ, पछिका ब्याचहरूमा प्रणाली कल दोहोर्याइँदैन।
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

पूर्ण चलाउन मिल्ने उदाहरण `examples/echo_mock.rs` मा हेर्नुहोस्।

### स्थानीय रूपमा चलाउने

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

`MockTunPair` `itun::mock` मा अवस्थित छ र crate रूटमा पुनः निर्यात गरिँदैन; `CtlServer`, `serve_local`, `run_pinned_with_stop` भने सीधै `itun` रूटबाट आयात गर्न सकिन्छ।

### धेरै भर्चुअल नेटवर्कले एउटै NIC साझा गर्दा डिमल्टिप्लेक्सिङ

पूर्वनिर्धारित रूपमा सक्षम `mux` मोड्युलले `ClaimTable` मार्फत प्रिफिक्स ओभरल्याप प्रमाणित गरी न्यूनतम नियन्त्रण परिवर्तन जारी गर्छ र `MuxRouter` मार्फत फ्लो क्यासका आधारमा सम्बन्धित भर्चुअल नेटवर्कमा वितरण गर्छ:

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
  // तेस्रो प्यारामिटर डिभाइसकै MTU हो: MTU घोषणा गर्ने अन्तिम नेटवर्क हट्दा यसैबाट पुनर्स्थापना गरिन्छ।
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

पूर्ण उदाहरण `examples/mux_demo.rs` मा हेर्नुहोस्।

## इन्टरफेस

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

हालको कोरमा एउटा क्यु र एउटा भर्चुअल नेटवर्क चलाउँछ। पहिले `Vnet::spec` पूल ब्लकले धान्न सक्छ कि जाँचिन्छ, त्यसपछि नेटवर्क माउन्ट गरिएर प्रसारण/प्राप्ति अन्तरक्रिया गरिन्छ र रोकिएपछि वा त्रुटि भएपछि `on_detach` कार्यान्वयन हुन्छ। लूप विफलता पहिले रिपोर्ट गरिन्छ, अन्यथा डिट्याच विफलता रिपोर्ट गरिन्छ।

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

`queue_cnt` अनुसार कोरमा पिन गरेर चलाइन्छ, प्रत्येक कोरमा एउटा भर्चुअल नेटवर्क हुन्छ। `Placement` ले CPU छान्छ र पूर्वनिर्धारित रूपमा भौतिक प्रदर्शन कोरलाई प्राथमिकता दिन्छ। शटडाउन स्रोत नभएमा डिभाइस त्रुटि वा फ्यानआउट वर्कर कोर समाप्त भएपछि मात्र फर्किन सक्छ।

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

`run_pinned` जस्तै हो, तर प्रत्येक कोरले एउटा शटडाउन future प्राप्त गर्छ; कुनै पनि पूरा भएपछि रोक्ने सूचना प्रसारण हुन्छ र `Ok(())` सँग समाप्त हुन्छ। कोर संख्या, टोपोलोजी र ज्योमेट्री सबै डिभाइस खोल्नुअघि जाँचिन्छन्।

### `CtlServer::new`

पहिल्यै खोलिएको सिंक्रोनस डिभाइस नियन्त्रण ह्यान्डललाई र्‍याप गर्छ। प्रत्येक डिभाइस कोरमा एउटा मात्र सेवा इन्स्ट्यान्स हुनुपर्छ।

### `CtlServer::handle`

हालको नियन्त्रण जेनरेसनतिर इंगित गर्ने `CtlHandle` सिर्जना गर्छ। रन समाप्त भएपछि त्यस ह्यान्डलले निर्देश पेस गर्दा `Closed` फर्काउँछ; रन सुरु हुनुअघि सिर्जना गरिएको ह्यान्डलले अर्को रन कुर्छ।

### `CtlServer::ctl`

सेवाले समातेको सिंक्रोनस डिभाइस ह्यान्डल उधारो लिन्छ, जुन रनअघि कन्फिगर गर्न वा रनपछि पुनः पढ्न प्रयोग गर्न सकिन्छ।

### `CtlHandle`

`CtlSink`, `'static + Send + Sync + Clone` कार्यान्वयन गर्छ। `submit` ले `CtlCmd` लक-रहित क्युमा पठाउँछ र नियन्त्रण कोरले लागू गरेपछि पूरा हुन्छ; ठेगाना, रूट र MTU का सरल विधिहरू `CtlSink` ले उपलब्ध गराउँछ।

### `stop::ctrl_c`

पहिलो Ctrl+C कुर्छ र Unix मा `SIGTERM` पनि कुर्छ। `run_pinned_with_stop` को फ्याक्टरी वा `serve_local` को stop future का रूपमा प्रयोग गरिन्छ। उपलब्ध सिग्नल ब्याकएन्ड नभएमा स्थायी रूपमा पेन्डिङ रहन्छ।

### `open_plat`

लक्ष्य प्लेटफर्मअनुसार डिभाइस खोल्छ र `(PlatCtl, Vec<PlatQueue>)` फर्काउँछ। Linux ले इन्टरफेस सक्रिय गर्छ; macOS ले पहिले क्यु खोल्छ र त्यसको नामबाट नियन्त्रण प्लेन बनाउँछ; Windows ले Wintun एडाप्टर र सत्र खोल्छ वा सिर्जना गर्छ।

### `PlatCtl` / `PlatQueue`

कम्पाइल-टाइममा छानिएका प्लेटफर्म नियन्त्रण ह्यान्डल र क्यु प्रकारहरू: Linux का लागि `LinuxTunCtl` / `LinuxTunQueue`, macOS का लागि `MacTunCtl` / `MacTunQueue`, Windows का लागि `WinTunCtl` / `WinTunQueue`। ती दुवैले क्रमशः `TunCtl` र `TunQueue<Batch = PktBatch>` कार्यान्वयन गर्छन्।

### `Error`

फासाड-तह त्रुटिहरू: `Tun(TunError)` ले सम्झौता विफलता फरवार्ड गर्छ, `Io(std::io::Error)` ले रनटाइम वा डिभाइसको अपरेटिङ प्रणाली विफलता फरवार्ड गर्छ।

### `Result`

`Result<T>` भनेको `std::result::Result<T, Error>` को उपनाम हो, जुन `serve_local`, `run_pinned` र `run_pinned_with_stop` ले प्रयोग गर्छन्।

## वैकल्पिक फिचरहरू

- `mux` (पूर्वनिर्धारित): `itun_mux` लाई `itun::mux` का रूपमा पुनः निर्यात गर्छ, एउटै NIC मा धेरै भर्चुअल नेटवर्क चलाउन प्रयोग गरिन्छ।
- `mock`: `itun_mock` लाई `itun::mock` का रूपमा पुनः निर्यात गर्छ र विशेषाधिकार नचाहिने परीक्षण डिभाइस उपलब्ध गराउँछ। `MockTunPair` यहाँबाट मात्र आयात गर्न सकिन्छ।
- `hot`: `elev` लाई यथावत् पुनः निर्यात गर्छ; `hotup` लाई `itun::hot` र `hotup::abi` लाई `itun::abi` का रूपमा पुनः निर्यात गर्छ, जुन विशेषाधिकार वृद्धि, प्रणाली सेवा, डायनामिक लाइब्रेरी तथा कार्यान्वयनयोग्य फाइलहरूको हट अपग्रेडका लागि प्रयोग हुन्छ।
- `full`: `mux`, `hot` र `mock` एकैसाथ सक्षम गर्छ।

## प्रदर्शन मूल्याङ्कन विवरण

${ ./bench/detail.md }

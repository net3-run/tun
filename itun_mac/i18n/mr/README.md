# itun_mac

macOS `utun` बॅच वेक्टर प्रेषण/संपादन आणि नेटिव्ह BSD नियंत्रण बॅकएंड.

XNU च्या `recvmsg_x` / `sendmsg_x` द्वारे एका सिस्टम कॉलमध्ये जास्तीत जास्त 64 डेटा पॅकेट वाहले जातात, आणि दोन `iovec` भागांनी 4-बाइट प्रोटोकॉल फॅमिली हेडर आणि IPv6 लोड वेगळे ठेवले जातात; रिसीव्ह पाथवर लोड हलवले जात नाही किंवा zero-cleared केले जात नाही.

नियंत्रण मुखा थेट BSD `ioctl` आणि `PF_ROUTE` राउटिंग संदेशांचा वापर करतो; `ifconfig` किंवा `route` प्रक्रिया सुरू करत नाही.

## प्रदर्शन मोजमाप

${ ./bench.md }

## मुख्य क्षमता

### बॅच प्रेषण/संपादन

एक `utun` नियंत्रण सोकेट म्हणजे एक क्यु, कॉन्फिगर केलेल्या क्यु संख्येला काही फरक पडत नाही; मल्टिकोर सपोर्ट हवी असल्यास वरच्या स्तरावर एका क्युवर फ्लो हैश करून फैलावले जाते.

`MacTunQueue` उघडल्यावर खासगी सिमबॉल `recvmsg_x` आणि `sendmsg_x` शोधतो:

- सिमबॉल उपलब्ध असल्यास, एका कॉलमध्ये जास्तीत जास्त 64 पॅकेट वाहले जातात.
- सॅंडबॉक्सने सिमबॉल लपवले असल्यास, स्वतःच प्रत्येक पॅकेटसाठी एक `recvmsg` / `sendmsg` वर परत जाते.

रिसीव्ह स्लॉट्स पॉल ब्लॉकपासून पुढ्यापट असतात; दुसरा iovec थेट पॅकेट लोडकडे संदर्भित असतो, पहिला 4-बाइट प्रोटोकॉल फॅमिली scratch क्षेत्रकडे. कर्नल लिहिल्यानंतर फक्त खरी लांबी दर्शवली जाते, कॉपी किंवा zero-clear केले जात नाही.

प्रेषण दर स्लॉटमध्ये IPv6 फॅमिली चिन्ह पुन्हा टाकतो, मग दोन iovec भागांनी पाठवतो; एक रिसीव्ह राउंड त्या scratch स्लॉट्सवर लेखाफेरी करते, म्हणून प्रत्येक प्रेषण पुन्हा लिहितो.

रिकामी क्यु `hio` च्या kqueue ready-wait वर suspend होते; अजूनही पॅकेट मिळालेल्या क्युसाठी काही तत्काळ पुनर्प्रयत्न केल्यावर suspend होते. `hio` नसल्यास `NotSupported` परत येतो.

रिसीव्ह स्लॉट्स समर्थन करू शकणारी फ्रेम लांबी पॉल ब्लॉकमधून हेडर आणि फट्टा reservation घालून ठरते, म्हणून `mtu_bound` ब्लॉक आकारापेक्षा कमी असू शकते; सीमापेक्षा जास्त फ्रेम स्वीकारले जात नाहीत.

### नियंत्रण मुखा

`MacTunCtl` इंटरफेस सुरू/बंद, MTU, IPv6 पत्ते आणि राउट्स व्यवस्थापित करतो:

- इंटरफेस फ्लेग्स आणि MTU `SIOCGIFFLAGS` / `SIOCSIFMTU` द्वारे जातात.
- पत्ते `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` द्वारे जातात, जोडताना `IN6_IFF_NODAD` सह.
- राउट्स `PF_ROUTE` सोकेटवरील `RTM_ADD` / `RTM_DELETE` द्वारे जातात.

पत्ता prefix बदलताना प्रथम जुन्या shape काढून टाकली जाते आणि नंतर नवीन जोडली जाते, कारण Darwin दुसऱ्या alias स्वीकारतो पण जुन्या mask ठेवतो. पत्ता काढल्यावर कर्नल राउटिंग री रद्द केली जात नाही, फक्त स्नॅपशॉटमध्ये त्याला pin करणारा preferred source साफ़ केला जातो: कर्नल ती री ठेवतो आणि सिस्टम दुसरा source पत्ता निवडतो; पुन्हा लिहिल्यास राउट रद्द होऊ शकते.

पत्ता prefix बदलताना, त्याला pin करणारे राउट प्रथम capture केले जातात, पत्ता पुन्हा लावल्यावर पुन्हा install केले जातात:

- काढण्यास अपयश: स्नॅपशॉट source-हीन format मध्ये बदलले जातो.
- काढणे यशस्वी पण source सह पुन्हा जोडण्यास अपयश: शक्य तितक्या source-हीन राउट जोडली जाते, जेणेकरून destination blackhole होत नाही; फक्त ही fallbackही अपयशी ठरल्यास त्या स्नॅपशॉटमधून काढले जाते.

राउटिंग स्नॅपशॉट प्रत्येक destination prefix साठी एकच राउट ठेवतो, कारण राउटिंग सोकेट destination + mask ने match करते. जोडताना `EEXIST` आल्यास अर्थ असा की त्या prefix साठी राउट आधीच आहे, पण ते या handle ने install केले नाही याची हमी नाही, म्हणून स्नॅपशॉटमध्ये नोंदवले जात नाही; काढताना फक्त स्नॅपशॉटमध्ये नोंदवलेले destinations पाठवले जातात, host च्या स्वतःच्या राउट्स चुकून रद्द होऊ नये.

## वापर

`utun` चे युनिट नाव कर्नल देतो, म्हणून प्रथम क्यु उघडून नाव मिळवले जाते, मग नाव, MTU आणि क्यु समर्थन करू शकणारी कमाल सीमा नियंत्रण मुखाकडे दिली जाते:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // नियंत्रण मुखा MTU आधी लागू करतो आणि इंटरफेस up करतो.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

पाकिटांचा प्रेषण/संपादन इतर बॅकएंड्स सारखाच:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## परवानगी

`utun` नियंत्रण सोकेट तयार करणे, इंटरफेस फ्लेग्स आणि MTU बदलणे, पत्ते आणि राउट्स जोडणे/काढणे यांसाठी root परवानगी लागते.

परवानगी पुरेशी नसल्यास त्रुटी `TunError::PermissionDenied` मध्ये map होते. crate स्वतः privilege escalation करत नाही; सिस्टम सेवा म्हणून चालवणे किंवा privilege escalation हवे असल्यास, `itun` चे `hot` feature वापरून [elev](https://crates.io/crates/elev) सह वापरता येते.

## इंटरफेस

### `MacTunQueue::open`

`TunCfg` नुसार एक `utun` क्यु उघडते. रिकामे नाव किंवा `utun` कर्नलकडून युनिट देते, `utun<N>` ने विशिष्ट युनिट मागितो. कॉन्फिगरेशन चुकीचे असल्यास, पॅकेट geometry pool block मध्ये फिट होत नसल्यास किंवा सोकेट सेटअप अपयशी झाल्यास त्रुटी परत येते; बफर ट्यूनिंग अपयस उघडण्यावर परिणाम करत नाही.

### `MacTunQueue::name`

कर्नलने दिलेले इंटरफेस नाव परत देते.

### `MacTunQueue::mtu_bound`

सध्याच्या pool block आणि reservation नुसार मिळू शकणारी कमाल MTU परत देते. नियंत्रण मुखा यामुळे रिसीव्हवेळी truncate होणारी MTU नाकारते.

### `MacTunCtl::open`

नियंत्रण मुखा उघडते, MTU लागू करते आणि इंटरफेस up करते. `max_mtu` साधारणपणे `queue.mtu_bound()` दिली जाते; MTU IPv6 किमानापेक्षा कमी असल्यास `InvalidMtu`, सीमारेण उडाल्यास `NoSpace` परत येते.

### `MacTunCtl` चे `TunCtl` implementation

`name`, `if_idx`, `mtu`, `set_mtu`, पत्ते आणि राउट्स जोडणे/काढणे आणि read-back प्रदान करतो. पत्ते आणि राउट्स काढणे दोन्ही idempotent आहेत; राउट्स destination नुसार match होतात.

## dependencies

- [itun_trait](https://crates.io/crates/itun_trait): क्यु, नियंत्रण मुखा आणि पत्ता प्रकार.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 पार्सिंग, checksum आणि fragment.
- [hio](https://atomgit.com/net3/hio): `watch` feature ने kqueue ready-wait.
- [libc](https://crates.io/crates/libc): Darwin नियंत्रण सोकेट, ioctl आणि राउटिंग संदेश.

## प्रदर्शन मोजमाप तपशील

${ ./bench/detail.md }

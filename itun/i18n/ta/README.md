# itun

[hio](https://atomgit.com/net3/hio) அடிப்படையிலான கிளாட்‌பிளாட்ஃபார்ம் IPv6 மெய்நிகர் நெட்வொர்க் கார்ட் முகப்புப் பித்தகம்.

நெறியாளர் குறியீட்டுக்கு Linux, macOS, Windows கெர்னல் இடைமுக வேறுபாடுகளை மறைக்கிறது; கோர்-பிணைக்கப்பட்ட அனுப்பு/பெறு சுற்று, ஒற்றை-கோர் பாக்ரட் குவி, இயக்கநேர முகவரி-பாதை கட்டுப்பாடு, ஒரே மெய்நிகர் NIC-ல் பல மெய்நிகர் நெட்வொர்க்களை தாங்கும் திறன் ஆகியவற்றை வழங்குகிறது.

நெட்வொர்க், டண்னல் மற்றும் பரவல் ப்ரோட்டோகால் நடைமுறைகள் இந்த crate-ஐ மட்டுமே சார்ந்திருந்தால் போதும்; தொகுதி பின்வாயை நேரடியாக தேர்ந்தெடுக்க தேவையில்லை.

## செயல்திறன் மதிப்பீடு

${ ./bench.md }

## தொகுதி கட்டமைப்பு

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 சாதனக் கட்டுப்பாடு, இயக்கநேர முகவரி/பாதை மாற்றங்கள், `TunQueue` மற்றும் `Vnet` ஆசிங்க் ஒப்பந்தம்.
- [itun_pkt](https://crates.io/crates/itun_pkt): பூஜ்ஜியம்-சீரமைத்த ஒற்றை-கோர் `PktPool` (இயல்பு 128 பைட் தலை பாதுகாப்பு, 32 பைட் விதி பாதுகாப்பு), IPv6 விளக்க-கட்டிலை, RFC 1071 சரிபார்ப்புத் தரவு, GRO/GSO இயந்திரம்.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` ஒவ்வொரு கோருக்கும் தனி சரக்கு, `IFF_VNET_HDR` TCP/UDP GSO/GRO நீக்குதல், `AF_NETLINK` கட்டுப்பாடு மற்றும் `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun`-உடன் `recvmsg_x` / `sendmsg_x` தொகுப்பு-வெக்டர் அனுப்பு/பெறு மற்றும் BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun பகிர்வு-நினைவக வளையம் IOCP காத்திருப்பில் பாக்ரட்டுகள், IP Helper `DadTransmits = 0` அமைப்பு.
- [itun_mock](https://crates.io/crates/itun_mock): உரிமை-இல்லாத, நிச்சயமான இருமுனை மெய்நிகர் NIC.
- [itun_mux](https://crates.io/crates/itun_mux): முன்னொட்டு மேற்பொருத்தம் சரிபார்ப்பு அட்டவணை, குறைந்த கட்டுப்பாட்டு முன்னேற்றங்கள், ஒற்றை-கோர் ஃப்ளோ-நினைவக பிரிப்பான் (இயல்பாக `mux` சிறப்பால் இயக்கப்படுகிறது).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): கிளாட்‌பிளாட்ஃபார்ம் உரிமை-உயர்த்தல் மற்றும் சிஸ்டம் சர்வீஸ், டைனமிக் லைப்ரரி மற்றும் நிறைவேற்றி வெப்ப-புதுப்பிப்பு கண்காணிப்பு, பழைய பதிப்பு ஆசிங்க் மீட்பு (`hot` சிறப்பால் இயக்கப்படுகிறது).

தொகுதி பின்வாய் `PlatCtl`, `PlatQueue`, `open_plat` என்ற தொகுப்பு-நேர மாற்றெழுத்துகள் மூலம் தேர்ந்தெடுக்கப்படுகிறது; பாக்ரட் பாதை lẫn கட்டுப்பாட்டு பாதையில் `dyn` விநியோகம் இல்லை.

## hio உறவு

இயக்கநேரம், சேனல்கள், சிப்பல் கையாளுதல் — இவை அனைத்தும் [hio](https://atomgit.com/net3/hio) இல் ஒன்றிணைக்கப்பட்டுள்ளன; பாக்ரட்-பிளாக் பங்கீடு [hio_buf](https://crates.io/crates/hio_buf) இல் ஒன்றிணைக்கப்பட்டுள்ளது.

இந்த crate hio இன் `chan` மற்றும் `signal` சிறப்புகளை இயக்குகிறது:

- `CtlHandle` — `hio::chan` இன் பூட்டு-இல்லாத MPMC சேனல் மற்றும் ஒருமுறை பதில் அலகை பயன்படுத்தி, எந்த கோரிலிருந்தும் கட்டுப்பாட்டு ஆணைகளை சாதன-கோருக்கு அனுப்புகிறது.
- `stop::ctrl_c` — `hio::signal` இன் ஒருமுறை நிறுத்த-நோக்கலை பயன்படுத்துகிறது; செயல்-சிப்பல் பின்வாயுடன் ஒரே பூட்டுவை பகிர்ந்துகொள்கிறது.

ஒவ்வொரு தொகுதி பின்வாயும் தனியாக `watch` சிறப்பை இயக்குகிறது; `hio::watch::wait_raw_fd` மூலம் TUN விவரன், கட்டுப்பாட்டு சோகட் அல்லது Wintun நிகழ்வு தயார் ஆகும்வரை காத்திருக்கிறது — சுற்று-பார்வை இல்லை.

நெறியாளர் குறியீடு `itun` மீது மட்டுமே சாரும்; hio இன் தொகுதி ட்ரைவரை நேரடியாக தேர்ந்தெடுக்க அமைக்க தேவையில்லை.

## இயக்க முறைகள்

`run_pinned` — `&TunCfg` மற்றும் "தரவு-எண்ணைப்படி மெய்நிகர் நெட்வொர்க் உருவாக்கும்" ஒரு க்ளோஜூர்; `serve_local` — ஏற்கனவே திறந்த சரக்கு, கட்டுப்பாட்டு தளம், பாக்ரட் குவி, ஒரு மெய்நிகர் நெட்வொர்க்.

### `serve_local`

தற்போதைய நிகழ் ஒரே சரக்குவை தனித்தனியாக வைத்துக்கொள்கிறது; அனுப்பு/பெறு ஒரே சுற்றில் மாறிக்கொண்டே நடக்கிறது. ஒற்றை-கோர் பரவல், சோதனை, அல்லது அழைப்பாளர் தனியாக நிகழ்களை மேலாண்மை செய்யும் பரிந்துகளுக்கு ஏற்றது.

கட்டுப்பாட்டு சேனல் ஒரே கோரில் இணை-இயக்கப்படுவதால், உள்ளூர் அல்லது இடையே-கோர் சமர்ப்பித்த கட்டுப்பாட்டு ஆணைகள் கட்டுப்பாட்டு-கோரை விழிப்பதற்கு கால-சுற்றுப்பார்வை தேவையில்லை.

### `run_pinned`

`queue_cnt` படி கோர்-நிறைவுடன் இயக்கப்படுகிறது. ஒவ்வொரு கோரின் மெய்நிகர் நெட்வொர்க் க்ளோஜூரில் தரவு-எண்ணால் உருவாக்கப்படுகிறது; க்ளோஜூர் இருமுறை அழைக்கப்படுகிறது: சாதனத்தை திறக்கும் முன் `Vnet::spec` மட்டுமே படிக்கப்பட்டு பொருங்காத வடிவியல் நிராகரிக்கப்படுகிறது, பிறகு அந்த கோரில் உண்மையான இயக்க-நகல் உருவாக்கப்படுகிறது. உருவாக்கி-பண்பு தனி-சார்புகளை பிடிக்கக்கூடாது, ஏனெனல் கண்டறிதல்-நகல் உடனே அகற்றப்படும்.

சரக்கு எண்ணும் கோர் எண்ணும் தொடர்பு:

- பின்வாய் திரும்பும் சரக்கு எண் கோர் எண்ணுக்கு சமமாக இருந்தால், ஒவ்வொரு கோருக்கும் ஒரு சரக்கு தனித்தனியாகவும், சாதனத்தை நேரடியாக இயக்கும்.
- பின்வாய் ஒரு சரக்கு மட்டுமே வெளியிடுகையில் (`utun`, Wintun), 0-வது கோர் சாதனத்தை வைத்துக்கொண்டு, ஃப்ளோ ஹாஷ் மூலம் பாக்ரட்டுகளை மற்ற கோர்களுக்கு காற்றூட்டும்.
- சரக்கு எண் கோர் எண்ணாகவும் 1-ாகவும் இல்லையெனில் (0, அல்லது 1-க்கு மேல் ஆனால் கோர் எண்ணுக்கு சமமில்லை) பின்வாய் ஆதரிக்கவில்லை என கருதப்பட்டு நேரடியாக பிழை தரப்படும், மீதமுள்ள சரக்குகளை பல கோர்களுக்கு கட்டாயம் பகிர்வதில்லை.

காற்றூட்ட பாதை-விசை ஒரே-திசை ஐந்து-திசை ஹாஷ்; ஒரே இணைப்பின் இரு திசைகளும் வெவ்வேறு கோர்களுக்கு செல்லுதால், ஃப்ளோ-நிலை திசை-அடிப்படையில் தனித்தனியாக வைக்கப்பட வேண்டும்.

காற்றூட்ட சேனல் நிரம்பினால் NIC-போல் பாக்ரட் தள்ளப்படும், கட்டுப்பாட்டு-கோர் நிற்காது. மேல்-முழங்கு பதில் ஒவ்வொரு தொகுப்பிலும் அதிகபட்சம் ~`64 - 64/(கோர்_எண்+1)` பயன்படுத்தும், சொந்த கோரின் வெளியேற்றத்திற்கு இடம் கொடுக்க.

நேரடி, காற்றூட்ட owner, பணி-கோர் ஆகியவற்றின் வெளியேற்றம் பெறுதல்/மேல்-முழங்குடன் இணை-சுற்றுப்பார்வையாகும்: `poll_tun_tx` நீண்ட காலம் `Pending` இருந்தாலும் பாக்ரட்டுகளை பெறவும் நிறுத்தத்திற்கு பதிலளிக்கவும் முடியும்; இது ரத்து-சேதமில்லா அம்சம் இருக்க வேண்டும். `Ok(0)` திரும்பிய பிறகு, அடுத்த பெறுதல், பதில் அல்லது மேல்-முழங்கு நிகழ்வு வரும் வரை மீண்டும் சுற்றுப்பார்வை இல்லை.

### வடிவியல் சரிபார்ப்பு

பெறுதல்-வெளையல் வடிவியல் `TunCfg` ல் தீர்மானிக்கப்படுகிறது; `Vnet::spec` குறைந்ததை மட்டுமே கோர முடியும். தலை பாதுகாப்பு, விதி பாதுகாப்பு அல்லது MTU அமைப்பு மதிப்பை தாண்டினால், `run_pinned` சாதனத்தை திறக்கும் முந்தையே அந்த நெட்வொர்க்கை நிராகரிக்கும்; வாக்குறுதிக்கு குறைவான பிளாக்கை வழங்காது.

`serve_local` இல் `TunCfg` கிடைக்காததால், இந்த ஒப்பீடு அழைப்பாளரின் பொறுப்பு.

### நிறுத்தம் மற்றும் பிழைகள்

எந்த கோரும் முடிய (பிழை அல்லது stop) மற்ற கோர்களுக்கு நிறுத்தம் பரவ செய்யப்படுகிறது; நேரடி மற்றும் காற்றூட்ட நடத்தை ஒரே மாதிரி.

அனைத்தும் முடிந்த பிறகு, குறைந்த எண்-தரவில் தோல்vi கோரின் பிழை திருப்பப்படும், நேர-முதல்வது அல்ல; `Closed` பின்பற்று மட்டுமே — உண்மையான பிழை இருந்தால் அது திருப்பப்படும்.

`run_pinned` இல் stop அளவுபொருள் இல்லை, stop ஆதிரம் ஒருபோதும் முடியாது, எனவே பிழையால் மட்டுமே முடியும். நல்ல நிறுத்தத்திற்கு `run_pinned_with_stop` பயன்படுத்தவும்; முடிந்த பிறகு ஒவ்வொரு கோரும் இயல்பான `on_detach` செயல்படுத்தி `Ok(())` திருப்பும்.

## மரியாதையுள்ள நிறுத்தம்

`run_pinned_with_stop` — ஒரு நிறுத்த-உருவாக்கியை பெறுகிறது. உருவாக்கி ஒவ்வொரு கோருக்கும் ஒருமுறை அழைக்கப்படுகிறது, ஆனால் **எதுவாக** future முடிந்தால் runner மற்ற கோர்களுக்கு நிறுத்த-நிகழ்வை பரவ செய்கிறது; `Notify::notify_one` இன் சேமிப்பு அனுமதி "இன்னும் poll செய்யப்படாத" இடைவெளியை அடைகிறது, ஆனால் `notify_waiters` காத்தோர் இல்லாதபோது நிகழ்வு அகழப்படுகிறது.

`itun::stop::ctrl_c` — முதல் Ctrl+C இல் முடிவடைகிறது, Unix இல் `SIGTERM` க்கும் பதிலளிக்கிறது. இது hio இயக்கநேரத்தில் முதல் poll இல் மட்டுமே தயார்படுத்தப்படும்; சிப்பலை தயார்படுத்த இயலாத பின்வாய் future கிடைக்காது வரை தொங்கவிடும், சாதனம் இயக்கம் தொடரும், சிப்பல்-வசதி இல்லாததை அமைதி-நிறுத்தமாக மாற்றாது.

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
  // உருவாக்கி ஒவ்வொரு கோருக்கும் ஒருமுறை அழைக்கப்படும்; எந்த future முடிந்தால் அனைத்து கோர்களும் நிற்கும்.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

கட்டுப்பாட்டு தளம் கட்டுப்பாட்டு-கைப்பிடியை வைத்திருக்கும் கோரில் மட்டுமே உள்ளது. அந்த கோர் மற்ற கோர்களின் `on_detach` முடியும் வரை ஆணைகளை கையாளும்; போர்ட் அடைதல் காத்திருப்புக்கு 5 வினாடி உச்சம் இருப்பதால், ஒவ்வொரு கோரும் detach இல் முகவரிகள் மற்றும் பாதைகளை சுத்தம் செய்ய முடியும். ஆனால் அழைப்பு திரும்புவது ஒவ்வொரு கோரின் future முடிவதையே சாரும்; நெட்வொர்க் ஒருபோதும் திரும்பவில்லை என்றால் கட்டாயம் ரத்து செய்யப்படாது.

`serve_local` இடையே stop future ஏற்கிறது. முழு உள்ளூர் மோக் நிறுத்த-உதாரணம் `examples/ctrl_c.rs` இல் காண்க.

வரைவு சுற்றில் future காத்திருக்காமல் சுற்றுப்பார்வை தேவைப்படும்போது, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) இன் `CtrlC` பூட்டை பயன்படுத்தவும்:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio இயக்கநேரத்தில் Ctrl+C மற்றும் Unix SIGTERM-ஐ தயார்படுத்துகிறது.
  if !sig.watch_shutdown() {
    // தற்போதைய நிகழ் hio இயக்கநேரத்தில் இல்லை, சிப்பல் தயார்படுத்தப்படவில்லை.
    return;
  }
  loop {
    // ஒரு பதிவேடம் வரை; ஒவ்வொரு பதிவேடத்திலும் ஒரு அணு-படிப்பு மட்டுமே, future உருவாக்கப்படாது.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` மற்றும் `hio_ctrl_c` ஒரே சிப்பல் பின்வாயை பகிர்ந்துகொள்கின்றன. `watch` / `watch_shutdown` அழைக்கப்படவில்லை என்றால், பூட்டை வைத்திருப்பது செயல்-சாரியை நிறுவுவதில்லை, உலகளாவிய பக்க-விளைவுகளும் இல்லை.

## இயக்கநேர கட்டுப்பாடு

ஒவ்வொரு நுழைவாயிலும் மெய்நிகர் நெட்வொர்க்கு நகலிக்கக்கூடிய `CtlHandle` ஐ அளிக்கிறது. கீழ்-நோக்கு பணி சாதனம் இயங்கும்போது மெய்நிகர் IPv6 முகவரிகள், பாதைகள் சேர/அழி, MTU சரிசெய்தல் செய்யலாம்.

கைப்பிடி ஒரு ஆணையை சமர்ப்பித்து கட்டுப்பாட்டு-கோர் பயன்படுத்துவதை காத்திருக்கும்: முழுவதும் பூட்டு-இல்லாத, ஆணை நகர்த்தப்படுகிறது நகல் அல்ல, சரக்கு வரவிரிக்க மட்டுமே ஒதுக்கப்படுகிறது.

- முடிந்த இயக்கத்திற்கு உருவாக்கிய கைப்பிடி உடனே `Closed` திருப்பும்.
- எந்த runner-மும் கட்டுப்பாட்டு-சேவை வைத்திருக்காதபோது உருவாக்கப்பட்ட கைப்பிடி அடுத்த இயக்கத்திற்கு காத்திருக்கும், ஏனெனல் கட்டுப்பாட்டு-கோர் அப்போதுதான் உள்ளதுமே ஆணைகளை கையாளும்.
- கட்டுப்பாட்டு-சேவை இயக்கம் முடிவதில் தற்போதைய தலைமுறையை மூடி புதிய காலியான தலைமுறையை திறக்கும், எனவே முட்டட்டியில் தாமதமான சமர்ப்பிப்புகளும் `Closed` பெறும், எப்போதும் பதில் இல்லாத அல்ல.

## பயன்பாட்டு நிரூபணம்

### தனிப்பயன் மெய்நிகர் நெட்வொர்க் மற்றும் இயக்கநேர கட்டுப்பாடு

`Vnet` நடைமுறைப்படுத்தி கெர்னலில் இருந்து IPv6 பாக்ரட்டுகளை கையாளவும், `CtlSink` மூலம் இயக்கநேரத்தில் முகவரி/பாதை சேர/அழி அல்லது MTU சரிசெய்தல்:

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
    // பொருந்தும்போது தொடக்க மெய்நிகர் IPv6 முகவரை எழுதுகிறது.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // பாதுகாக்கப்பட்ட விதியில் இடமில்லாமல் உறை-குறியை சேர்க்கிறது, சுமை-தரவை நகர்த்த தேவையில்லை.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // முதல் பாக்ர்டில் முகவரி, பாதை சேர்த்து MTU சரிசெய்தல் ஒருமுறை மட்டுமே; பின் தொகுப்புகளில் சிஸ்டம்-அழைப்புகள் மீண்டும் இல்லை.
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

முழு இயக்கக்கூடிய உதாரணம் `examples/echo_mock.rs` இல் காண்க.

### உள்ளூர் இயக்கம்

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

`MockTunPair` — `itun::mock` இல் உள்ளது, crate மூலத்தில் மீதேற்றப்படவில்லை; `CtlServer`, `serve_local`, `run_pinned_with_stop` நேரடியாக `itun` மூலத்திலிருந்து இறக்குமதி செய்யப்படுகின்றன.

### பல மெய்நிகர் நெட்வொர்க்கள் ஒரே NIC பங்கிடுதல்

இயல்பாக இயக்கப்பட்ட `mux` தொகுதி `ClaimTable` மூலம் முன்னொட்டு மேற்பொருத்தம் சரிபார்த்து குறைந்த கட்டுப்பாட்டு முன்னேற்றங்களை வழங்குகிறது, `MuxRouter` மூலம் ஃப்ளோ-நினைவக படி சரியான மெய்நிகர் நெட்வொர்க்கு விநியோகிக்கிறது:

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
  // மூன்றாம் அளவுபொருள் சாதனத்தின் சொந்த MTU: கடைசியாக MTU அறிவித்த நெட்வொர்க் வெளியேறுகையில் இது மீட்டமைப்பதற்கு பயன்படுகிறது.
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

முழு உதாரணம் `examples/mux_demo.rs` இல் காண்க.

## இடைமுகம்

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

தற்போதைய கோரில் ஒரு சரக்கு மற்றும் ஒரு மெய்நிகர் நெட்வொர்க் இயக்குகிறது. முதலில் `Vnet::spec` குவி-பிளாக்கில் பொருங்குமோ சரிபார்த்து, பிறகு நெட்வொர்க் பொருத்தி, அனுப்பு/பெறு மாற்றி, நிறுத்தம் அல்லது பிழைக்கு பிறகு `on_detach` செயல்படுத்துகிறது. சுற்று-தோல்வி முதலில் 보고ப்படும், இல்லையெனில் அகற்றல்-தோல்வி.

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

`queue_cnt` படி கோர்-நிறைவு, ஒரு கோருக்கு ஒரு மெய்நிகர் நெட்வொர்க். `Placement` CPU ஐ தேர்ந்தெடுக்கும், இயல்பாக இயற்பியல் செயல்திறன் கோர்களுக்கு முன்னுரிமை. stop ஆதிரம் இல்லையெனில் சாதன-பிழை அல்லது காற்றூட்ட பணி-கோர் முடிவதில் மட்டுமே திரும்பும்.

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

`run_pinned` போல, ஆனால் ஒவ்வொரு கோருக்கும் ஒரு stop future; எதுவும் முடிந்தால் நிறுத்தம் பரவி, `Ok(())` முடியும். கோர் எண், அமைப்பு, வடிவியல் — சாதனத்தை திறக்கும் முந்தையே சரிபார்க்கப்படும்.

### `CtlServer::new`

ஏற்கனவே திறந்த ஒத்திசைவு சாதன-கட்டுப்பாட்டு கைப்பிடியை பொதிவு செய்கிறது. ஒவ்வொரு சாதன-கோருக்கும் ஒரு சேவை-நகல் மட்டுமே இருக்க வேண்டும்.

### `CtlServer::handle`

தற்போதைய கட்டுப்பாட்டு தலைமுறைக்கு `CtlHandle` உருவாக்குகிறது. இயக்கம் முடிந்த பிறகு இந்த கைப்பிடி ஆணை சமர்ப்பித்தால் `Closed` திருப்பும்; இயக்கம் தொடங்கும் முன் உருவாக்கப்பட்ட கைப்பிடி அடுத்த இயக்கத்திற்கு காத்திருக்கும்.

### `CtlServer::ctl`

சேவை வைத்திருக்கும் ஒத்திசைவு சாதன-கைப்பிடியை வரையறை-கடன் எடுக்கிறது; இயக்கம் முன் அமைப்புகள் அல்லது இயக்கம் பிறகு மீட்டெடுக்க பயன்படுத்தலாம்.

### `CtlHandle`

`CtlSink` நடைமுறைப்படுத்துகிறது, `'static + Send + Sync + Clone`. `submit` — `CtlCmd` ஐ பூட்டு-இல்லாத சரக்குக்கு அனுப்பி கட்டுப்பாட்டு-கோர் பயன்படுத்துமளவு காத்திருக்கிறது; முகவரி, பாதை, MTU சிறப்பு-முறைகள் `CtlSink` வழங்குகிறது.

### `stop::ctrl_c`

முதல் Ctrl+C காத்திருக்கிறது, Unix இல் `SIGTERM` க்கும் ஒரே நேரத்தில் காத்திருக்கிறது. `run_pinned_with_stop` இன் உருவாக்கியாக அல்லது `serve_local` இன் stop future ஆக பயன்படுகிறது. சிப்பல் பின்வாய் இல்லையெனல் கிடைக்காது வரை தொங்கும்.

### `open_plat`

இலக்கு தொகுதிக்கு சாதனத்தை திறந்து `(PlatCtl, Vec<PlatQueue>)` திருப்புகிறது. Linux இடைமுகத்தை எடுக்கிறது; macOS முதலில் சரக்கு திறந்து அதன் பெயரால் கட்டுப்பாட்டு தளம் உருவாக்குகிறது; Windows Wintun இணைப்பான் மற்றும் நிகழ் திறக்க அல்லது உருவாக்கும்.

### `PlatCtl` / `PlatQueue`

தொகுப்பு-நேரம் தேர்ந்தெடுக்கப்பட்ட தொகுதி கட்டுப்பாட்டு-கைப்பிடி மற்றும் சரக்கு வகைகள்: Linux — `LinuxTunCtl` / `LinuxTunQueue`, macOS — `MacTunCtl` / `MacTunQueue`, Windows — `WinTunCtl` / `WinTunQueue`. அவை முறையே `TunCtl` மற்றும் `TunQueue<Batch = PktBatch>` நடைமுறைப்படுத்துகின்றன.

### `Error`

முகப்பு-படு பிழைகள்: `Tun(TunError)` ஒப்பந்த-தோல்விகளை பரவும், `Io(std::io::Error)` இயக்கநேரம் அல்லது சாதன OS-தோல்விகளை பரவும்.

### `Result`

`Result<T>` — `std::result::Result<T, Error>` இன் மாற்றெழுத்து; `serve_local`, `run_pinned`, `run_pinned_with_stop` பயன்படுத்துகின்றன.

## விருப்ப சிறப்புகள்

- `mux` (இயல்பு): `itun_mux` ஐ `itun::mux` என மீதேற்றுகிறது, ஒரு NIC-ல் பல மெய்நிகர் நெட்வொர்க்களை தாங்க.
- `mock`: `itun_mock` ஐ `itun::mock` என மீதேற்றுகிறது, உரிமை-இல்லாத சோதனை-சாதனத்தை வழங்குகிறது. `MockTunPair` இங்கே மட்டுமே இறக்குமதி செய்யலாம்.
- `hot`: `elev` ஐ அப்படியே மீதேற்றுகிறது; `hotup` ஐ `itun::hot` என, `hotup::abi` ஐ `itun::abi` என மீதேற்றுகிறது — உரிமை-உயர்த்தல், சிஸ்டம் சர்வீஸ், டைனமிக் லைப்ரரி மற்றும் நிறைவேற்றி வெப்ப-புதுப்பிப்புக்கு.
- `full`: `mux`, `hot`, `mock` ஒரே நேரத்தில் இயக்குகிறது.

## செயல்திறன் மதிப்பீட்டு விவரங்கள்

${ ./bench/detail.md }

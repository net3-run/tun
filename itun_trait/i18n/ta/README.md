# itun_trait

தூய IPv6 மெய்நிகர் பிணைய அட்டையின் தரவுத் தளம் மற்றும் கட்டுப்பாட்டுத் தள ஒப்பந்த அடுக்கு.

தள backend-கள், packet processing engine மற்றும் மேலடுக்கு மெய்நிகர் பிணையம் ஆகியவை இங்கு வரையறுக்கப்பட்ட வகைகள் மற்றும் பண்புகளை மட்டுமே சார்ந்திருக்கும்; எனவே ஒவ்வொரு அடுக்கும் ஒருமுறை மட்டும் implement செய்தால் போதும்; அடிப்படை Linux TUN, macOS `utun`, Wintun அல்லது memory-simulated device என்று தெரிய வேண்டியதில்லை.

இந்த crate சாதனம், buffer அல்லது runtime எதையும் வைத்திருக்காது; மெய்நிகர் பிணையம் peer-ஐ எவ்வாறு முகவரியிட வேண்டும் என்பதையும் வரையறுக்காது.

அனைத்து async methods-ம் raw `impl Future`-ஐத் திருப்பித் தரும்; வெளிப்படையான `use<..>` capture list உண்டு; `dyn`, boxed future அல்லது `Send` bound இல்லை: runtime thread-க்கு core-ஐ தனியாக ஒதுக்குவதால், future முழுவதும் `!Send` borrow-ஐ வைத்திருக்கலாம்.

## முக்கிய திறன்கள்

### பூஜ்ய-நகல் பொதிகள் மற்றும் தொகுதிகள்

`TunPkt` payload-க்கு முன்னும் பின்னும் தலா ஒரு எழுதக்கூடிய இடத்தை வைத்திருக்கும்: encapsulation header, AEAD nonce மற்றும் authentication tag ஆகியவை அதே இடத்தில் படிக்க/எழுதப்படும்; payload bytes நகர்த்தப்படுவதில்லை.

`TunBatch` arrival order-ல் packets-ஐ சுமந்து, underlying vector-ஐ மீண்டும் பயன்படுத்தும்; send path நேரடியாக `alloc_one`-ஐ அழைத்து batch-க்குச் சொந்தமான pool-இல் இருந்து allocate செய்யும்; pool-ஐ தொடாது.

### async வரிசை

`TunQueue` batch send/receive வழங்கும். receive செய்யும்போது caller அனுப்பிய batch-ல் சேர்க்கப்பட்டு, இம்முறை புதிதாகச் சேர்ந்த எண்ணிக்கையைத் திருப்பித் தரும்; `Ok(0)` என்றால் தற்போது packet இல்லை; receive future-ஐ cancel செய்தால் batch அப்படியே இருக்க வேண்டும், ஏனெனில் runtime அதை shutdown signal-உடன் race செய்யும்.

send ஆனது device உண்மையாக consume செய்த leading entries-ன் எண்ணிக்கையைத் திருப்பும்; மீதமுள்ள entries அடுத்த சுற்றுக்கு இருக்கும். Backend same-flow packets-ஐ merge செய்யலாம், எனவே இந்த எண்ணிக்கை உள்ளீட்டு packet எண்ணிக்கையை விடக் குறைவாக இருக்கலாம். Send தோல்வியில் ஏற்கனவே பகுதியாக consume ஆகியிருக்கலாம்; caller முழு batch-ஐயும் discard செய்ய வேண்டும், retry செய்யக்கூடாது; மீண்டும் அனுப்பப்படுவதைத் தவிர்க்க வேண்டும்.

### கட்டுப்பாட்டுத் தளம்

`TunCtl` என்பது device core-ல் உள்ள synchronous handle; `CtlSink` எந்த core-ம் வைத்திருக்கக்கூடிய async submission port; `CtlCmd` இரண்டும் பகிரும் instruction set: address add/delete, route add/delete, whole-table sync மற்றும் MTU adjust.

- ஒரு address-க்கு ஒரே prefix மட்டுமே வைத்திருக்கப்படும்; deletion address identity-யால் நடைபெறும்; entry ஏற்கனவே இல்லாவிட்டால் வெற்றியாகக் கருதப்படும்.
- ஒரு managed destination prefix-க்கு ஒரே route மட்டுமே வைத்திருக்கப்படும்; deletion identity-யால் நடைபெறும்; ஏற்கனவே இல்லாவிட்டாலும் வெற்றியாகக் கருதப்படும்.
- System தானாக உருவாக்கிய rows snapshot-derived deletion-ஆல் நீக்கப்படா; சாதாரண add/delete system rows-ஐ மாற்றாது.
- `sync_addr_li` மற்றும் `sync_route_li` முழு இயந்திரத்திற்கான reconciliation: address அல்லது destination prefix-ஆல் ஒப்பிட்டு, வேறுபாடுகளை மட்டும் அனுப்பும். ஒரே address திரும்பத் திரும்ப வந்தால் கடைசி spelling வெல்லும்; prefix மாற்றம் என்பது ஒரு deletion கூட்டல் ஒரு addition.
- Route comparison இரு பக்கமும் `norm_route` வழியாகச் செல்லும். Default implementation destination prefix-ஐ network address-க்கு mask செய்து, unspecified preferred source-ஐ `None`-ஆக fold செய்யும்; Linux கூடுதலாக metric `0`-ஐ kernel default priority `1024`-ஆக fold செய்யும், எனவே Linux-ல் `metric: 0` என்பது default priority, wildcard அல்ல. Implementation idempotent ஆக இருக்க வேண்டும்; `add_route`, `del_route`, `route_li` ஆகியவை ஒரே வடிவத்தைப் பயன்படுத்த வேண்டும்.

### கட்டுப்பாட்டுத் தள snapshot

`CtlCache` ஒரு சாதனத்தில் install செய்யப்பட்ட addresses மற்றும் routes-ஐ சேமித்து, `TunCtl::addr_li` மற்றும் `TunCtl::route_li` ஒவ்வொரு முறையும் kernel-ஐ படிக்க வேண்டியதில்லை.

இது snapshot மற்றும் identity rules-ஐ மட்டும் பராமரிக்கும்; system calls, errno idempotence மற்றும் ஒவ்வொரு platform-க்கான normalized forms backend-ல் இருக்கும்:

- ஒரு address-க்கு ஒரே prefix மட்டும்; deletion address identity-யால் நடைபெறும்; அந்த address-ன் அனைத்து prefix forms-ஐயும் அழிக்கும்.
- இயல்பாக ஒரு destination prefix-க்கு ஒரே route; Linux managed routes destination prefix கூட்டல் metric-ஆல் வேறுபடுத்தப்படும்; macOS, Windows மற்றும் simulated devices destination prefix-ஆல் deduplicate செய்யும்.
- kernel முழு table-ஆல் override செய்யும்போது முழுமையாக duplicate ஆனவை மட்டும் நீக்கப்படும், எனவே kernel-ல் same destination-க்கு பல metric routes இருந்தால் backend பழைய rows-ஐ நீக்கும் வரை அவை தெரியும்.
- Address delete ஆன பிறகு அதைப் pin செய்த routes-ல் preferred source மட்டும் காலியாகும்; row அப்படியே இருக்கும்.

### மெய்நிகர் பிணைய வாழ்க்கைச்சক্রம்

`Vnet` attach, receive, send poll மற்றும் detach ஆகிய நான்கு நிலைகளை வரையறுக்கும். Control handles call மூலம் அனுப்பப்படும், network-ல் சேமிக்கப்படா; எனவே network device ஆயுளை மீறிய handles-ஐ வைத்திருக்க முடியாது.

`VnetSpec` அறிவிக்கும் headroom, tailroom மற்றும் MTU ஆகியவை `TunCfg` config values-ஐ விடக் குறைவாகவோ சமமாகவோ மட்டுமே இருக்க வேண்டும். Receive buffer geometry device-ஆல் தீர்மானிக்கப்படும்; `run_pinned` device திறக்கும் முன் அதிகமான declaration-ஐ நிராகரிக்கும்; `serve_local`-க்கு ஒப்பிட `TunCfg` இல்லை, அதனால் caller பொறுப்பேற்க வேண்டும்.

### packet விவரணை மற்றும் முகவரி வகைகள்

`PktMeta` 16 bytes-க்கு மேல் இல்லை; flow hash, `NetId`, GSO segment size, checksum location மற்றும் state ஆகியவற்றைக் கொண்டுள்ளது. GSO packet மூன்று நிலைகள்: offload இல்லாமல் checksum முழுமையானது; offload இல்லாமல் checksum நிரப்பப்பட வேண்டியது; segmented offload-உடன். offload உள்ளபோது checksum slot offload type-ஆல் தீர்மானிக்கப்படும்; `needs_csum` இனி authoritative அல்ல.

`Ipv6Cidr` construction நேரத்தில் host bits-ஐ வைத்திருக்கும், ஏனெனில் address declaration kernel-க்கு அப்படியே செல்ல வேண்டும்; `network` மற்றும் `Ipv6Route::masked` மட்டுமே masked network-ஐ identity-ஆக எடுத்துக்கொள்ளும். `is_claimable` address-ஐ மட்டும் சரிபார்த்து link-local, multicast, loopback மற்றும் unspecified address-களை நிராகரிக்கும்; prefix length-ஐ caller தீர்மானிக்க வேண்டும்; backend இத்தகைய declarations-க்கு ஒருமனதாக `NotSupported` திருப்பும்.

`Ipv6Route`-ன் `pref_src` Linux, macOS-ல் செயல்படும்; Windows-ன் forwarding row-ல் இந்த field இல்லை, அது cache difference-ல் மட்டும் பங்கேற்கும்; `metric` Linux, Windows-ல் செயல்படும்; macOS route message-ல் இந்த field இல்லை, அதுவும் cache difference-ல் மட்டும் பங்கேற்கும்.

`TunCfg` default values ஏற்கனவே single-queue IPv6 NIC ஒன்றை நேரடியாகத் திறக்கக்கூடியவை: MTU 1500, headroom 128 bytes, tailroom 32 bytes, link-local மற்றும் multicast noise filtering, `vnet_hdr` enabled. Name 15 bytes-க்குள் letters, digits, `_`, `-`, `.` மட்டும்; dot அல்லது space-ல் முடியக்கூடாது.

## குறைந்தபட்ச implementation

receive batch-ஐ மட்டும் காலி செய்யும் network ஒன்றை implement செய்து, attach நேரத்தில் ஒரு address-ஐ அறிவிக்கவும்:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // attach நேரத்தில் மெய்நிகர் IPv6 முகவரியை எழுதும்; தோல்வி இந்த run-ஐ நிறுத்தும்.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // batch மீண்டும் பயன்படுத்தப்படும்; network packets-ஐ வைத்திருக்க வேண்டுமானால் அவற்றைத் தானே copy செய்து வெளியே எடுக்க வேண்டும்.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // send செய்ய வேண்டிய packet இல்லாதபோது 0 திருப்பும்; send path அடுத்த device event வரை காத்திருந்து மீண்டும் poll செய்யும்.
    Ok(0)
  }
}
```

## இடைமுகங்கள்

### `Vnet`

Network lifecycle-ன் ஒரே நுழைவு. `on_attach` மற்றும் `on_detach` இயல்பாக வெற்றி; `on_tun_rx` மற்றும் `poll_tun_tx` கட்டாயம் implement செய்ய வேண்டும். Runtime receive மற்றும் `poll_tun_tx`-ஐ ஒரே நேரத்தில் poll செய்யும்; receive முதலில் முடிந்தால் send future drop செய்யப்படும், எனவே network packets-ஐ முன்கூட்டியே batch-ல் வைக்கலாம்; ஆனால் batch-ல் வைக்கப்பட்ட ஒவ்வொரு packet-ஐயும் தனித்தனியாக send செய்ய முடிய வேண்டும்.

### `VnetSpec`

Network-க்குத் தேவையான headroom, tailroom மற்றும் max packet length-ஐ அறிவிக்கவும். Default values `TunCfg`-உடன் ஒத்தவை.

### `TunQueue`

Device queue. `recv_batch` packet wait phase-ல் மட்டுமே cancel செய்ய அனுமதிக்கப்படும்; `send_batch` cancel safety உறுதி இல்லை; device tear-down நேரத்தில் மட்டும் drop செய்யப்படும்.

### `TunCtl`

Synchronous control handle. `apply_cmd` `CtlCmd`-ஐ concrete methods-க்கு dispatch செய்யும்; `sync_addr_li` மற்றும் `sync_route_li` minimal diff reconciliation வழங்கும்; `norm_route` device route-ஐ சேமிக்கும் வடிவத்தை வரையறுக்கும்.

### `CtlSink`

Async control submission port. `submit` ஒரு instruction-ஐ சமர்ப்பித்து device apply செய்த பிறகு முடியும்; மற்ற methods `TunCtl`-ன் அதே பெயர் operations-க்கான shortcut wrappers. Whole-table sync என்பதும் முழு device-ஐ reconcile செய்வதே; பல networks ஒரு device-ஐ பகிர்ந்தால் entry-by-entry add/delete செய்ய வேண்டும்.

### `CtlCache`

Backend-கள் பகிரும் address மற்றும் route snapshot. `addr_li` / `route_li` sort & deduplicate செய்த read-only list-ஐத் திருப்பும்; `replace_addr_li` / `replace_route_li` kernel முழு table-ஆல் override செய்யும்; `record_addr` / `forget_addr` address identity-யால் ஒரு prefix-ஐ பராமரிக்கும், `addr` அந்த address-ன் முதல் shape-ஐ எடுக்கும், `contains_addr` சரியான shape உள்ளதா எனத் தீர்மானிக்கும்; `record_route` / `forget_route` destination prefix-ஆல் ஒரு route-ஐ பராமரிக்கும், `record_route_at` / `forget_route_at` Linux destination prefix கூட்டல் metric-ஆல் பராமரிக்க உதவும்; `route_other_metric` same destination, வேறு metric-ன் பழைய row-ஐ தேடும்; `clear_pref_src` address delete ஆன பிறகு pinned route-ன் preferred source-ஐ காலி செய்யும். System calls மற்றும் errno handling இந்த type-ல் இல்லை.

### `CtlCmd`

கட்டுப்பாட்டு கட்டளை enum: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Single packet-ன் header/tail-ஐ அதே இடத்தில் edit செய்யும் interface. ஒவ்வொரு operation-ம் வெற்றி அல்லது packet-ஐ மாற்றாமல் வைத்திருக்கும்: reserve போதவில்லை என்றால் `false` அல்லது `None` திருப்பும்; payload-ஐ truncate செய்யாது.

### `TunBatch`

Ordered batch container: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` device ஏற்கனவே receive செய்த leading packets-ஐ நீக்கப் பயன்படும்.

### `TunCfg`

Device config. `validate` திறக்கும் முன் minimum MTU, queue count non-zero மற்றும் interface name validity-ஐ சரிபார்க்கும்; platform இந்த type ஏற்றுக்கொண்ட மதிப்புகளை இன்னும் நிராகரிக்கலாம்; அதை concrete backend report செய்யும்.

### `Ipv6Cidr`

Address கூட்டல் prefix length. `FromStr` ஆதரவு: bare address `/128` ஆக parse ஆகும்; `addr/prefix` அதற்குரிய prefix ஆக parse ஆகும்; prefix 128-ஐ மீறினால் `InvalidCidr` திருப்பும். `is_claimable` address claim செய்யலாமா எனத் தீர்மானிக்கும்.

### `Ipv6Route`

Destination prefix, preferred source மற்றும் metric. `masked` destination-ஐ network address-க்கு mask செய்து, unspecified preferred source-ஐ `None`-ஆக fold செய்யும்.

### `NetId`

Virtual network identifier, packet-உடன் `PktMeta`-க்குள் செல்லும்; payload-ஐ மீண்டும் parse செய்யாமல் network-களை வேறுபடுத்தும் splitter-க்கு உதவும்.

### `TunError`

Contract unified error. Backend OS failures-ஐ `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` போன்ற semantic variants-ஆக map செய்யும்; classify செய்ய முடியாத errors `Io`-ஆக இருக்கும்.

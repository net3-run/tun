# itun_trait

IPv6 တစ်သျှူး virtual NIC data plane နှင့် control plane စာချုပ် layer။

Platform backend、packet processing engine နှင့် upper virtual network တိုင်းက ဒီနေရာမှာ define လိုက်တဲ့ type နှင့် trait တွေပဲ depend လုပ်ကြတယ်၊ ဒါကြောင့် layer တိုင်းကို implementation လုပ်ရတာ တစ်ခါတည်းပဲ၊ bottom layer က Linux TUN、macOS `utun`、Wintun သို့မဟုတ် in-memory emulated device ဖြစ်တာကို သိစရာမလိုဘူး။

ဒီ crate က device、buffer သို့မဟုတ် runtime တွေကို hold မလုပ်၊ virtual network က peer ကို address လုပ်ပုံကိုပါ specify မလုပ်။

Async method အားလုံးက bare `impl Future` ပဲ return လုပ်၊ explicit `use<..>` capture list နဲ့၊ `dyn`、boxed future သို့မဟုတ် `Send` constraint မရှိ：runtime က thread exclusive core နဲ့ run လုပ်လို့၊ future က `!Send` borrow တွေကို တစ်ခဲရမိ hold လုပ်နိုင်တယ်။

## အဓိ လုပ်နိုင်စွမ်း

### Zero-copy packet နှင့် batch

`TunPkt` က payload ရဲ့ရှေ့နောက်မှာ writable space တစ်ခုစီ reserve ထားတယ်：encapsulation header、AEAD nonce နှင့် authentication tag တွေကို in-place ရှိတဲ့နေရာမှာပဲ read/write လုပ်တယ်၊ payload byte တွေကို move မလုပ်ဘူး။

`TunBatch` က arrival order တနဲ့ packet တွေကို carry လုပ်ပြီး，underlying vector ကို reuse လုပ်တယ်；send path က `alloc_one` ကို directly call လုပ်ပြီး batch သက်ဆိုင်တဲ့ pool မှာ allocate လုပ်တယ်，pool ကိုယ်တိုင်နဲ့ မထိတွေ့ဘူး။

### Async queue

`TunQueue` က batch send/receive လုပ်ပေးတယ်。Receive က caller က pass လုပ်ပေးထားတဲ့ batch မှာ append လုပ်ပြီး current ပေါ့မလာတဲ့ quantity ကို return လုပ်တယ်၊ `Ok(0)` က packet မရှိသေးလို့ ဆိုတာ；receive future ကို cancel လုပ်ရင် batch က မူလအတိုင်း ထားပေးရမယ်၊ runtime က shutdown signal နဲ့ race လုပ်လို့။

Send က device က actually consume လုပ်ခဲ့တဲ့ leading entries ဖြစ်တဲ့ count ကို return လုပ်တယ်၊ ကျန်တဲ့ entries က next round မှာ ထားတယ်。Backend က same-flow packet တွေကို merge လုပ်နိုင်လို့၊ count က pass လုပ်ထားတဲ့ packet count ထက် မျှောင့်တတ်တယ်。Send fail လိုက်ရင် partial consume ဖြစ်သွားနိုင်တယ်，caller က batch တစ်ခုလုံးကို drop လုပ်နိုင်တယ်၊ retry မလုပ်ရဘူး，duplicate publish ဖြစ်သွားတာကို ကာကွယ်ဖို့။

### Control plane

`TunCtl` သည် device core ပေါ်ရှိ synchronous handle ဖြစ်ပြီး၊ `CtlSink` သည် မည်သည့် core မှမဆို hold လုပ်နိုင်သော asynchronous submission port ဖြစ်ပြီး၊ `CtlCmd` သည် ၎င်းနှစ်ခုလုံးအတွက် ပုံမှန်အသုံးပြုသော command set ဖြစ်သည် — address ထပ်မံ/ဖယ်ရှား၊ route ထပ်မံ/ဖယ်ရှား၊ table အားလုံး sync၊ MTU adjust။

- Address တစ်ခုမှာ prefix တစ်မျိုးပဲ retain လုပ်တယ်；delete က address identity နဲ့ apply လုပ်တယ်၊ entry က မရှိသေးရင် success ဖြစ်တယ်။
- Managed destination prefix တစ်ခုမှာ route တစ်ခုပဲ retain လုပ်တယ်；delete က identity နဲ့ apply လုပ်တယ်၊ မရှိသေးရင် success ဖြစ်တယ်။
- System က itself ထားခဲ့တဲ့ rows က snapshot-derived deletion နဲ့ ပါမသွားဘူး；normal add/delete က system rows ကို rewrite မလုပ်ဘူး။
- `sync_addr_li` နှင့် `sync_route_li` က whole-machine reconciliation：address သို့မဟုတ် destination prefix နဲ့ compare လုပ်ပြီး၊ diff သာ dispatch လုပ်တယ်။Same address က duplicate လိုက်ရင် last spelling က win လုပ်တယ်；prefix ပြောင်းတာက delete တစ်ခါနဲ့ add တစ်ခါ ဖြစ်တယ်။
- Route compare က နှစ်ဘက်လုံးက `norm_route` နဲ့ pass လုပ်တယ်။Default implementation က destination prefix ကို network address မှာ mask လုပ်ပြီး၊ unspecified preferred source ကို `None` သို့ fold လုပ်တယ်；Linux က metric `0` ကို kernel default priority `1024` သို့ fold လုပ်တယ်၊ ဒါကြောင့် Linux မှာ `metric: 0` ဆိုတာ default priority ပဲဖြစ်တယ်၊ wildcard မဟုတ်ဘူး။Implementation က idempotent ဖြစ်ရမယ်၊ နဲ့ `add_route`、`del_route`、`route_li` တွေက same form ကိုသုံးရမယ်။

### ကွန်ရိုင်း ပလိန်း ဆနက်ရှပ်

`CtlCache` က device တစ်ခုမှာ install လုပ်ထားတဲ့ address နှင့် route တွေကို store လုပ်ထားတယ်၊ ဒါကြောင့် `TunCtl::addr_li` နှင့် `TunCtl::route_li` တွေက kernel ကို ခါတိုင်း ပြန်ဖတ်စရာမလိုတယ်။

I က snapshot နှင့် identity rule တွေကိုသာ maintain လုပ်တယ်၊ system calls、errno idempotency နှင့် platform-specific normalization forms က backend မှာထားတယ်：

- Address တစ်ခုမှာ prefix တစ်မျိုးပဲ retain လုပ်တယ်；delete က address identity နဲ့ apply လုပ်တယ်၊ ဒီ address သက်ဆိုင်တဲ့ prefix forms အားလုံးကို clear လုပ်တယ်။
- Default က destination prefix တစ်ခုမှာ route တစ်ခုပဲ retain လုပ်တယ်；Linux က managed routes ကို destination prefix နဲ့ metric နဲ့ differentiate လုပ်တယ်၊ macOS、Windows နှင့် emulated devices က destination prefix နဲ့ dedup လုပ်တယ်။
- Kernel full-table override လုပ်ရင် exact duplicate items တွေကိုသာ remove လုပ်တယ်၊ ဒါကြောင့် kernel မှာ same destinationနဲ့ multiple metric ရှိတဲ့ routes တွေက backend က old rows တွေကို delete လုပ်မချင်းအထိ visible ဖြစ်နေဆဲဖြစ်တယ်။
- Address delete လုပ်ပြီးရင်၊ ဒီ address ကို pin လုပ်ထားတဲ့ routes တွေက preferred source ကိုသာ clear လုပ်တယ်၊ row ကိုယ်တိုင်က retain လုပ်တယ်။

### ဗီကျူးအယ် ကွန်ရက် လော့ဖိုင်ဗတ်

`Vnet` က attach、receive、send polling နှင့် detach ဆိုတဲ့ stage ဉါးခုကို specify လုပ်တယ်။Control handle က per-call pass လုပ်တာဖြစ်ပြီး network မှာ store မလုပ်ဘူး၊ ဒါကြောင့် network က device lifetime ထက်ရှည်တဲ့ handle ကို hold မလုပ်နိုင်ဘူး။

`VnetSpec` က declare လုပ်ထားတဲ့ header reserve、tail reserve နှင့် MTU တွေက `TunCfg` နဲ့ configure လုပ်ထားတဲ့ values ထက် မကြီးသင့်ဘူး。Receive buffer geometry က device က decide လုပ်တယ်；`run_pinned` က device ကို မဖွင့်ခင် wider declarations တွေကို reject လုပ်တယ်၊ `serve_local` က `TunCfg` ရှိမလို့ compare လုပ်ဖို့မရဘူး၊ caller က responsible ဖြစ်တယ်။

### Packet descriptor နှင့် address type

`PktMeta` က 16 byte မကျော်ဘဲ fixed ဖြစ်တယ်၊ flow hash、`NetId`、GSO segment size、checksum position နှင့် state တွေကို carry လုပ်တယ်။GSO packet တွေက state ၃မျိုးရှိတယ်：no offload with complete checksum、no offload but checksum pending、with segmentation offload；offload ရှိတဲ့အခါ checksum slot က offload type နဲ့ derive လုပ်တယ်၊ `needs_csum` က authoritative မဖြစ်တော့ဘူး။

`Ipv6Cidr` က construction ပါဝင်တဲ့ host bits တွေကို retain လုပ်တယ်၊ address declaration က kernel သို့ as-is ပို့ရမလို့；`network` နှင့် `Ipv6Route::masked` တို့ပဲ masked network ကို identity ဘို့သုံးတယ်။`is_claimable` က address ကိုသာ check လုပ်တယ်၊ link-local、multicast、loopback နှင့် unspecified addresses တွေကို reject လုပ်တယ်；prefix length က caller က judge လုပ်ရတယ်၊ backend က ဒီ declarations တွေအတွက် unified `NotSupported` ပြန်လုပ်တယ်။

`Ipv6Route` ရဲ့ `pref_src` က Linux、macOS မှာ effective ဖြစ်တယ်၊ Windows ရဲ့ forwarding entries မှာ ဒီ field မရှိဘူး၊ cache diff မှာသာ ပါဝင်တယ်；`metric` က Linux、Windows မှာ effective ဖြစ်တယ်၊ macOS route messages မှာ ဒီ field မရှိဘူး၊ cache diff မှာသာ ပါဝင်တယ်။

`TunCfg` ရဲ့ default values တွေက single-queue IPv6 NIC ကို immediately open လုပ်နိုင်တဲ့အထိ ready ဖြစ်တယ်：MTU 1500、header reserve 128 byte、tail reserve 32 byte、link-local နှင့် multicast noise ကို filter လုပ်၊ `vnet_hdr` ကို enable လုပ်ထားတယ်။Name က 15 byte ထဲနဲ့ alphabetic、numeric、`_`、`-`、`.` ဘယ်တွေပဲဖြစ်ဖြစ်၊ period သို့မဟုတ် space နဲ့ end မဖြစ်သင့်ဘူး။

## Minimal implementation

Receive batch ကို clear လုပ်တဲ့ network တစ်ခုကို implement လုပ်ပြီး၊ attach ပါဝင်တဲ့အခါ address တစ်ခုကို declare လုပ်မယ်：

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Attach ပါဝင်တဲ့အခါ virtual IPv6 address ကို write လုပ်တယ်；fail လိုက်ရင် current run ကို terminate လုပ်တယ်။
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batch က reuse လုပ်လို့၊ network က packet တွေကို retain လုပ်ချင်ရင် itself ကိုယ်တိုင် copy လုပ်ရမယ်။
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Pending packet မရှိရင် 0 ပြန်လုပ်တယ်၊ send path က next device event မှာ polling ပြန်လုပ်မယ်။
    Ok(0)
  }
}
```

## Interface

### `Vnet`

Network lifecycle ရဲ့ sole entry point။`on_attach` နှင့် `on_detach` တွေက default success ဖြစ်တယ်；`on_tun_rx` နှင့် `poll_tun_tx` တွေကို implement လုပ်ရမယ်。Runtime က receive နှင့် `poll_tun_tx` ကို concurrent polling လုပ်တယ်၊ receive ပိုအရင် complete လိုက်ရင် send future ကို drop လုပ်တယ်၊ ဒါကြောင့် network က batch မှာ packet တွေကို advance ပြန် pass လုပ်နိုင်တယ်၊ batch ထဲမှာ already ပါဝင်တဲ့ packet တိုင်းကို individual send လုပ်နိုင်ရမယ်။

### `VnetSpec`

Network ကိုလိုအပ်တဲ့ header reserve、tail reserve နှင့် max packet length ကို declare လုပ်တယ်。Default values တွေက `TunCfg` နဲ့ same ဖြစ်တယ်။

### `TunQueue`

Device queue။`recv_batch` က packet waiting stage မှာပဲ cancel လုပ်နိုင်တယ်；`send_batch` က cancellation safe မဟုတ်ဘူး၊ device teardown အခါမှာသာ drop လုပ်တယ်။

### `TunCtl`

Synchronous control handle။`apply_cmd` က `CtlCmd` ကို specific methods သို့ dispatch လုပ်တယ်；`sync_addr_li` နှင့် `sync_route_li` တွေက minimal diff reconciliation ကို provide လုပ်တယ်；`norm_route` က device က route တွေကို store လုပ်တဲ့ form ကို define လုပ်တယ်။

### `CtlSink`

Async control submission port။`submit` က command တစ်ခုကို submit လုပ်ပြီး device apply လုပ်ပြီးမှ complete ဖြစ်တယ်；ကျန်တဲ့ methods တွေက `TunCtl` ရဲ့ same-name operations တွေကို shortcut wrap လုပ်ထားတာ။Full-table sync ကလည်း whole device reconciliation ဖြစ်တယ်၊ multiple networks က device တစ်ခုကို share လုပ်ရင် per-entry add/delete လုပ်ရမယ်။

### `CtlCache`

Backend shared address နှင့် route snapshot။`addr_li` / `route_li` တွေက sorted deduplicated read-only lists ပြန်လုပ်တယ်；`replace_addr_li` / `replace_route_li` တွေက kernel full-tableနဲ့ override လုပ်တယ်；`record_addr` / `forget_addr` တွေက address identity နဲ့ prefix တစ်ခုကို maintain လုပ်တယ်၊ `addr` က ဒီ address ရဲ့ first form ကို take လုပ်တယ်၊ `contains_addr` က exact form ရှိမရှိ check လုပ်တယ်；`record_route` / `forget_route` တွေက destination prefix နဲ့ route တစ်ခုကို maintain လုပ်တယ်၊ `record_route_at` / `forget_route_at` တွေက Linux ဟာ destination prefix နဲ့ metric နဲ့ maintain လုပ်ဖို့အတွက်；`route_other_metric` က same destinationနဲ့ different metric ရှိတဲ့ old rows တွေကို find လုပ်တယ်；`clear_pref_src` က address delete လုပ်ပြီးရင် pinned routes ရဲ့ preferred source ကို clear လုပ်တယ်။System calls နှင့် errno handling က ဒီ type ထဲမှာ မပါဝင်ဘူး။

### `CtlCmd`

ကွန်ရိုင်း အမိန့် enum: `SetMtu`၊ `AddAddr`၊ `DelAddr`၊ `SyncAddrList`၊ `AddRoute`၊ `DelRoute`၊ `SyncRouteList`။

### `TunPkt`

Single packet header/tail in-place edit interface။Each operation က either success ဖြစ်မလို့မဟုတ်ရင် packet ကို unchanged ထားတယ်：reserve မလုံလောက်ရင် `false` သို့မဟုတ် `None` ပြန်လုပ်တယ်၊ payload ကို truncate မလုပ်ဘူး။

### `TunBatch`

Ordered batch container：`push`、`pop`、`slice`、`slice_mut`、`drop_front`、`clear`、`alloc_one`။`drop_front` က device က already received ဖြစ်တဲ့ leading packets တွေကို remove လုပ်ဖို့အတွက်။

### `TunCfg`

Device configuration။`validate` က open လုပ်ခင် min MTU、queue count zero မဟုတ်တာ နှင့် interface name validity ကို check လုပ်တယ်；platform က ဒီ type က accept လုပ်ထားတဲ့ values တွေကို reject လုပ်နိုင်တယ်၊ specific backend ကို report လုပ်ရမယ်။

### `Ipv6Cidr`

Address နဲ့ prefix length။`FromStr` support လုပ်တယ်：bare address က `/128` ဘို့ parse လုပ်တယ်၊ `addr/prefix` က corresponding prefix ဘို့ parse လုပ်တယ်；prefix က 128 ကျော်ရင် `InvalidCidr` ပြန်လုပ်တယ်။`is_claimable` က address က claim လုပ်နိုင်မလား ဆိုတာကို judge လုပ်တယ်။

### `Ipv6Route`

Destination prefix、preferred source နှင့် metric။`masked` က destination ကို network address မှာ mask လုပ်ပြီး၊ unspecified preferred source ကို `None` သို့ fold လုပ်တယ်။

### `NetId`

Virtual network identifier၊ packet ကို `PktMeta` ထဲ pass လုပ်တယ်၊ demultiplexer က payload ကို ပြန် parse မလုပ်ဘဲ network တွေကို distinguish လုပ်ဖို့။

### `TunError`

Contract unified error။Backend က OS failures တွေကို `PermissionDenied`、`AlreadyExists`、`NotFound`、`NotSupported`、`Closed` စတဲ့ semantic variants မှာ map လုပ်တယ်；categorize မလို့ရတဲ့ errors တွေက `Io` အဖြစ် retain လုပ်တယ်။

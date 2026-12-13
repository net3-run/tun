# itun_mux

များစွာသော မူပိုင် virtual network များကို TUN device တစ်ခုတည်းကို share လုပ်ရန် ခွင့်ပြုသည်။

Control plane သည် network တစ်ခုစီ၏ addresses နှင့် route prefixes များ overlap မရှိကြောင်း ဦးစွာ verify လုပ်ပြီး၊ ပြောင်းလဲမှုတစ်ခုစားကို minimal delta အဖြစ် compress လုပ်သည်။ Data plane သည် destination address longest prefix matching ဖြင့် traffic များကို steer လုပ်ပြီး၊ bounded flow cache ကိုအသုံးပြု၍ validated flow များကို network သက်ဆိုင်ရာတွင် pin ချသည်။

တစ်ခုတည်းသော host အပေါ် overlay network များကို run လုပ်ပြီး၊ traffic အားလုံးကို virtual NIC တစ်ခုတည်းနှင့် core-bound I/O loop တစ်ခုတည်းကို share လုပ်လိုသည့် scenarios များတွင် သင့်တော်သည်။

## Performance Benchmark

${ ./bench.md }

## Core Capabilities

### Exclusive Claims

`MuxClaim` သည် network တစ်ခုအတွက် claim လုပ်လိုသော local addresses, routes နှင့် MTU များကို ဖော်ပြသည်။ ဘက်နှစ်ဘက်စလုံးကို set အနေဖြင့် handle လုပ်သည်။ sort လုပ်ပြီး dedup ပြီးမှ compare လုပ်သည်၊ caller ကပေးထားသော order သည် delta မှာ effect မရှိပါ။

တစ်ခုတည်းသော claim အတွင်း address တစ်ခုတည်းအတွက် အကျယ်ဆုံး prefix တစ်ခုသာ retain လုပ်ပြီး၊ destination prefix တစ်ခုတည်းအတွက် အနိမ့်ဆုံး metric တစ်ခုသာ retain လုပ်သည်။ ဤသည် kernel က eventually retain လုပ်မည့် entries နှင့် ကိုက်ညီသည်။

`ClaimTable::upsert` သည် validation အားလုံးကို ဦးစွာလုပ်ပြီးမှ တစ်ကြိမ်တည်း atomically commit လုပ်သည် -

- Address သည် claimable ဖြစ်ရမည်။ link-local, multicast, loopback နှင့် unspecified addresses အတွက် `NotSupported` ကို return လုပ်သည်။
- Route ၏ preferred source သည် ဤ network ၏ address ဖြစ်ရမည်၊ အမှားဆိုရင် `Conflict` ကို return လုပ်သည်။ Address ပျောက်သွားသောအခါ kernel သည် route ၏ preferred source ကို release လုပ်မည်ဖြစ်သည်။ အခြား network က ထို address ကို remove လုပ်လိုက်လျှင် ဤ claim သည် device ထက် permanently ahead ဖြစ်သွားမည်ဖြစ်ပြီး၊ subsequent delta မည်သို့မျှ repair လုပ်၍မရပါ။
- အသစ် claim သည် အခြား network များ၏ addresses, route prefixes နင့် overlap မရှိရပါ။ အမှားဆိုရင် `Conflict` ကို return လုပ်သည်။ ငြင်းပယ်ခံရသော claim သည် partially apply မဖြစ်ပါ။

Address ၏ prefix ပြောင်းလဲလျှင် ၎င်းကို pin ထားသော routes များကို rewrite လုပ်ပြီး၊ address ပြန်တပ်သည့်အခါ preferred source ကို recover လုပ်သည်။ Address ကို permanently remove လုပ်သောအခါ၊ ဤ network ၏ ၎င်းကို pin ထားသော routes များ၏ preferred source များကို clear လုပ်သည်။

### အနည်းဆုံးတိုးချဲ့မှုနှင့် မအောင်မြင်ပါက ပြင်ဆင်ခြင်း

`MuxDelta` သည် တကယ်ပြောင်းလဲသော entries များကိုသာ carry လုပ်သည်။ addresses/ routes များ add/remove၊ အသစ်သော minimum MTU၊ သို့မဟုတ် "MTU claim လုပ်ခဲ့သော နောက်ဆုံး network က ထွက်သွားပြီ" ဆိုသည့် flag။

`ClaimTable::sync_ctl` သည် delta ကို synchronous device handle တွင် replay လုပ်သည်။ ဖုန်း ၃ သည် device open လုပ်ချိန်က MTU ဖြစ်သည်။ MTU claim လုပ်ခဲ့သော နောက်ဆုံး network က ထွက်သွားသောအခါ ၎င်းကို restore လုပ်ရန် အသုံးပြုသည်။

- Replay ခလက်သွားခင် delta သည် လက်ရှိ table နှင့် ကိုက်ညီနေဆဲဖြစ်ကြောင်း (shared MTU ပါဝင်) verify လုပ်သည်။ ဤကြားက အသစ် claim များက delta များ ထပ်ပေါ်လာခဲ့လျှင်၊ သဟယ် delta သည် `Superseded` ကို return လုပ်ပြီး device ကို သဟယ် state များသို့ push မလုပ်ပါ။
- Addresses နှင့် routes များကို ဦးစွာ apply လုပ်ပြီး၊ MTU ကိုနောက်ဆုံးသို့ ဖြစ်ပါ၊ device က MTU တစ်ခုကို reject လုပ်သောအခါ အဲသိမ္မတော့... အဲသိမ္မတော့... Let me just write: addresses နှင့် routes များကို ဦးစွာ apply လုပ်ပြီး၊ MTU ကိုနောက်ဆုံးသို့ ဖြစ်ပါ၊ device က MTU တစ်ခုကို reject လုပ်သောအခါ အဲသိမ္မတော့...
- Delete များသည် add များက အရှေ့တွင် ဖြစ်ပြီး၊ address များသည် transiently နှစ်ကြိမ် ပေါ်မလာပါ။ Device က မှတ်သားထားပြီးသော entries များကို skip လုပ်သည်၊ ထို့ကြောင့် တစ်ခုတည်းသော delta ကို replay လုပ်ခြင်းသည် idempotent ဖြစ်သည်။
- Address ကို delete လုပ်သောအခါ pinned routes များ၏ preferred source များကို clear လုပ်သည်၊ ထို့ကြောင့် routes snapshot ကို address phase ပြီးမှ read လုပ်ပြီး၊ subsequent adds များက ထို rows များကို rewrite လုပ်နိုင်သည်။

အဆင့်မည်သို့မျှ failure ဖြစ်လျှင် table ကို pending-repair အဖြစ် mark လုပ်သည်။ နောက်တစ်ကြိမ် claim ပြောင်းလဲသောအခါ current entries အားလုံးကို re-report လုပ်ပြီး၊ failed delta တွင် မပြီးဆုံးသော deletes များကို ချိတ်ထည့်သည်။ အမှားဆိုလျှင် detached network များ၏ addresses သို့မဟုတ် routes များသည် device ပေါ်တွင် permanently ကျန်ရှိနေမည်။

`ClaimTable::submit` သည် async `CtlSink` ကိုတစ်ဆင့် တင်ပေးပြီး freshness စစ်ဆေးမှုနှင့် မအောင်မြင်မှု မှတ်တမ်းတင်မှု တစ်ခုတည်းကို ပြန်အသုံးပြုသည်။ `MuxDelta::submit` သည် table မရှိသည့်အခါ အခြေခံ တင်ပေးမှု entry point ဖြစ်သည်။ ၎င်းသည် device snapshot များကို နှိုင်းယှဉ်၍မရသကဲ့သို့ တိုးချဲ့မှုသည် လက်ရှိအခြေအနေနှင့် ကိုက်ညီနေသေးလားဟုလည်း စစ်ဆေး၍မရသဖြင့် `ClaimTable` ကိုရယူ၍မရသည့်နေရာများတွင်သာ အသုံးပြုနိုင်သည်။

### Lock-free Steering

`MuxRouter` သည် prefix length အရ hash buckets တည်ဆောက်ပြီး၊ အရှည်ဆုံး prefix ကနေ အတိုဆုံးသို့ query လုပ်သည်။ တစ်ခုတည်းသော flow ၏ source address က destination prefix ထဲမပါလျှင်၊ matching network တွင်ပါဝင်ရမည်။

TX/RX paths နှစ်ခုလုံး lock မယူ၊ atomic variables မကြည့်၊ per-packet heap allocation မလုပ်၊ intermediate staging batches မသွား -

- `dispatch_rx` သည် destination address အရ network တွက်ချက်၊ source address ownership ကို validate လုပ်၊ `PktMeta::net_id` ကို write လုပ်ပြီး၊ မူလ sequence အတိုင်း callback သို့ hand off လုပ်သည်။
- `collect_tx` သည် destination address က sending network တွင်ပါဝင်ကြောင်းသာ verify လုပ်သည်။ Virtual network များသည် device handle ကို hold လုပ်ထားသော same-process code ဖြစ်ပြီး၊ source address spoofing သည် ဤ layer ကယ်လုံ၍မရသော boundary ဖြစ်သည်။ destination တစ်ခုတည်းကို check လုပ်ခြင်းက network များအတွက် link-local source address များကို legitimately အသုံးပြုခွင့်ပြုသည်။

`FlowCache` သည် `itun_pkt::FlowKey` ၏ address pair များကို key အဖြစ်အသုံးပြုပြီး၊ `addr_hash` ဖြင့် set များကိုရွေးချယ်ကာ 4-way set-associative layout ကို အသုံးပြုသည်။ Fixed limit သည် `FLOW_CACHE_LIMIT` (4096 entries) ဖြစ်ပြီး၊ entries များသည် `FLOW_TTL_SEC` (180 စက္ကန့်) ပတ်သွားလျှင် expire လုပ်သည်။ Types များကို `itun_pkt` တွင် define လုပ်ထားပြီး၊ `itun_mux` သည် same-name type များကို export မပြန်တော့ပါ။ Full table clear သည် generation counter မှတဆင့် constant time တွင် ပြီးဆုံးပြီး၊ heap မထိပါ။

Prefix lists မပြောင်းလဲသော hot updates (ဥပမာ MTU များ adjust လုပ်ခြင်းသာ) အတွက် flow cache များကို retain လုပ်သည်။ Prefix များ ပြောင်းလဲသောအခါ cache များကို clear လုပ်သည်၊ cache ထဲရှိ network များသည် ၎င်းတို့ကို pin ထားသော destination addresses များကို ပိုတော့မူည်မဟုတ်နိုင်သောကြောင့် ဖြစ်သည်။

### Facade

`Mux` သည် `ClaimTable` နှင့် `MuxRouter` များကို တစ်ချိန်တည်းတွင် hold လုပ်သည်။ Claim ပြောင်းလဲမှုတစ်ခုစီက control table, route prefixes နှင့် deltas များကို တစ်ချိန်တည်း update လုပ်ပြီး၊ table သာ update လုပ်၍ routes များကို မျှော်မိခြင်းကြောင့် traffic များသည် detached network များသို့ ဆက်မောင်းတတ်ခြင်းကို ကာကွယ်သည်။

အရာဝတ္ထု နှစ်ခုစလုံးကို independently သုံးနိုင်ရန် ခံတွင်းပေးထားသည်။ Control plane နှင့် data plane များကို cores မတူများပေါ်တွင် drive လုပ်လိုလျှင် `ClaimTable` နှင့် `MuxRouter` များကို directly compose လုပ်ရုံသာ ဖြစ်သည်။

## Usage

အောက်ပါ workflow သည် `examples/claim_router.rs` နှင့် ကိုက်ညီသည် - overlap မရှိသော prefixes နှစ်ခုကို claim လုပ်၊ conflict ဖြစ်သော claims များကို reject ခံရကြောင်း verify လုပ်၊ ပြီးမှ packets များကို destination prefix အရ network သက်ဆိုင်ရာသို့ hand off လုပ်သည်။

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// IPv6/UDP packet တစ်ခုကို construct လုပ်သည်။ Steering သည် addresses များကိုသာ read လုပ်ပြီး၊ transport layer checksum များကို verify မလုပ်ပါ။
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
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

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} လိပ်စာ +{} လမ်းကြောင်း；net_b +{} လိပ်စာ +{} လမ်းကြောင်း；အာဏာသက်ရောက်သည့် MTU={:?}"
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // address သို့မဟုတ် route တစ်ခုတည်းသည် network တစ်ခုတည်းသာ ပါဝင်နိုင်ပြီး၊ overlapping claims များကို apply လုပ်မီမှာပင် reject လုပ်လိုက်သည်။
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routing to {net:?}, payload {} bytes", pkt.payload().len());
  });
  Ok(())
}
```

Delta ကို device သို့ apply လုပ်သောအခါ synchronous handle ကို အသုံးပြုသည် -

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // ဖုန်း ၃ သည် device open လုပ်ချိန်က MTU ဖြစ်ပြီး၊ MTU claim နောက်ဆုံးသော network က ထွက်သွားသောအခါ ၎င်းကို restore လုပ်ရန် အသုံးပြုသည်။
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## API

### `ClaimTable::upsert`

Network တစ်ခု၏ complete claim ကို replace လုပ်ပြီး minimal delta ကို return လုပ်သည်။ Validation မပြန်တက်လျှင် table နှင့် device နှစ်ခုစလုံး မပြောင်းလဲပါ။

### `ClaimTable::add_addr` / `del_addr`

Existing claim အပေါ် address တစ်ခု add/remove လုပ်ပြီး delta ကို return လုပ်သည်။ Address သည် claim ထဲတွင် သက်တက်ရှိပြီးသားဖြစ်သို့မဟုတ် မရှိတော့သောအခါ empty delta ကို return လုပ်ပြီး၊ system call မဖြစ်ပါ။

### `ClaimTable::add_route` / `del_route`

Existing claim အပေါ် route တစ်ခု add/remove လုပ်ပြီး delta ကို return လုပ်သည်။ Routes များကို ဦးစွာ network address အရ normalize လုပ်ပြီးမှ compare လုပ်သည်။

### `ClaimTable::remove`

Network တစ်ခုကို detach လုပ်ပြီး ၎င်းက release လုပ်သော addresses နှင့် routes အားလုံးကို return လုပ်သည်။

### `ClaimTable::claim` / `effective_mtu`

Network သက်ဆိုင်ရာ၏ current claim ကို read လုပ်ပြီး၊ mounted network များအားလုံး၏ claims များအနက် minimum MTU ကို ထုတ်ယူသည်။

### `ClaimTable::sync_ctl`

Delta ကို `TunCtl` တွင် replay လုပ်သည်။ ဦးစွာ freshness ကို check လုပ်ပြီး၊ failure ဖြစ်လျှင် pending-repair state ကို record လုပ်သည်။ MTU ကိုနောက်ဆုံးသို့ ဖြစ်ပါ။

### `ClaimTable::submit`

Delta ကို `CtlSink` ကိုယ်စား၍ asynchronously submit လုပ်ပြီး， validation နှင့် failure accounting သည် `sync_ctl` နှင့် ကိုက်ညီသည်။

### `MuxDelta::is_empty`

Delta တွင် device operations မည်သို့မျှ မပါဝင်ကြောင်း determine လုပ်သည်။

### `MuxDelta::submit`

`ClaimTable` မရှိသည့်အခါ delta ကို directly submit လုပ်သည် - ဦးစွာ delete၊ ပြီးမှ add၊ နောက်ဆုံး MTU။ Freshness ကို verify မလုပ်နိုင်ပြီး， repeated submissions များသည် device operations ၏ idempotency အပေါ်တွင်သာ rely လုပ်ကာ converge လုပ်သည်။

### `MuxRouter::upsert`

Network တစ်ခု၏ owned destination prefixes များကို install သို့မဟုတ် replace လုပ်သည်။ Prefix lists များကို normalize လုပ်ပြီးမှ compare လုပ်သည်။ Lists များ ပြောင်းလဲသောအခါသာ buckets များကို rebuild လုပ်ပြီး flow cache ကို clear လုပ်သည်။

### `MuxRouter::remove`

Network ကို detach လုပ်ပြီး pinned flows များကို clear လုပ်သည်။

### `MuxRouter::dispatch_rx`

Destination address အရ longest prefix matching လုပ်ပြီး， source address ownership ကို validate လုပ်၊ `net_id` ကို write လုပ်ပြီး callback သို့ hand off လုပ်သည်။ Match မဖြစ်သော သို့မဟုတ် source က ထို network တွင်မပါသော packets များကို drop လုပ်သည်။

### `MuxRouter::collect_tx`

Destination address က `net` တွင်ပါဝင်သော packets များကို NIC output batch များထဲ merge လုပ်ပြီး， `net_id` ကို write လုပ်သည်။ အခြား packets များကို drop လုပ်သည်။

### `MuxRouter::flow_len`

လက်ရှိ pinned flows အရေအတွက်ကို return လုပ်ပြီး， cache churn ကို observe လုပ်ရန်အတွက် အသုံးပြုသည်။

### `FlowCache::get` / `insert`

Public cache query နှင့် write API များ， key types များသည် `itun_pkt` ကိုယ်စား -

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // address pair များသာပါဝင်သော key။ အခြား fields များသည် `itun_pkt` ၏ internal implementation ဖြစ်သည်။
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` သည် timestamps များကို refresh မလုပ်ပါ၊ `insert` သည် set သည် full ဖြစ်သောအခါ expired item များသို့မဟုတ် oldest item များကို overwrite လုပ်သည်။

### `Mux`

`new`, `upsert`, `remove`, `router_mut`။ `upsert` သည် claim table နှင့် route prefixes များကို တစ်ချိန်တည်း update လုပ်သည်။ Rejected ဖြစ်လျှင် အပိုင်းနှစ်ခုစလုံး မ

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait)：addresses、routes、`TunCtl`、`CtlSink` နှင့် `NetId`။
- [itun_pkt](https://crates.io/crates/itun_pkt)：IPv6 parsing、packet batches နှင့် flow cache key `FlowKey`။
- [ihash](https://crates.io/crates/ihash)：prefix tables နှင့် flow cache hashing။
- [coarsetime](https://crates.io/crates/coarsetime)：flow cache အတွက် coarse-grained clock။

## စွမ်းဆောင်ရည်စမ်းသပ်မှု အသေးစိတ်အချက်အလက်

${ ./bench/detail.md }

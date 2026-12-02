# itun_mux

ብዙ ገለባጭ ልዩ ልዩ ቨርትዋል አውዳት በአንድ TUN መሣሪያ ላይ እንዲጋሩ ማድረግ።

ማቆጣጠሪያ ወገን በመጀመሪያ እያንዳንዱ አውቶች አድራሻዎችና መንገድ ሜዳዎች ሳይጋሩ መገልገል፣ ከዚያም እያንዳንዱን ለውጥ ወደ ደቀቅብ ለውጥ ማስቀመጥ፤ መረጃ ወገን በግቤት አድራሻ ረጅም ሜዳ ጥገና ይከፋፍላል፣ እና ገደል-ላኪ ፍሰት ማከማቻ በተረጋገጠ ዝውውሮችን ወደ ተመጣጣኝ አውቶቻቸው ለማጣበቅ ይጠቀማል።

በአንድ አስገናዝኝ ላይ ብዙ ኦቨርሌይ አውዳትን ማቆየትና ሁሉንም ዝውውር በአንድ ቨርትዋል ኛቪክ ካርድና በአንድ ኮር-ተያዝቶ TX/RX ሉፕ ላይ እንዲጋሩ የሚፈልጉ ሁኔታዎች።

## የፍጥነት ፈተና

${ ./bench.md }

## ዋና አቅሞች

### በር-ቃታዊ ምልክቶች

`MuxClaim` አንድ አውቶች ለመያዝ ያፈላፈሉ ከባዶ አድራሻዎች፣ መንገዶችና MTUን ይገልጻል። ሁለቱም ማዕበላት እንደ ስብርት ይጠበቃሉ፡ ደረጃ፣ እርጥበት-ምድግና ከዚያነጻጸር፤ ተሣክኙ ያቀረበው ደረጃ ለውጥን አይጎዳም።

በአንድ ምልክት ውስጥ አንድ አድራሻ ብቸኛው ረጅም ሜዳ ተይዛለች፣ አንድ ግቤት ሜዳ ብቸኛው ዝቅተኛ ሜትሪክ ተይዛለች፤ ይህ ኒውክሌር በመጨረሻ ያያዘው ገጽታ ነው።

`ClaimTable::upsert` በመጀመሪያ ሁሉንም ማረጋገጫ ያደርጋል፣ ከዚያ በአንድ ጊዜ ያስቀምጣል፦

- አድራሻ ሊጠበቅ ይገባል፤ ሊንክ-ሎካል፣ ሙልቲካስት፣ ሉፕባክ፣ እና ያልተወሰነ አድራሻዎች `NotSupported` ይመልሳሉ።
- የመንገዱ የመጀመሪያ ምንጭ በዚህ አውቶች አድራሻዎች ውስጥ መሆን ይገባዋል፣ ካልሆነ `Conflict` ይመልሳል። አድራሻ ሲጠፋ ኒውክሌር የመንገዱን የመጀመሪያ ምንጭ ያስወግዳል፤ ሌላ አውቶች ግን ግልብ የሆነ አድራሻን ሲያስወግድ ይህ ምልክት ለዘላለም ከመሣሪያው ጋር ግጭት ይፈጥራል፣ ዋና ለውጥም ማስተካከል አይችልም።
- አዲስ ምልክት ከሌሎች አውዶች አድራሻዎችና መንገድ ሜዳዎች ጋር ጋጭ መሆን የለበትም፣ ካልሆነ `Conflict` ይመልሳል፤ የተውጣ ምልክት በጭንቅጥ በምን ይገባል።

አድራሻ ሜዳ ለውጥ ከአድራሻው ጋር የተያያዘ መንገዶችን ወዲያውኛ ገልባጭ ማድረግ፣ አድራሻው ሲቀመጥ የመጀመሪያ ምንጭ እንዲመለስ ያደርጋል፤ አድራሻ በግልብ ሲወገድ፣ በዚያ አውቶች የተያያዙ መንገዶች የመጀመሪያ ምንጭን ያጽዱታል።

### ደቀቅብ ለውጥና ግጣም ቅርጽ

`MuxDelta` ትክክለኛውን ለውጥ ያለቀረ ትእዛዞችን ብቻ ያሳጣል፡ አድራሻ መጨመር/ማስወገድ፣ መንገድ መጨመር/ማስወገድ፣ አዲስ አነስተኛ MTU፣ ወይም «የመጨረሻ MTU ምልክታጊ አውቶች ላለ» ምልክት።

`ClaimTable::sync_ctl` ለውጥን ወደ ተመጣጣኝ መሣሪያ ኤሌመንት ይመልሳል፤ ሦስተኛው ፓራሜተር መሣሪያው ሲከፈተ MTU ነው፡ የመጨረሻ MTU ምልክታጊ አውቶች ሲለይ ይህን ይጠቀማል።

- ከመመለስ በፊት ለውጥ ወደ አሁኑ ሰንጠረዥ ጠቅላልዎታል የሚሆን ይረጋገጣል፣ ክፍተኛ MTUን ያካትታል። በዚያ ጊዜ አዲስ ምልክቶች ሌላ ለውጥ ሲፈጥሩ፣ ጥቅል ለውጥ `Superseded` ይመልሳል፣ መሣሪያውን ወደ ጥቅል ኩነታት አይመልስም።
- አድራሻዎችና መንገዶች በመጀመሪያ ይቀመጣሉ፣ MTU በመጨረሻ ይላካል፤ መሣሪያው ግን አንድ MTUን ሲያስወግድ በተጨበጫ ለውጥ ውስጥ ያለውን አድራሻዎችና መንገዶች አያስቆምባቸውም።
- ማስወገድ ከመጨመር ገደማ፣ አድራሻ ለጊዜ ቁጥሩ ይታያል፤ መሣሪያው ቀድሞ ያስመዘገባቸው ትእዛዞች ይሳገዳሉ፣ ስለዚህ አንድ ለውጥን ማግናት ኃይል አይኖርም።
- አድራሻ ሲወገድ ለእርሱ የተያያዙ መንገዶች የመጀመሪያ ምንጭ ይጠፋል፣ ስለዚህ መንገድ ማዕከላት ከአድራሻ ምዕራፍ በኋላ ይነበባሉ፣ በኋላ ያለው መጨመር ዛሬን ሊጻፍ ይችላል።

ማንኛውም ደረጃ ግጣም ሰንጠረዥን ለቅርጽ ምልክት ያደርጋል። ቀጣዩ ምልክት ለውጥ ዛሬዎቹን ሁሉንም ትእዛዞች ወዲያውኛ ያሪጥታል፣ ግጣም ላይ ያልተጠናቀቁ ማስወገዶችንም ያክላል፤ ምንም ካልሆነ፣ የተወገደ አውቶች አድራሻዎች ወይም መንገዶች በመሣሪያው ላይ ለዘላለም ይቀራሉ።

`ClaimTable::submit` በናሙስ `CtlSink` ያቀርባል፣ ተመጣጣኝ ዘመን ማረጋገጫና ግጣም ቅርጽ ይጠቀማል። `MuxDelta::submit` ሰንጠረዥ ሳይሆን ቅጽን ውዒል ነው፡ መሣሪያ ማዕከላትን ማነጻጽር ወይም ለውጥ ዛሬ ሆነውን ማረጋገጥ አይችልም፤ `ClaimTable` ያልተገኘበት ቦታዎች ብቻ ያጠቃል።

### ያልተያዘ ውዳታ

`MuxRouter` በሜዳ ርዝማኜ ሃሺ ባኮችን ያቀውማል፣ ከረጅሙ ወደ አረፉ ሜዳ ይፈልጋል፤ በአንድ ፍሰት ውስጥ ምንጭ አድራሻ በግቤት ሜዳ ውስጥ ከሆነ፣ ጋጭ የተገኘው አውቶችም መሆን ይገባዋል።

TX ወይም RX መንገድ ማንኛውም ጊዜ ማዕጫ አያደሳ፣ አቶሚክ ተለዋዋጭ አይንካ፣ ፓኬት-በ-ፓኬት ሒፕ አሰልጋፍት አያደርግም፣ ሚዛናዊ ምድብ ባቶችንም አያልፍም፡

- `dispatch_rx` በግቤት አድራሻ አውቶችን ይምረጣል፣ ምንጭ አድራሻ ባለቲነት ይረግጣል፣ `PktMeta::net_id` ይጻፋል፣ ከዚያ በመጀመሪያ ደረጃ ወደ ቅድመ-መለስ ያስገባል።
- `collect_tx` ግቤት አድራሻ በሚላካው አውቶች መሆን ብቻ ይረግጣል። ቨርትዋል አውዶች መሣሪያ ኤሌመንት ያላቸው አንድ-ፕሮሰስ ኮድ ናቸው፤ ምንጭ አድራሻ ማጭበረሽታ ይህ ደረጃ መጠበቅ የሚችለው ወደፊት አይደለም፤ ግቤት ብቻ ማየት አውዶች በግሌብ ሊንክ-ሎካል ምንጭ አድራሻዎችን እንዲጠቀሙ ያስፈባል።

`FlowCache` `itun_pkt::FlowKey` የአድራሻ ጥንድን እንደ ቁልፍ ይጠቀማል፣ `addr_hash` በመጠቀም ቡድን ይምረጣል፣ 4-ምንጭ ጋራ-ተዋጽኦን በቋሚ ወሰን `FLOW_CACHE_LIMIT` (4096 ትእዛዞች) ይጠቀማል፣ ትእዛዞች በ `FLOW_TTL_SEC` (180 ሰከንዶች) ያልተጠቀሙ ጊዜ ይጠፋሉ። ዓይነቱ በ `itun_pkt` ተገልጿለች፣ `itun_mux` ተመጣጣኝ ስም ያለው ዓይነት አያስፈጽም። ሙሉ ሰንጠረዥ ጽዳት በጊዜ-ቁጥር በቋሚ ጊዜ ይጠናቀቃል፣ ሒፕን አይንካም።

ሜዳ ማዕበል ሳይለወጥ ሙቅ ማረጋገጥ (ለምሳሌ MTU ብቻ መምረቅ) የፍሰት ማከማቻን ይጠብቃል፤ ማንኛውም ሜዳ ለውጥ ማከማቻን ያጽዳል፣ ማከማቻ ውስጥ ያሉ አውዶች በተፈቅዘው ግቤት አድራሻ የሚያስገዱት አሁን ይሆን ሊችሉ ስለሚችሉ።

### ቅጽ

`Mux` `ClaimTable` እና `MuxRouter` ሁሉንም በአንድ ጊዜ ያገኛል። አንድ ምልክት ለውጥ ማቆጣጠሪያ ሰንጠረዥን፣ መንገድ ሜዳዎችንና ለውጥን በአንድ ጊዜ ያዘምናል፣ ሰንጠረዥን ብቻ ማዘመንና መንገድን ማስተዋስ ይከላል፣ ይህ ዝውውር ለተወገደ አውቶች እንዲቀጥል ሊያደርግ ይችላል።

ሁለቱንም ነገሮች በግሌብ መጠቀም ይቻላል፡ ከተለያዩ ኮሮች ማቆጣጠሪያና መረጃ ወገን ማነሳት የፈለጉ ጊዜ፣ `ClaimTable` እና `MuxRouter` በቀጥታ ያጠቃልኩታል።

## ጥቅም

የታችኛው ዘዴ ከ `examples/claim_router.rs` ጋር ይጣጣማል፡ ሁለት ሳይጋሩ ሜዳዎችን ማስፍራት፣ ግጭት ምልክት ተውጦውን ማረጋገጥ፣ ከዚያ ፓኬቶችን በግቤት ሜዳ ወደ ተመጣጣኝ አውቶች ማስገባት።

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// IPv6/UDP ፓኬት ማሰሪያ፤ ውዳታ አድራሻዎችን ብቻ ያነባል፣ ትራንስፖርት-ደረጃ ጽሮች አይረግጣም።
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
    "net_a +{} አድራሻዎች +{} መንገዶች፤ net_b +{} አድራሻዎች +{} መንገዶች፤ ተግባራዊ MTU={:?}
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // አንድ አድራሻ ወይም መንገድ አንድ አውቶች ብቻ ይሆናል፤ ጋጭ ምልክቶች ከመተግበር በፊት ይውጫሉ።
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
    println!("ወደ {net:?} መስፈር፣ ቁጠባ {} ባይቶች", pkt.payload().len());
  });
  Ok(())
}
```

ለውጥን ወደ መሣሪያ ሲተገበር፣ ተመጣጣኝ ኤሌመንት ይጠቀሙ፡

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // ሦስተኛው ፓራሜተር መሣሪያው ሲከፈተ MTU ነው፤ የመጨረሻ MTU ምልክት ሲለይ ይህ ይጠቀማል።
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## መተግበሪያ

### `ClaimTable::upsert`

አንድ አውቶች ሙሉ ምልክትን በመቀየር ደቀቅብ ለውጥን መመለስ። ማረጋገጫ ሲጎዳ ሰንጠረዥና መሣሪያ ሁለቱም አይለወጡም።

### `ClaimTable::add_addr` / `del_addr`

በአሁኑ ምልክት ላይ አድራሻ መጨመር/ማስወገድና ለውጥ መመለስ። አድራሻው በምልክት ውስጥ ከኖረ ወይም ሳይኖር ባዶ ለውጥ ይመለሳል፣ ሲስተም ጥሪ አይፈጥርም።

### `ClaimTable::add_route` / `del_route`

በአሁኑ ምልክት ላይ መንገድ መጨመር/ማስወገድና ለውጥ መመለስ። መንገዶች በመጀመሪያ በአውቶች አድራሻ ይስተካከላሉ፣ ከዚያ ማነጻጸር ይገባሉ።

### `ClaimTable::remove`

አንድ አውቶችን ማስወገድ፣ በእርሱ የተፈቱ ሁሉንም አድራሻዎችና መንገዶች መመለስ።

### `ClaimTable::claim` / `effective_mtu`

አንድ አውቶች አሁን ምልክትን ማንብስ፣ እና በሁሉም ተጫጭረው አውዶች የተመዘገቡ ዝቅተኛ MTUን።

### `ClaimTable::sync_ctl`

ለውጥን ወደ `TunCtl` መመለስ። በመጀመሪያ ዘመን ማረጋገጥ፤ ግጣም ሲሆን ለቅርጽ ቁጥር መመዝገብ፤ MTU በመጨረሻ ይተገብራል።

### `ClaimTable::submit`

ለውጥን በ `CtlSink` በናሙስ ማቅረብ፤ ማረጋገጫና ግጣም ቁጥር ከ `sync_ctl` ጋር ተመሳሳይ።

### `MuxDelta::is_empty`

ለውጥ በጣም መሣሪያ ተግባር እንዳልሆነ መወሰን።

### `MuxDelta::submit`

`ClaimTable` ሳይሆን ለውጥን በቀጥታ ማቅረብ፡ መጀመሪያ ማስወገድ፣ ከዚያ መጨመር፣ መጨረሻ MTU። ዘመን ማረጋገጥ አይቻልም፤ ጭጋጭ ማቅረብ የመሣሪያ ተግባራት ኃይል-አይኖርም ብቻ ይፈጸማል።

### `MuxRouter::upsert`

አንድ አውቶች የሚያገዛው ግቤት ሜዳዎችን ማስገባት ወይም መተካት። ሜዳ ማዕበላት ከስተካከል በኋላ ይነጻጸራሉ፤ ማዕበል ለውጥ ብቻ ባኮችን ወዲያውኛ ይገነባልና የፍሰት ማከማቻን ያጽዳል።

### `MuxRouter::remove`

አውቶችን ማስወገድና ተፈቅሰው ፍሰቶችን ማጽዳት።

### `MuxRouter::dispatch_rx`

በግቤት አድራሻ ረጅም ሜዳ ጥገና፣ ምንጭ አድራሻ ባለቲነት ማረጋገጥ፣ `net_id` ሲጻፋ ወደ ቅድመ-መለስ ማስገባት። አይጣጣም ወይም ምንጩ በዚያ አውቶች ላይ አይደለም የሚሉ ፓኬቶች ይቅሩታል።

### `MuxRouter::collect_tx`

ግቤቱ በ `net` ውስጥ ያሉ ፓኬቶችን ወደ ኛቪክ ካርድ ውጤት ባች ይቀላቀላል፣ `net_id` ይጻፋል፤ ሌሎች ፓኬቶች ይቅሩታል።

### `MuxRouter::flow_len`

አሁን ተፈቅሰው ፍሰቶች ቁጥርን ይመልሳል፣ ለማከማቻ ምንቅስቃሪ ለመተኛት።

### `FlowCache::get` / `insert`

ዋና ማከማቻ ፍለጋና መጻፊያ መተግበሪያ፣ ቁልፍ ዓይነት ከ `itun_pkt`፡

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // የአድራሻ ጥንድ ብቻ ያለው ቁልፍ፤ ሌሎች መስኮች itun_pkt ውስጣዊ አሰራር።
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` ጊዜ-ምልክት አይረዝምም፣ `insert` ቡድኑ ሲሞላ የጠፋ ወይም ዘላለማዊ ትእዛዝን ይቀይራል።

### `Mux`

`new`፣ `upsert`፣ `remove`፣ `router_mut`። `upsert` ምልክት ሰንጠረዥንና መንገድ ሜዳዎችን በአንድ ጊዜ ያዘምናል፤ ሲውጣ ሁለቱም አይለወጡም።

## ግጥሞች

- [itun_trait](https://crates.io/crates/itun_trait)፡ አድራሻዎች፣ መንገዶች፣ `TunCtl`፣ `CtlSink` እና `NetId`።
- [itun_pkt](https://crates.io/crates/itun_pkt)፡ IPv6 መፈታ፣ ፓኬት ባቶች እና የፍሰት ማከማቻ ቁልፍ `FlowKey`።
- [ihash](https://crates.io/crates/ihash)፡ ሜዳ ሰንጠረዥና የፍሰት ማከማቻ ሃሺንግ።
- [coarsetime](https://crates.io/crates/coarsetime)፡ ለፍሰት ማከማቻ ዝቅታኝ ክፍል-ቃጠራ ሰዓት።

## የፍጥነት ፈተና ሰንጠረዥ

${ ./bench/detail.md }

# itun_mux

Çend torên virtual ên serbixwe li ser heman cîhaza TUN bikar bînin.

Rûbera kontrolê pêşî dibêje ku navnîşan û pêşgirên rêyên her torê hev nadin, paşê guherîna her yekê dadike yek delta herî biçûk; rûbera daneyê li gorî pêşgira herî dirêj a navnîşana armancê dabeşkirinê dike û bi komeka herikî ya sînorkirî herikên verastandî li torê têkildar ve girê dide.

Ji bo senaryoyên ku çend torên overlay li ser heman host tên çalakkirin û hemû traffic li ser yek kartê torê yê virtual û yek setê loopên I/O-ên ser-girêdayî parve ye.

## Pîvana lezkariyê

${ ./bench.md }

## Karîgiyên bingehîn

### Daxuyanîyên serbixwe

`MuxClaim` navnîşanên herêmî, rêy û MTU-yê ku torê yek dixwaze bikar bîne dide şîrove. Lîsteyên her du alî wekî koma (set) tên derxistin: sortkirin, dubareyê derxistin û paşê berawirdkirin; rêça ku serwer (caller) dide bandorê li delta nake.

Di yek daxuyanî de, ji navnîşaneke heman tenê pêşgira herî fireh tê mehmûrkirin, ji pêşgira armancekê tenê metrika herî nizm tê mehmûrkirin; ev bi ewrên ku navxweyî (kernel) di dawiyê de mahdum dike hevwate ye.

`ClaimTable::upsert` pêşî hemû verastkirinan dike, paşê bi yek carî dibişîne:

- Navnîşan divê bê daxwazkirin; navnîşanên herêmî-çavkanî, multicast, loopback û nêzayî `NotSupported` vedigerînin.
- Çavkanîya tercîhkirî ya rêyê divê di nav navnîşanên vê torê de be, bi na `Conflict` vedigerîne. Navxweyî dema ku navnîşan winda be çavkanîya tercîhkirî ya rêyê vedike; tora din dema ku wê navnîşanê rake vê daxuyanî ji cîhazê her dem pêş dike, û tu delta ya paşê nikare sererast bike.
- Daxuyanîya nû bi navnîşan û pêşgirên rêyên torên din nayê hevbirîn, bi na `Conflict` vedigerîne; daxuyanîya redkirî nîv bicih nabe.

Guhertina pêşgira navnîşanê bi rêyên ku lê girêdayî ne re lihev tê nivisîn, da ku çavkanîya tercîhkirî piştî vegeştina navnîşanê were vegerandin; dema navnîşan bi dawî ve bên rakirin, rêyên vê torê yên lê girêdayî çavkanîya tercîhkirî jê dike.

### Herî biçûk delta û sererastkirina têkçûnê

`MuxDelta` tenê ewrên rastî yên guherî têanî: zêdekirin/derxistina navnîşan, zêdekirin/derxistina rê, MTU ya nî ya herî biçûk, an nîşana "tora dawî ya daxuyanîya MTU derketî ye".

`ClaimTable::sync_ctl` delta li ser desteka cîhazê heman-dem (sync) dixe, parametreya sêyemîn MTU ya dema cîhaz hate vekirin e: dema tora dawî ya daxuyanîya MTU derket, bi wê ve tê vegerandin.

- Pêşî ji xwendina delta ve verastkirin tê kirin ku hîn jî li gorî tabloya niha ye, di nav de MTU ya parvekirî. Heke di nav de daxuyanîya nû delta çêbûyibe, delta ya kevn `Superseded` vedigerîne, cîhazê vegera rewşa kevnar nake.
- Navnîşan û rê pêşî tên bicihkirin, MTU di dawiyê de tê şandin; dema cîhaz MTUyekê red dike, navnîşan û rêyên heman delta nayên têkçûn.
- Derxistin pêşî zêdekirinê ye, navnîşan demeke kurt du caran natevê; ewrên ku cîhaz pê re lihevhatine tên derbasikirin, ji ber vê yekê dubarekirina heman delta idempotent e.
- Derxistina navnîşanê çavkanîya tercîhkirî ya rêyên girêdayî jê dike, ji ber vê yekê nûpêka rêyê piştî qonaxa navnîşanê tê xwendin, da ku zêdekirina paşê wî rê lihev bike.

Her gav têkçûnê tabloyê nîşan dide ku çavkaniya sererastkirinê ye. Guherîna daxuyanîya paşê hemû ewrên niha dîsa rapor dike û derxistinên nêbikrî yên delta ya têkçûyî temam dike; bi na navnîşan an rêyên torên rakirî her dem li ser cîhazê dimînin.

`ClaimTable::submit` bi rêya `CtlSink` a asenkron dibişîne, heman koma verastkirina tazebûnê û tomarê têkçûnê bikar tîne. `MuxDelta::submit` rêya bicihkirina xalî ye dema tablo neyê bikaranîn: nikare nûpêka cîhazê berê bike an verast bike ku delta hîn jî ya niha ye, tenê li cihên ku `ClaimTable` nîne guncaw e.

### Dabeşkirina bê-kilit

`MuxRouter` li gorî dirêjahiya pêşgirê tenikên hash çêdike, ji pêşgira herî dirêj ber pêşgira herî kurt lê digere; çavkaniya herikê yek dema di nav pêşgira armancê de neye, divê di tora lihevhatî de jî be.

Rêyên şandin û wergirtinê tu kilit nagirin, tu guherbara atomî nadin, tu dabeşkirina heap a pakêtbî-pakê nakin, û bi navenda batch-ên nêçîlî derbas nabin:

- `dispatch_rx` li gorî navnîşana armancê torê hilbijêre, çavkaniya navnîşanê verast dike, `PktMeta::net_id` dinivîse, paşê bi rêya aslî dide callbackê.
- `collect_tx` tenê verast dike ku navnîşana armancê di tora şandêrê de ye. Torên virtual koda heman prosese ne ku desteka cîhazê hildigirî, bêteperwerîya çavkaniya navnîşanê sînorekî e ku ev qat nabe parêzî be; tenê kontrolkirina armancê dihêle ku tor bi qanûnî çavkaniya navnîşana herêmî-çavkanî bikar bîne.

`FlowCache` cotê navnîşanan a `itun_pkt::FlowKey` wekî mînak (key) digire, bi `addr_hash` komê hilbijêre, 4-yê rê set-associative bikar tîne, sînorê sabît `FLOW_CACHE_LIMIT` (4096 ewr), ewr piştî `FLOW_TTL_SEC` (180 çirkeyan) bê bikaranînê dawî dibin. Cure ji hêla `itun_pkt` ve hatiye pênasekirin, `itun_mux` dîsa cureya heman navê der nake. Valakirina tevahî tabloyê bi hejmara nifşê di dema sabît de pêk tê, heap nayê destwerdan.

Guherîna germ a ku lîsteya pêşgiran guheriye (mînak tenê MTU hate guhertin) komeka herikî mahdum dike; her guherîna pêşgirê komê vala dike, ji ber ku torên di komê de dibe ku hîn jî xwediyê navnîşana armancê ne ku lê girêdayî ne.

### Rû

`Mux` her du `ClaimTable` û `MuxRouter` hildigire. Guherîna yek daxuyanîyê bi hev ve tabloya kontrolê, pêşgirên rêyê û delta nû dike, da ku tenê tablo bê nûkirin û rê neyê bîrkirin, ku dibe sedem traffic hîn jî bide torê rakirî.

Her du objekt jî ji bo bikaranîna serbixwe tên parastin: dema ku rûbera kontrolê û rûbera daneyê ji serên cuda tên lîstînkirin, tenê `ClaimTable` û `MuxRouter` bi hev re binavberin.

## Bikaranîn

Pêvajoya jêrîn bi `examples/claim_router.rs` ve hevwate ye: du pêşgirên ne-berhev hev daxwaz bikin, verast bikin ku daxuyanîya nakokî hate redkirin, paşê pakêtan li gorî pêşgira armancê bide torê têkildar.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Pakêtekî IPv6/UDP çêdike; dabeşkirin tenê navnîşanê dixwîne, checksum-a qata veguhastinê naverast nake.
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
    "net_a +{} navnîşan +{} rê; net_b +{} navnîşan +{} rê; MTU ya çalak={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Navnîşanek an rêyek tenê di yek torê de dikare hebe, daxuyanîya hevbirî pêşî bicihkirinê tê redkirin.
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
    println!("Rêya ber bi {net:?} ve, bar {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Dema ku delta li ser cîhazê tê bicihkirin, desteka heman-dem (sync) bikar bînin:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Parametreya sêyemîn MTU ya dema cîhaz hate vekirin e, dema daxuyanîya dawî ya MTU derket bi wê ve tê vegerandin.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Rûbera API-yê

### `ClaimTable::upsert`

Daxuyanîya tevahî ya yek torê nû dike û delta ya herî biçûk vedigerîne. Dema verastkirin têk diçe ne tablo ne cîhaz diguhere.

### `ClaimTable::add_addr` / `del_addr`

Li ser daxuyanîya heyî navnîşanek zêde dike an derdixe û delta vedigerîne. Heke navnîşan di daxuyanîyê de be an winda be, delta ya vala vedigerîne, bêyî gotin-destûra sîstemê.

### `ClaimTable::add_route` / `del_route`

Li ser daxuyanîya heyî rêyek zêde dike an derdixe û delta vedigerîne. Rê pêşî li gorî navnîşana torê tê normalîzekirin, paşê di berawirdkirinê de tê bikaranîn.

### `ClaimTable::remove`

Torê derdixe, hemû navnîşan û rêyên ku azad kirine vedigerîne.

### `ClaimTable::claim` / `effective_mtu`

Daxuyanîya niha ya torê diyar lê dixwîne, û MTU ya herî biçûk a daxuyanîyên hemû torên girêdayî.

### `ClaimTable::sync_ctl`

Delta li ser `TunCtl` dixe. Pêşî tazebûn tê kontrolkirin, dema têkçûn rewşa çavkaniya sererastkirinê tê tomarkirin; MTU di dawiyê de tê şandin.

### `ClaimTable::submit`

Delta bi rêya `CtlSink` bi awayê asenkron dibeşîne, verastkirin û tomarê têkçûnê wekî `sync_ctl`.

### `MuxDelta::is_empty`

Dide zanîn ka delta tu operasyona cîhazê dihewîne an nê.

### `MuxDelta::submit`

Dema `ClaimTable` nîne rasterast delta dibeşîne: pêşî derxistin, paşê zêdekirin, dawî MTU. Tazebûnê nayê verastkirin, bicihkirina dubare tenê li idempotency ya operasyonên cîhazê tê bawerkirin.

### `MuxRouter::upsert`

Pêşgirên armancê yên ku tor xwediyê wan e sa dike an nû dike. Lîsteya pêşgiran piştî normalîzekirinê tê berawirdkirin; tenê dema lîste guherî tenik tên nûkirin û komeka herikî vala dibe.

### `MuxRouter::remove`

Torê derdixe û herikên girêdayî vala dike.

### `MuxRouter::dispatch_rx`

Bi lihevhatina pêşgira herî dirêj a navnîşana armancê, çavkaniya navnîşanê tê verastkirin, `net_id` tê nivisîn û dide callbackê. Pakêtên ku na-lihevhatin an çavkanîya wan di vê torê de nîne tên avêtin.

### `MuxRouter::collect_tx`

Pakêtên ku navnîşana armancê wan di `net` de ye li batch-ê derxistina kartê torê tên zêdekirin, `net_id` tê nivisîn; pakêtên din tên avêtin.

### `MuxRouter::flow_len`

Hejmara herikên niha girêdayî vedigerîne, ji bo çavdêriya çalakiya (churn) komê.

### `FlowCache::get` / `insert`

Rûbera API-yê ya çavdêrî û nivîsîna komê, cureya mînak ji `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Mînaka tenê cotê navnîşan dihewîne; qadên din beşa navxweyî ya itun_pkt ne.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` nîşana demê nû nake, `insert` dema set tije be li şûna ewrê dawîbûyî an herî kevn dihewîne.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` hem tabloya daxuyanîyê hem pêşgirên rêyê nû dike; dema hate redkirin ne yek ne duyemê tê guhertin.

## Girêdayî

- [itun_trait](https://crates.io/crates/itun_trait): navnîşan, rê, `TunCtl`, `CtlSink` û `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): şîrokirina IPv6, batch-ên pakêt û mînaka komê herikî `FlowKey`.
- [ihash](https://crates.io/crates/ihash): tabloya pêşgiran û hash-a komê herikî.
- [coarsetime](https://crates.io/crates/coarsetime): demjimêra hûrkirî ya komê herikî.

## Detayên pîvana lezkariyê

${ ./bench/detail.md }

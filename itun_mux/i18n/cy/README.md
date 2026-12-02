# itun_mux

Gadael i nifer o fanylu rhwydweithiau gwrthrydol annibynnol aildefnyddio un offer TUN.

Mae'r plân rheolydd yn dangos yn gyntaf na chaffa chyfeiriadau na chyfatebiadau achlysur llwybr rhwydweithiau gwahanol orffen, yna'n wasgu pob newidiad i'r newidiad lleiaf; mae'r plân data yn rhannu trwy gyfateb achlysur hiraf ar y cyfeiriad targed a chynnal carchar lif ffiniedig i bino llioedd wedi'u dilysu at y rhwydwaith cyfatebol.

Ar gyfer sefyllfaoedd lle mae nifer o fanylu rhwydweithiau parthol yn cael eu rhedeg ar yr un gwestai a lle hoffir i bob trafn rhannu un gwrthgofnod gwrthrydol a set o ddolenau dderbyn/anfon wedi'u pinnu at niwclei.

## Mynegiad perfformiad

${ ./bench.md }

## Galluoedd craidd

### Datganiadau gwrthdro

`MuxClaim` ddisgrifia'r cyfeiriadau lleol, llwybrau a MTU mae rhwydwaith yn eu harchebu. Treatair y ddwy restr fel seti: trefnu, dileu dilyniannau ac yna cymharu; nid yw'r drefn a nodir gan y galwyydd yn effeithio'r newidiad.

O fewn yr un datganiad, dim ond yr achlysur eangaf ar gyfer yr un cyfeiriad a'r metrig isaf ar gyfer yr un achlysur targed sy'n cael eu cadw; mae hyn yn gyson â'r mynnau mae'r cenhoflliw yn eu cadw yn y diwedd.

Mae `ClaimTable::upsert` yn gwneud pob dilysu yn gyntaf, yna'n cyflwyno mewn un cam:

- Rhaid i gyfeiriadau fod yn datganadwy; mae cyfeiriadau lleol y ddolen, grwpiau-bellgroesyn, cylch a chyfeiriadau heb eu pennu yn dychwelyd `NotSupported`.
- Rhaid i ffynhonnell gyntaf-pwyth unrhyw llwybr fod yn gyfeiriad y rhwydwaith hwn, fel arall dychwylir `Conflict`. Mae'r cenhoflliw yn dadorrhain ffynhonnell gyntaf-pwyth llwybr pan fydd cyfeiriad yn diflannu; byddai rhwydwaith arall yn tynnu'r cyfeiriad hwnnw'n gadael y datganiad hwn bob amser yn ymlaen dros yr offer, ac ni all unrhyw newidiad diwedyn ei drwsio.
- Ni all datganiad newydd orffen gyda chyfeiriadau neu achlysur llwybr rhwydweithiau eraill, fel arall dychwylir `Conflict`; nid yw datganiad a wrthododd yn cael ei roi'n rhannol i'r offer.

Mae newid achlysur cyfeiriad yn ailysgrifennu'r llwybrau sy'n ei bino hefyd, gan adfer y ffynhonnell gyntaf-pwyth ar ôl i'r cyfeiriad gael ei osod yn ôl; pan gaiff cyfeiriad ei dynnu'n bendant, mae llwybr rhwydwaith yn ei bino yn clirio'r ffynhonnell gyntaf-pwyth.

### Newidiadau lleiaf a chlirio methiant

Mae `MuxDelta` yn cario dim ond y mynnau sydd wedi newid yn wirioneddol: ychwanegu/tynnu cyfeiriadau, ychwanegu/tynnu llwybrau, newydd leiaf MTU, neu arddangos "Rhwydwaith diwethaf a ddatganodd MTU sydd wedi gadael".

Mae `ClaimTable::sync_ctl` yn ailchwarae'r newidiad trwy ddarnell gyson offer; y trydydd argymhell yw MTU pan agorodd yr offer: defnyddir i adfer pan mae rhwydwaith diwethaf datganiad MTU yn gadael.

- Cyn ailchwarae, dilysir bod y newidiad yn cyfateb i'r tabl cyfredol, gan gynnwys MTU cyffredin. Os yw datganiad newydd wedi cynhyrchu newidiad yn yr amser, dychwylir `Superseded` gan yr hen newidiad, ac nid yw'n gadael yr offer yn ystad gynharol.
- Caiff cyfeiriadau a llwybrau eu gosod yn gyntaf, a chyfludir MTU yn y diwedd; pan wrthodir MTU gan yr offer, nid yw'n atal cyfeiriadau a llwybrau'r un newidiad.
- Tynnu cyn ychwanegu, nid yw cyfeiriad yn ymddangos ddwywaith am gyfnod byr; caiff myynnau a gyfatebodd yr offer eu hepgor, felly mae ailchwarae'r un newidiad yn bwerus.
- Mae tynnu cyfeiriad yn clirio ffynhonnell gyntaf-pwyth y llwybr sydd wedi'i bino, felly caiff sŵn llwybr ei darllen ar ôl y cam cyfeiriadau, fel y gall yr ychwanegiad diwedyn ailysgrifennu'r linell honno.

Mae unrhyw gam sy'n methu yn marcio'r tabl i gael ei drwsio. Bydd newidiad datganiad nesaf yn adrodd pob mynn cyfredol, a chwlacio unrhyw ddatdanoes sydd heb eu gorffen gan y newidiad a fethodd; fel arall byddai cyfeiriad neu llwybr rhwydwaith a ddaethadlodd yn parhau i'r offer yn bendant.

Mae `ClaimTable::submit` yn cyflwyno trwy `CtlSink` anghyfredol, yn aildefnyddio'r un set dilysu fresrwydd a chluriant methiant. Mae `MuxDelta::submit` yn bwlch cyflwyno glas heb ddefnyddio tabl: nid yw'n gallu cymharu sŵn offer neu ddilysu a yw'r newidiad yn dal yn gyfredol, dim ond lle nad oes `ClaimTable` ar gael.

### Rhannu hebddim clo

Mae `MuxRouter` yn sefydlu bachau hash yn ôl hyd achlysur, yn chwilio o'r achlysur hiraf i'r byrraf; os nad yw cyfeiriad ffynhonnell llif mewn achlysur targed, rhaid iddo hefyd fod yn eiddlon i'r rhwydwaith a gyfatebodd.

Nid yw llwybr dderbyn ac anfon yn cymryd clo, yn cymryd newidyn atomig, yn gwneud adran heap fesag, na yn pasio trwy lot cyfyngol canol:

- Mae `dispatch_rx` yn dewis rhwydwaith yn ôl y cyfeiriad targed, yn dilysu perthynas cyfeiriad ffynhonnell, yn ysgrifennu `PktMeta::net_id`, ac yna'n pasio i'r cyflwynydd yn y drefn wreiddiol.
- Mae `collect_tx` yn dilysu dim ond bod y cyfeiriad targed yn perthyn i'r rhwydwaith anfon. Mae rhwydwaith gwrthrydol yn gorffod cod yn yr un proses sy'n dal y darnell offer, ac nid yw diffro cyfeiriad ffynhonnell yn ffin mae'r haen hon yn gallu ei gwarchod; mae gwirio dim ond targed hefyd yn caniatáu i rhwydweithiau ddefnyddio cyfeiriadau ffynhonnell lleol y ddolen yn ddisgyweddus.

Mae `FlowCache` yn defnyddio pâr cyfeiriadau `itun_pkt::FlowKey` fel allwedd, yn defnyddio `addr_hash` i ddewis grwp, gyda 4 ffordd grwp-ffynhonnell, uchafbhaf parhau `FLOW_CACHE_LIMIT` (4096 o dderbyniadau), a bydd derbyniad yn dod allan o ddefnydd ar ôl `FLOW_TTL_SEC` (180 eiliad) heb ei ddefnyddio. Diffinnir y math gan `itun_pkt`, nid yw `itun_mux` bellach yn allforio math o'r enw un. Mae clirio'r tabl cyfan yn cael ei wneud trwy rhif cenhedlaeth mewn amser cyson, heb gyffwrdd â'r heap.

Mae diweddaru cynnes lle nad yw'r rhestr achlysur yn newid (er enghraifft dim ond newid MTU) yn cadw'r carchar lif; bydd unrhyw newidiad achlysur yn clirio'r carchar, gan mai gallai rhwydwaith yn y carchar erbyn hynno fod heb y cyfeiriad targed a phinnodd ef.

### Ffasad

Mae `Mux` yn dal `ClaimTable` a `MuxRouter` gyda'i gilydd. Bydd un newidiad datganiad yn diweddaru'r tabl rheolydd, achlysur llwybr a newidiad gyda'i gilydd, gan osgoi dim ond diweddaru'r tabl ac anghofio'r llwybr, gan wneud i dragn barhau i gyrraedd rhwydwaith a ddaethadlodd.

Mae'r ddwy eitem yn dal yn cael eu defnyddio'n annibynnol: pan mae angen gyrru plân rheolydd a phlân data o niwclei gwahanol, cyfunwch `ClaimTable` a `MuxRouter` yn uniongyrchol.

## Defnydd

Mae'r llifllan isod yn gyson â `examples/claim_router.rs`: datgan dau achlysur heb orffen, dilysu bod datganiad gwrthdro yn cael ei wrthod, yna pasio ceuwau i'r rhwydwaith cyfatebol yn ôl achlysur targed.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Adeiladu pecyn IPv6/UDP; nid yw rhannu ond yn darllen cyfeiriadau, heb ddilysu gwerthwedd haen drosglwyddo.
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
    "net_a +{} cyfeiriad +{} llwybr; net_b +{} cyfeiriad +{} llwybr; MTU gweithiol={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Un cyfeiriad neu llwybr yn unig i un rhwydwaith; mae datganiadau gwrthdro yn cael eu gwrthod cyn eu gosod.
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
    println!("Llwybr i {net:?}, porthynol {} ythau", pkt.payload().len());
  });
  Ok(())
}
```

Pan osodir newidiad i'r offer, defnyddir y darnell gyson:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Y trydydd argymhell yw MTU pan agorodd yr offer; defnyddir i adfer pan mae datganiad MTU diwethaf yn gadael.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Ryngwyneb

### `ClaimTable::upsert`

Ailsefydlu datganiad llawn rhwydwaith a dychwelyd y newidiad lleiaf. Pan mae dilysu yn methu, nid yw'r naill na'r llall yn newid.

### `ClaimTable::add_addr` / `del_addr`

Ychwanegu neu dynnu cyfeiriad un i'r datganiad presennol a dychwelyd newidiad. Os yw'r cyfeiriad eisoes yn y datganiad neu wedi'i ddileu, dychwylir newidiad gwag, heb alw system.

### `ClaimTable::add_route` / `del_route`

Ychwanegu neu dynnu llwybr un i'r datganiad presennol a dychwelyd newidiad. Normaliir llwybr yn gyntaf yn ôl cyfeiriadau'r rhwydwaith, yna'n cymharu.

### `ClaimTable::remove`

Tynnu rhwydwaith, gan dychwelyd pob cyfeiriad a llwybr a ryddhawyd.

### `ClaimTable::claim` / `effective_mtu`

Darllen datganiad presennol rhwydwaith, a leiaf MTU a ddatganwyd gan bob rhwydwaith wedi'i osod.

### `ClaimTable::sync_ctl`

Ailchwarae newidiad i `TunCtl`. Gwiriwch fresrwydd yn gyntaf, recordiwch ystad drwsio pan mae methiant; cyfludir MTU yn y diwedd.

### `ClaimTable::submit`

Cyflwyno newidiad drwy `CtlSink` yn anghyfredol, gyda chyddefnydd o'r un set dilysu a chluriant methiant fel `sync_ctl`.

### `MuxDelta::is_empty`

Penderhynu a yw newidiad yn cynnwys dim gweithrediadau offer.

### `MuxDelta::submit`

Cyflwyno newidiad yn uniongyrchol heb `ClaimTable`: tynnu yn gyntaf, ychwanegu yn ail, MTU yn y diwedd. Ni ellir gwirio fresrwydd, mae cyflwyno dychwys yn dibynnu dim ond ar bwerusrwydd gweithrediadau offer.

### `MuxRouter::upsert`

Sefydlu neu ailsefydlu achlysur targed sy'n eiddlon i rhwydwaith. Cymhariau ar ôl normalio'r rhestr achlysur; dim ond newidiad i'r rhestr yn ailsefydlu bachau hash ac yn clirio carchar lif.

### `MuxRouter::remove`

Tynnu rhwydwaith a chleiddio llioedd pinned.

### `MuxRouter::dispatch_rx`

Cyfateb achlysur hiraf ar y cyfeiriad targed, dilysu perthynas cyfeiriad ffynhonnell, ysgrifennu `net_id` yna pasio i'r cyflwynydd. Ceuwau heb gyfateb neu lle nad yw'r ffynhonnell yn perthyn i'r rhwydwaith hwnnw yn cael eu gwastraffu.

### `MuxRouter::collect_tx`

Cyfuno ceuwau lle mae cyfeiriad targed yn perthyn i `net` i lot allbwn gwrthgofnod, ysgrifennu `net_id`; gwastraffir ceuwau eraill.

### `MuxRouter::flow_len`

Dychwelyd nifer y llioedd sydd wedi eu pinio ar hynny, ar gyfer gwylio disgyrchiant carchar.

### `FlowCache::get` / `insert`

Ryngwyedd carchar agored ar gyfer chwilio a chofnodi, math allwedd o `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Allwedd sy'n cynnwys pâr cyfeiriadau yn unig; mae'r meysydd eraill yn weithrediant mewnol `itun_pkt`.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

Nid yw `get` yn diweddaru marc amser; mae `insert` yn trosi deryniad di-ddefnydd neu'r hynaf pan fydd grwp yn llawn.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. Mae `upsert` yn diweddaru'r tabl datganiad a chyfatebiad achlysur llwybr gyda'i gilydd; pan wrthodir, nid yw naill na'r llall yn newid.

## Dalwriaethau

- [itun_trait](https://crates.io/crates/itun_trait): cyfeiriadau, llwybrau, `TunCtl`, `CtlSink` a `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): dadansoddeg IPv6, lot ceuau a allwedd carchar lif `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash tabl achlysur a charchar lif.
- [coarsetime](https://crates.io/crates/coarsetime): cloc graenlwm ar gyfer carchar lif.

## Manyledd mynegiad perfformiad

${ ./bench/detail.md }

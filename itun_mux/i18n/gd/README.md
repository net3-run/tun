# itun_mux

Leig le iomadh lìonra brìogach neo-eisimeata aon inneal TUN a roinn.

Cruthaichidh an t-aghaidh-smachd an toiseach dearbhadh nach eil seòladaichean is ro-ràinean slighe nan lìonran a' còmhdach a chèile, an uairsin cruthaichidh e gach atharrachadh mar an t-àiche as lugha; a' roinn an t-aghaidh-dàta sruthan a rèir an ro-ràin as fhaide air an seòladh-mhearach, agus a' ceangal nan sruthan dearbhte gu lìonra iomchaidh le tasgadh sruth le crìoch.

Freagairteach airson sgeulachd far a bheil iomadh lìonra còmhdach a' ruith air aon eangach, fhad 's a tha e ag iarraidh gach sruth a roinn ri cairt lìonraidh brìogach aon-ghnèitheach agus seata cearcall ghlacadh is sgaoilidh ceangailte ri cridhe.

## Dearbhadh feumalachd

${ ./bench.md }

## Cumhachd bhunait

### Dearbhaidhean diùghailteach

Tha `MuxClaim` a' mìneachadh nan seòladaichean eachdraidh, slighean is MTU a bheir lìonra a-mach. Tha na liostaichean air gach taobh air an làimhseachadh mar sheataichean: sòraichidh, toiraidh a-mach dùblachadh an uairsin coimhead; chan eil an t-òrdugh a bheir an neach-gairm buaidh air an t-àiche.

Taobh a-staigh aon dhearbhadh, chan fhaighear ach an ro-ràin as leithid airson aon sheòladh, agus an meatair as ìsle airson aon ro-ràin-mhearach; tha seo co-ionann ris na nì a chumas an t-eneir mu dheireadh.

Nì `ClaimTable::upsert` gach dearbhadh an toiseach, an uairsin cuiridh e gu lèir aon uair:

- Feumaidh seòladh a bhith a' gabhail deachair; airson seòladaichean ceangal-lochail, co-mheasgachaidh, luibh is neo-shònraichte, a' cur air ais `NotSupported`.
- Feumaidh tùs-toisich na slighe a bhith a' buntainn ri seòladh an lìonra, no a' cur air ais `Conflict`. Ma nì seòladh, brisidh an t-eneir tùs-toisich na slighe; ma nì lìonra eile as seòladh sin, bidh an dearbhadh seo a' ruith air adhart gu bràth air an inneal, agus chan eil àiche leantainneach a gheibh seachad.
- Chan fhaighear còmhdach eadar an dearbhadh ùr agus seòladaichean, ro-ràinean slighe nan lìonran eile, no a' cur air ais `Conflict`; chan eil dearbhadh air a dhiùltadh a' tighinn air a' chridhe gu leth.

Nuair a dh'atharraicheas ro-ràin seòladh, sgrìobhadh e slighean a tha ga chumail còmhla, gus am bi tùs-toisich a' tilleadh nuair a thèid an seòladh a chur air ais; nuair a nìthear seòladh air a bhrath, glanidh slighean an lìonra tùs-toisich aca.

### An t-àiche as lugha agus dèanamh cinnteach far a bheil call

Chan eil `MuxDelta` a' giùlan ach na nì a dh'fhuair atharrachadh fhèin: seòladaichean is slighean air an cur ris no air an toirt air falbh, MTU as ìsle ùr, no comharra gu bheil "an lìonra mu dheireadh a tha a' dearbhadh MTU air falbh".

`ClaimTable::sync_ctl` a' rìghead an t-ath-nuadhachadh gu làmh-innse an uidheim sioncronachaidh, 's e an treas paramadair an MTU nuair a chaidh an t-uidheam fhosgladh: nuair a dh'fhàgas an lìonra mu dheireadh a dhearbh an MTU, thèid a chleachdadh gus a chur air ais.

- Anns an ath-ghiùlan, thathar a' dearbhadh gun deach an t-àiche a choimhead ri cruinneachadh an-dràsta, a' gabhail a-steach MTU ro-innleachd. Ma gheibhear àiche ùr bhon a chaidh dearbhadh a dhèanamh an eadar-ama, a' cur air ais `Superseded` an àiche seana, gun a bhith a' putadh an inneal air ais don stàtdh sheann.
- A' cur seòladaichean is slighean air an cridhe an toiseach, MTU mu dheireadh; nuair a dh'fhaighes an inneal MTU, chan eil seòladaichean is slighean an àiche aig an aon àm air an suidheachadh.
- Tha toirt air falbh ro cur ris, cha b' eil seòladh a' nochdadh dà thursan; tha nì aig an inneal mu thràth ga leum, mar sin tha ath-ghiùlan an aon àiche cumantas.
- Bidh toirt air falbh seòladh a' glanadh tùs-toisich slighean ceangailte, mar sin tha snap slighean air a leughadh às dèidh an t-earrann sheòladh, gus am bi cur ris a leanas a' sgrìobhadh an t-sreath.

Ma bhiarras eòin de phuing, thathar a' comharrachadh na cruinneachaidh airson dèanamh cinnteach. Bidh atharrachadh dearbhadh eile a' toirt a-mach gach nì a tha ann an-dràsta, agus a' cur ris an toirt air falbh a chaill an t-àiche eagarach; mura bheil, bidh seòladh no slighe lìonra air a chur air falbh a' fuireach gu bràth air an inneal.

`ClaimTable::submit` a' cur a-mach tro `CtlSink` neo-shink, a' gabhail a-rèir an aon set dearbhadh ùra agus cunntas call. `MuxDelta::submit` 's e cur a-mach saor gun chruinneachadh a gheibh: chan urrainn dha snap an inneal a choimeasg no an t-àiche a dhearbhadh nach eil e fhathast an-dràsta, a' gabhail a-mach far nach fhaighear `ClaimTable`.

### Rogha sruth gun fhacal

Tha `MuxRouter` a' togail barrachan hash a rèir fad an ro-ràin, ag iarraidh bho ro-ràin as fhaide gu ro-ràin as giorra; ma nì thu seòladh-tùs sruth a-staigh ro-ràin-mhearach, feumaidh e a bhith a' buntainn ris a' lìonra a chaidh a cho-fhreagairt.

Chan eil na slighean ghlacadh is sgaoilidh a' gabh facal, a' bualbhadh caochladairean atomach, a' dèanamh sgiobadh cruach airson gach paca, no a' dhol tro bhataraidh eadar-amail:

- Tha `dispatch_rx` a' tagail lìonra a rèir seòladh-mhearach, a' dearbhadh buntainn seòladh-tùs, a' sgrìobhadh `PktMeta::net_id`, an uairsin a' cur an aon òrdugh ris a' chriubh-chairt.
- Tha `collect_tx` a' dearbhadh gu bheil seòladh-mhearach a' buntainn ris a' lìonra-sgaoileachaidh a-mhàin. Tha lìonra brìogach a' còd anns an aon phròiseas aig a bheil làimhseachadair inneal; chan eil meadhnaidh seòladh-tùs na chrìoch a ghabhas dìon aig an t-sreath seo; tha coimhead air mhearach a-mhàin a' cur an cead a lìonra a chleachdadh seòladh-tùs ceangal-lochail gu laghail.

Tha `FlowCache` a' cleachdadh pàir sheòladh `itun_pkt::FlowKey` mar iuchair, `addr_hash` gus buairean a thaghal, 4-raidh buairean co-cheangailte, uachd seasmhach `FLOW_CACHE_LIMIT` (4096 nì), agus nì a dh'fhàsas às dèidh `FLOW_TTL_SEC` (180 diog) gun chleachdadh. Tha an seòrsa air a mhìneachadh le `itun_pkt`, chan eil `itun_mux` a' toirt a-mach an aonain aig an aon ainm a-rèir. Tha glanadh a' chruinneachaidh gu lèir air a dhèanamh le àireamh ginealach ann an àm seasmhach, gun a bhith a' bualbhadh an cruich.

Tha ùrachadh teagmhasach gun atharrachadh liosta ro-ràin (mar shamplaidh, dìreach atharrachadh MTU) a' cumail tasgadh sruth; bidh eilean atharrachadh ro-ràin a' glanadh an tasgaidh, oir 's dòcha nach eil a' lìonra san tasgadh a' cumail seòladh-mhearach aig a bheil e ceangailte.

### Faiceal

Tha `Mux` a' cumail `ClaimTable` is `MuxRouter` aig an aon àm. Bidh atharrachadh dearbhadh a' ùrachadh an t-aghaidh-smachd, ro-ràinean slighe is t-àiche aig an aon àm, a' seachnadh ùrachadh a' chruinneachaidh a-mhàin le dìochromadh slighe, a' cur sruthan a' cur ri lìonra air a chur air falbh.

Tha na h-òbairt aig an aon àm a' seachnadh a bhith a' cleachdadh gu h-eisimeateach: nuair a tha feum air an t-aghaidh-smachd is an t-aghaidh-dàta a stèiridh bho chridhean eadar-dhealaichte, 's e sin `ClaimTable` is `MuxRouter` a stèidheadh gu dìreach.

## Cleachdadh

Tha an t-ullachadh gu h-ìosal co-ionann ris `examples/claim_router.rs`: dearbhadh dà ro-ràin a' seachnadh a chèile, dearbhadh gu bheil dearbhadh-eadar-dhùisgte air a dhiùltadh, an uairsin pacaidean a chur gu lìonra iomchaidh a rèir ro-ràin-mhearach.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// A' togail paca IPv6/UDP; cha chloideas an roghna seòladh a-mhàin, gun a bhith a' dearbhadh suim-ghoireachd sreath-gluaisidh.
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
    "net_a +{} seòladh +{} slighe; net_b +{} seòladh +{} slighe; MTU ann an cumhachd={:?}"
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Can fhaighear seòladh no slighe ach a bhaile aig aon lìonra; dearbhaidhean còmhraidh air an dhiùltadh mus tig iad air an cridhe.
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
    println!("slighe gu {net:?}, laodhadh {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Nuair a chuireas tu an t-àiche air an inneal, cleachd làimhseachadair co-sheòmailteach:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // 'S e MTU an inneal nuair a chaidh e fosglate a' chiad pharamadair; nuair a dh'fhalbhas an dearbhadh MTU mu dheireadh, thathar ga chleachdadh airson ath-nuadhachadh.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Eadar-aghaidh

### `ClaimTable::upsert`

Ath-ghabhail dearbhadh iomlan lìonra agus a' cur air ais an t-àiche as lugha. Nuair a bhiarras eòin dearbhadh, chan eil cridhe no inneal air an atharrachadh.

### `ClaimTable::add_addr` / `del_addr`

Seòladh a chur ris no a thoirt air falbh bho dhearbhadh a tha ann mu thràth agus a' cur air ais an t-àiche. Ma tha an seòladh ann mu thràth sa dhearbhadh no nach eil ann, a' cur air ais t-àiche falamh, gun gairm-chuimhneachd siostam.

### `ClaimTable::add_route` / `del_route`

Slighe a chur ris no a thoirt air falbh bho dhearbhadh a tha ann mu thràth agus a' cur air ais an t-àiche. Tha an slighe air a ghleidheadh a rèir seòladh an lìonra an toiseach, an uairsin a' gabhail pàirt anns a' choimeas.

### `ClaimTable::remove`

Lìonra a thoirt air falbh, a' cur air ais gach seòladh is slighe a dh'fhuair e saor.

### `ClaimTable::claim` / `effective_mtu`

Dearbhadh an-dràsta lìonra a leughadh, is an MTU as ìsle aig a h-uile lìonra air a chur ri chead.

### `ClaimTable::sync_ctl`

An t-àiche a ghlacadh a-rithist air `TunCtl`. Dearbhadh ùra an toiseach, nuair a bhiarras eòin, cunntas stàtdh ri dheagh-ghiùlan; MTU mu dheireadh.

### `ClaimTable::submit`

An t-àiche a chur a-mach tro `CtlSink` neo-shink, dearbhadh is cunntas call aig an aon àm ris `sync_ctl`.

### `MuxDelta::is_empty`

Dearbhadh nach eil gnìomh inneal sam bith san t-àiche.

### `MuxDelta::submit`

An t-àiche a chur a-mach gu dìreach nu nach eil `ClaimTable`: toirt air falbh an toiseach, cur ris an uairsin, MTU mu dheireadh. Chan urrainn ùra a dhearbhadh, bidh cur a-mach a-rithist an urrainn a-rèidh air cumantas gnìomhan an inneal.

### `MuxRouter::upsert`

Ro-ràinean-mhearach aig a bheil lìonra a chuir air no a thaghadh. Tha na liostaichean ro-ràin air an ath-nuadhachadh an uairsin air an coimhead; chan eil ach atharrachadh na liosta a' togail barrachan a-rithist is a' glanadh tasgadh sruth.

### `MuxRouter::remove`

Lìonra a thoirt air falbh is tasgadh sruth a ghlanadh.

### `MuxRouter::dispatch_rx`

Freagairt a rèir an ro-ràin as fhaide air an seòladh-mhearach, dearbhadh buntainn seòladh-tùs, `net_id` a sgrìobhadh an uairsin a chur ris a' chriubh-chairt. Bidh pacaidean nach eil a' co-fhreagairt no far nach eil tùs a' buntainn ris a' lìonra air an dhiùltadh.

### `MuxRouter::collect_tx`

Pacaidean far a bheil seòladh-mhearach a' buntainn ri `net` a chur ri bataraidh-targaid a' chaidh, `net_id` a sgrìobhadh; na pacaidean eile air an dhiùltadh.

### `MuxRouter::flow_len`

A' cur air ais an àireamh sruthan a tha air an cumail aig an àm, airson gluasad tasgaidh a shealltainn.

### `FlowCache::get` / `insert`

Eadar-aghaidh puiblikeach airson coimhead is sgrìobhadh tasgaidh, seòrsa iuchair bho `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Iuchair le pàir sheòladh a-mhàin; na raon eile a' cur taobh a-staigh `itun_pkt`.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

Cha nì `get` ùrachadh comharra-ùine, bidh `insert` a' còmhdach nì dùnsa no as sine nuair a tha a' bhataire làn.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. Tha `upsert` a' ùrachadh cruinneachadh dearbhadh is ro-ràinean slighe aig an aon àm; nuair a dh'fhaighes e, chan fhaighear eile aig dithis.

## Dleastanasan

- [itun_trait](https://crates.io/crates/itun_trait): seòladh, slighe, `TunCtl`, `CtlSink` is `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): sgrùdadh IPv6, bataraidhean pacaidean is iuchair tasgaidh sruth `FlowKey`.
- [ihash](https://crates.io/crates/ihash): cruinneachadh ro-ràin is hash tasgaidh sruth.
- [coarsetime](https://crates.io/crates/coarsetime): uaireann cruaidh airson tasgadh sruth.

## Mion-fiosrachadh dearbhadh feumalachd

${ ./bench/detail.md }

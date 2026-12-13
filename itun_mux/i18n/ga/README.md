# itun_mux

Lig do mhór na líonraí feicticiúla neamhspleáchta an gléas TUN céanna a roinnt.

Deimhneoidh an plána rialaithe ar dtús nach bhfuil seachtracha ná réamhshuiteacha rúta aon líonra ag cur aghaidh ar a chéile, agus gach athrú a ghruthú go dtí an t-athrú is lú; díreoidh an plána sonraí de réir chomhoiriú réamhshuiteacha is faide ar an seachtrach sprioc, agus úsáidtear caifse sreabha teoranta chun sreabhadh bailíodha a sheanadh go dtí an líonra cuí.

Oiriúnach do scéalta ina ruintear go leor líonraí sreasán ar an úinéir céanna, agus ináithid gach sreabhadh a roinnt le gáirdeán feicticiúil amháin agus le cúpla ciorcad ghabhálais/seolta ceangailte le hua ar leith.

## Meascán feidhmíochta

${ ./bench.md }

## Comas croí

### Dáil eagraíochta

`MuxClaim` a mhíníonn seachtracha áitiúla, rútaí agus MTU a mhalairteann líonra. Déantar na liostaí ar an dá thaobh a láimhseáil mar shuíomh: ordú, glanadh dúblaí agus ansin comparáid, ní éilíonn an t-ord a thugann an glaoighne ar an t-athrú.

Laistigh den dáil céanna, ní choinnítear ach an réamhshuiteach is leithne don seachtrach céanna, agus an méid is ísle don réamhshuiteach sprioc céanna; tá sé seo ag tarraingt leis an earrán a choinníonn an t-adán sa deireadh.

Déanann `ClaimTable::upsert` gach seiceáil ar dtús, agus ansin a sheoladh ar shiúl amháin:

- Ní mór seachtrach a bheith in-dáil; d'fhéadfaidh seachtracha áitiúla naisc, ghrúpach, loipe agus neamhshonraithe a bheith ar `NotSupported`.
- Caithfidh bunphrím rúta a bheith laistigh de sheachtracha an líonra, ar a mhéad `Conflict`. Deichseoidh an t-adán bunphrím an rúta nuair a dhíolann seachtrach, agus má dhíolraíonn líonra eile an seachtrach sin, beidh an dáil seo tairbhe go buan ar an bhfeiste, agus ní cheilebríonn aon athrú ina dhiaidh.
- Ní mór seachtracha ná réamhshuiteacha rúta na ndáil nua cur aghaidh ar seachtracha ná réamhshuiteacha rúta na líonraí eile, ar a mhéad `Conflict`; ní dhéanfar an dáil diúltaithe a chur i bhfeidhm go páirteach.

Má athraíonn seachtrach a réamhshuiteach, déanfar gach rúta atá seanaithe a athscríobh chomh maith, ionas go mbainfidh an bunphrím a bhuachaill tar éis an seachtraigh a chur ar ais; nuair a dhíoltar seachtrach go buan, glanfaidh na rútaí atá seanaithe ag an líonra an bunphrím.

### An t-athrú is lú agus deisiú theip

Ní iompraíonn `MuxDelta` ach earráin a athraíonn go díreach: seachtracha a chur leis nó a dhíol, rútaí a chur leis nó a dhíol, MTU nua is lú, nó comhartha "go bhfuil an líonra deireanach a d'fhág MTU imithe."

`ClaimTable::sync_ctl` athshocraíonn an t-incheadú incheadaithe ar lámhán an gléis shíncrithe, agus is é an tríú paraiméadar é MTU an ghléis nuair a osclaítear í: nuair a fhágann an ngréasán deireanach a d'ghléidigh MTU é, úsáidtear é chun athsholáthú a dhéanamh.

- Sula deighiltear, seiceáiltear go bhfuil an t-athrú fós ag tarraingt leis an tábla reatha, MTU a roinnt san áireamh. Má ghin dáil nua t-athrú in aghaidh ama, cealaíonn an t-athrú sean `Superseded`, ní chuirfidh sé an feiste ar ais go staid sheanduine.
- Cuirtear seachtracha agus rútaí i bhfeidhm ar dtús, agus MTU ag an deireadh; má dhiúltaíonn an feiste MTU ar bith, ní chuirfidh sé seachtracha ná rútaí an athraithe chéanna i gcónaí.
- Díoltar sula gcuirtear leis, ní bhainfidh seachtrach le dhá thine gan mhian; earráin atá imithe ar an bhfeiste déanta astu, mar sin is idempótach é an t-athrú céanna a deighil arís.
- Glanann díol seachtraigh bunphrím an rúta a shéanann, mar sin léitear snapshot rúta tar éis céim seachtracha, ionas gur féidir le cur leis ina dhiaidh an líne sin a athscríobh.

Má theipeann aon chéim, lipéadaítear an tábla le deisiú. Aig an athrú dáil eile, ábharthaítear gach earrán reatha arís, agus cuirear na hiarmhairteanna a d'fhiafraigh an t-athrú teipthe; más ann, fanfaidh seachtracha nó rútaí líonra atá tógtha amach go buan ar an bhfeiste.

Seolann `ClaimTable::submit` asionnach trí `CtlSink`, agus réchuirtear an chéanna chomhartha úire a sheiceáil agus aicme theipthe. Is ionad seolta nú chéanna é `MuxDelta::submit`: ní féidir leis snapshot an fheiste a chur i gcomparáid ná seiceáil an bhfuil an t-athrú fós reatha, agus is oiriúnach é do áiteanna nach bhfuil `ClaimTable` i láthair.

### Díriú gan glas

Tógann `MuxRouter` barúil hash de réir fad réamhshuiteacha, agus cuirtear ceist ón réamhshuiteach is faide go dtí an chéad is giorra; má ní bhaineann bunseachtrach an tsreabhadh leis an réamhshuiteach sprioc, caithfidh sé a bheith laistigh den líonra a chomhthaigh.

Ní ghlacann slí ghabhála ná seolta aon ghlas, ní theagmhaíonn siad le hathrótha, ní dhéanann siad allocáid chrua in aghaidh gach pacáiste, agus ní théann siad trí bhaitheach lárstáise:

- Roghnaíonn `dispatch_rx` líonra de réir an seachtraigh sprioc, seiceálann cuntas an bunseachtraigh, scríobhann `PktMeta::net_id`, agus ansin a sheoladh don chaoi ghla de réir an ordhain bhunaidh.
- Seiceálann `collect_tx` amháin go bhaineann an seachtrach sprioc leis an líonra seolta. Is cód an phróisis céanna a bhfuil an lámhínne feiste ag an líonra feicticiúil, ní teorainn í gconair bhunseachtraigh atá in-ochraidh ag an gciseal seo; ligeann seiceáil sprioc amháin do líonra aon cheacht aon seachtrach bun áitiúil naisc a úsáid go ceart.

Úsáideann `FlowCache` an phéire seachtracha `itun_pkt::FlowKey` mar eochair, `addr_hash` chun a ghrúpa a roghnú, cumaisce ghrúpa 4-bhealaigh, teorainn shuasach seasmhach `FLOW_CACHE_LIMIT` (4096 earrán), agus earráin a dhraibhneoidh tar éis `FLOW_TTL_SEC` (180 soicind) gan úsáid. Sainmhínítear an cineál ag `itun_pkt`, agus ní eispórtálann `itun_mux` an cineál céanna a b'fhéidir ariamh. Glanann an tábla iomlán trí uimhir ginearálta i am constan, gan teagmhas ar an gcrua.

Coinníonn athnuashonradh te (mar shampla MTU a chomhcheangal amháin) an caifse sreabha; glanann aon athrú réamhshuiteacha an caifse, toisc go bhféadfadh líonra sa chaifse nach mbheadh seachtrach sprioc aige a sheanann aige.

### Aghaidh

Coinníonn `Mux` `ClaimTable` agus `MuxRouter` ag an am céanna. Aig gach athrú dáil, nuashocraítear an tábla rialaithe, réamhshuiteacha rútaí agus an t-athrú ar an am céanna, ionas nach n-éiríonn an tábla a nuashonrú gan na rútaí, agus go leanfaidh sreabhadh ag dul go dtí líonra atá tógtha amach.

Fanann an dá oibeacht inúsáideach go neamhspleách: nuair a theastaíonn plána rialaithe agus plána sonraí a bhrú ó chodú éagsúla, cumsaíonn `ClaimTable` agus `MuxRouter` go díreach.

## Úsáid

Tá an t-eangáil thíos ag tarraingt le `examples/claim_router.rs`: dáil dhá réamhshuiteach neamhghaolmhar, seiceáil gurbh é an dáil choimhthí a dhíoltar, agus ansin na pacáistí a sheoladh don líonra cuí de réir an réamhshuiteacha sprioc.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Tóg pacáiste IPv6/UDP; ní léitear seachtracha amháin ag an díriú, ní seiceáiltear suimeanna seiceála ciseal iompra.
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
    "net_a +{} seachtracha +{} rútaí; net_b +{} seachtracha +{} rútaí; MTU gníomhach={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Ní féidir seachtrach ná rúta a bheith laistigh de líonra amháin, díoltar dáil choimhthí sula gcuirtear i bhfeidhm.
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
    println!("Rúta go {net:?}, uachtal {} beart", pkt.payload().len());
  });
  Ok(())
}
```

Nuair a chuirtear an t-athrú i bhfeidhm ar an bhfeiste, úsáid an lámhínne sínc:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Is é an tríú comhghrád an MTU nuair a oscailtear an feiste; nuair a imíonn an dáil MTU deireanach, úsáidtear é chun athchóiriú.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Innealacha

### `ClaimTable::upsert`

Cuir an dáil iomlán ar líonra in ionad agus tabhair an t-athrú is lú ar ais. Ní athraíonn an tábla ná an feiste nuair a theipeann seiceáil.

### `ClaimTable::add_addr` / `del_addr`

Cuir seachtrach leis nó é a dhíoltar ón dáil reatha agus tabhair an t-athrú ar ais. Má tá an seachtrach cheana féin sa dháil nó nach bhfuil ann, tabhair t-athrú folamh ar ais, gan glaoch chórais.

### `ClaimTable::add_route` / `del_route`

Cuir rúta leis nó é a dhíoltar ón dáil reatha agus tabhair an t-athrú ar ais. Normalaítear an rúta de réir seachtracha an líonra ar dtús, sula gcuirtear i gcomparáid.

### `ClaimTable::remove`

Tóg líonra amach, agus tabhair gach seachtrach agus rúta a scaoileadh aige ar ais.

### `ClaimTable::claim` / `effective_mtu`

Léigh an dáil reatha ar líonra áirithe, agus an MTU is lú as dáil gach líonra ceangailte.

### `ClaimTable::sync_ctl`

Deighil an t-athrú arís ar `TunCtl`. Seiceáil úire ar dtús, má theip, taifead staid le deisiú; MTU ag an deireadh.

### `ClaimTable::submit`

Seol an t-athrú asionnach trí `CtlSink`, seiceáil agus aicme theip mar an gcéanna le `sync_ctl`.

### `MuxDelta::is_empty`

Sainigh an t-athrú nach n-áirítear aon oibreáil fheiste ann.

### `MuxDelta::submit`

Seol an t-athrú go díreach gan `ClaimTable`: díoltar ar dtús, cuirtear leis ina dhiaidh, MTU sa deireadh. Ní féidir úire a sheiceáil, leanann seoladh in-athdhéanta ar chumhacht idempótach oibreáilí feiste.

### `MuxRouter::upsert`

Cuir réamhshuiteacha sprioc a bhaineann le líonra isteach nó i gcéim. Normalaítear an liosta réamhshuiteacha agus déan coimeád; ní athchóimhdeáiltear na barúil agus ní ghlaontar an caifse sreabha ach má athraíonn an liosta.

### `MuxRouter::remove`

Tóg an líonra amach agus glan na sreabhanna atá seanaithe.

### `MuxRouter::dispatch_rx`

Comhtháthú réamhshuiteacha is faide ar an seachtrach sprioc, seiceáil cuntas an bunseachtraigh, scríobh `net_id` agus cuir sa chaoi ghla. Díoltaítear pacáistí nach gcomhthaíonn siad nó nach mbaineann a mbunseachtrach leis an líonra sin.

### `MuxRouter::collect_tx`

Cuimhnigh pacáistí a bhaineann a seachtrach sprioc le `net` chuig baithe amach na gáirde, scríobh `net_id`; díoltaítear na cinn eile.

### `MuxRouter::flow_len`

Tabhair líon na sreabhaí reatha atá seanaithe ar ais, chun creathadh na caifse a thomhas.

### `FlowCache::get` / `insert`

Innealacha foirfe caifse léite agus scríofa, cineál eochrach ó `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Eochair a n-áirítear péire seachtracha amháin; na réimsí eile is ionann iad agus ginearálta inmheánach `itun_pkt`.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

Ní athnuashonaíonn `get` stampa ama, nuair a bhíonn an grúpa lán, cuirtear `insert` earrán draibhdte nó an t-earrán is sine in ionad.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. Nuashocraíonn `upsert` an tábla dáil agus réamhshuiteacha rútaí ag an am céanna; má dhiúltófar, fanfaidh an dá leath gan athrú.

## Bríonna

- [itun_trait](https://crates.io/crates/itun_trait): seachtracha, rútaí, `TunCtl`, `CtlSink` agus `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): pársáil IPv6, baithe pacáistí agus eochair chaifse sreabha `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hashs tábla réamhshuiteacha agus caifse sreabha.
- [coarsetime](https://crates.io/crates/coarsetime): clog adainn mhór do chaifse sreabha.

## Sonraí mionchóimeasa feidhmíochta

${ ./bench/detail.md }

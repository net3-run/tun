# itun

Làibhrios facaidhe eadar-phlàta do chaidh-lìn brìoghte IPv6, stèidhichte air [hio](https://atomgit.com/net3/hio).

Falaich diofar eadar-aghaidh cridhe Linux, macOS is Windows bho chòd gnìomhaireachd; tabhaich lùb chur-fhaighinn ceangailte ris a' chrìdh, linn paiceag aon-chridhe, smachd seòladaidh is slighe aig ùine-rèine, agus comas airson aon chaidh-lìn brìoghte a ghiùlan ioma lìonra brìoghte.

Gus cur an gnìomh lìonra, tuineil is pròtacòl- giùlain a chòmhdach, chan eil an urra ach ris a' chraidh seo; chan eil feum air cùlaibh-phlata a thaghadh gu dìreach.

## Luachadh Coileanaidh

${ ./bench.md }

## Structar Mòidil

- [itun_trait](https://crates.io/crates/itun_trait) : Smachd uidheim IPv6, atharrachadh dinimigeach seòladh/slighe, `TunQueue` is cionn sùbailte `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt) : `PktPool` aon-chridhe gun nìoll (le 128 bheite geall ceann is 32 bheite geall muilleag mar àbhaist), seòrsachadh parsaidh IPv6, seòrsa-chunntas RFC 1071 is einnsean GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux) : Cuairt-neo-eisimeileach gach crìdh le `IFF_MULTI_QUEUE`, toirt air falbh GSO/GRO air TCP/UDP le `IFF_VNET_HDR`, smachd `AF_NETLINK` is `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac) : `utun` còmhla ri `recvmsg_x` / `sendmsg_x` airson cur-fhaighinn bhكتورach bailearach is `ioctl` / `PF_ROUTE` BSD.
- [itun_win](https://crates.io/crates/itun_win) : Fàinnle còmhla-ràmh Wintun ceangailte ri IOCP airson paiceagan a dh'fhaicinn, le IP Helper a' sònrachadh `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock) : Caidh-lìn simhulach dà-ghuth dearbhach gun fhorneart.
- [itun_mux](https://crates.io/crates/itun_mux) : Cùiseag-ath-dhùnaidh aghaidh-roimhe, eadar-dhealachadh smachd as lugha is roinneadair còmhda-ghuth aon-chridhe (air a chur an gnìomh le feart `mux` mar àbhaist).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup) : Fòirneart eadar-phlàta is seirbheis siostaim, rannsachadh àrdachaidh te airson làibhriosan dinimigeach is faill ruidheadair, 's ath-tharraing asynch seann dhreachan (air a chur an gnìomh le feart `hot`).

Tha eileanan aig ùine-rèine `PlatCtl`, `PlatQueue`, `open_plat` a' taghadh a' chùlaibh-plata; chan eil roinn `dyn` anns an t-slighe-pacaid no san t-slighe-smachd.

## Dàimh ri hio

Tha ùine-rèine, slighean is pròiseasadh comharr air an aon-ghuth ann an [hio](https://atomgit.com/net3/hio), is roinnn bloca-pacaid air a aon-ghuth ann an [hio_buf](https://crates.io/crates/hio_buf).

Tha an craite seo a' fosgladh feartan `chan` is `signal` aig hio:

- Tha `CtlHandle` a' cleachdadh slighe MPMC gun lag bho `hio::chan` is aonad freagairt aon-thur, gus am bacadh-smachd a chur bho chrìdh sam bith gu crìdh an uidheim.
- Tha `stop::ctrl_c` a' cleachdadh faic bacadh aon-thur bho `hio::signal`, a' roinn an aon latha ris a' chùlaibh chomharr phròiseis.

Bidh cùlaibh-phlata gach tè a' fosgladh an fheart `watch`, a' cleachdadh `hio::watch::wait_raw_fd` airson dearbhadair TUN, sokait smachd no tachartas Wintun a dh'fhaicinn, gun cuairt-poll fhadainn.

Chan eil còd gnìomhaireachd an urra ach ri `itun`; chan eil feum air draibeadaire-phlata hio a thaghadh no a shònrachadh gu dìreach.

## Modh Ruithe

Gabh `run_pinned` `&TunCfg` is dùnadh "cruthaich lìonra brìoghte a rèir in-àithne"; gabh `serve_local` cuairt fosgailte, aghaidh-smachd, linn paiceag is lìonra brìoghte aon.

### `serve_local`

Bidh an t-snàith làithreach a' cumail aon chuairt gu h-eadar-dhealaichte, le cur is faighinn mairt sa cho-lùb, freagarrach airson adhartachadh aon-chridhe, deuchainn no suidheachaidhean far a bheil an gairmiche a' riaghladh a' schnàith fhèin.

Bidh an t-slighe-smachd air a threòrachadh gu co-ghabhail air a' chrìdh co-ionann, mar sin bidh am bacadh-smachd a' cur a-steach ionadail no crìdh-rè a' dèanamh crìdh-smachd aiseag, gun urra air cuairt-poll ùine-mhìn.

### `run_pinned`

Ruithe ceangailte ri crìdh a rèir `queue_cnt`. Cruthaichear lìonra brìoghte gach crìdh leis a' dhùnaidh a rèir in-àithne; gairtear an dùnadh dà thur: mus fhoilighear an t-uidhe, leugh `Vnet::spec` a-mhàin gus gheoimeatraidh nach eil a' freagairt a dhiùltadh, an uair sin cruthaich an t-eisimplear a tha fhìor a' ruith air a' chrìdh sin. Chan urrainn dhan chruthaiche gores eadar-dhealaichte a bhi, oir tèid an t-eisimplear-deuchainn a thearmachadh sa bhad.

Co-cheangal eadar àireamh nan cuairtean is àireamh nan crìghan:

- Nuair a tha àireamh nan cuairtean a thillear leis a' chùlaibh co-ionann ri àireamh nan crìghan, bidh gach crìdh a' cumail aon chuairt gu h-eadar-dhealaichte, a' treòrachadh an uidhim gu dìreach.
- Nuair nach eil an cùlaibh a' nochdadh ach aon chuairt (`utun`, Wintun), bidh crìdh 0 a' cumail an uidheim, a' sgaoileadh paiceagan gu crìghan eile le haisead a' guth.
- Ma tha àireamh nan cuairtean eadar-dhealaichte bho àireamh nan crìghan 's gun a bhith 1 (0, no barrachd na aon ach nach eil co-ionann ri àireamh nan crìghan), chithear sin mar dhìon-chùlaibh, mearachd gu dìreach, seach na cuairtean air fhàgail a bhriseadh gu crìghan iomairc.

Is e haisead còig-cheithir aon-ghuth fuchadair an sgaraidh; thèid dà ghuth de cheangal aon do chrìghan eadar-dhealaichte, mar sin feumaidh staid guth gach aon a bhith roinnichte a rèir a' ghuth.

Nuair a tha slighe an sgaraidh lùmh, tèid paiceagan a thearmachadh mar a nì a' chaidh-lìn, gun bacadh air crìdh-smachd. Bidh freagairt stromsuas gach bailear a' gabhail suas ri `64 - 64/(àireamh crìghan+1)` mu thràth, a' fàgail fàn do dh'fhuasgladh a' chrìdh fhèin.

Tha fàsach dhìreach, freumhaiche sgaraidh is fàsach crìdh-obrach uile air an cuairt-pholl gu co-ghabhail le faighinn paiceagan/sruth-sìos: nuair a tha `poll_tun_tx` `Pending` fada, faodaidh paiceagan fhathast a bhith air am faighinn 's freagairt bacadh; feumaidh e a bhith air a chur an null. An dèidh `Ok(0)` a thilleadh, feumaidh an ath fhaighinn, freagairt no tachartas sruth-sìos a dh'fhaicinn mus tèid a chuairt-pholl a-rithist.

### Ath-dhùnadh Gheoimeatraidh

Thèid gheoimeatraidh bhuadhair faighinn paiceagan a chinneadh le `TunCfg`; faodaidh `Vnet::spec` a bhith a' iarraidh nas lugha a-mhàin. Ma dhìochuaiths geall ceann, geall muilleag no MTU an luach-cùrsaidh, dhiùltaich `run_pinned` an lìonra mus fhoilighear an t-uidhe, gun a bhith a' toirt bloca nas àine do dhè.

Chan fhaig `serve_local` `TunCfg`; tha an gairmiche a' freagairt airson an t-ath-dhùnadh seo.

### Stad is Mearachdan

Nuair a thèid crìdh sam bith gu crìoch (mearachd no stop), sgaoilear an stad don fhoirceann de chrìghan; tha an t-eadar-theacadh co-ionann ann an ceangal dhìreach is sgaradh.

An dèidh dhubhthachd uile, tillear mearachd a' chrìdh a' dhìon le in-àithne as lugha, seach an tè a bha a' chiad fhear san àm; `Closed` mar chùis-tasgaidh a-mhàin, mearachd fhìor a thilleadh ma tha mearachd fhìor ann.

Chan eil paramadair bacadh aig `run_pinned` fhèin; chan eil tùs stop a' cur gu crìoch a-riamh, mar sin chan urrainn ach a chrìochnachadh le mearachd. Airson stad glan, cleachd `run_pinned_with_stop`; an dèidh crìochnachaidh, bidh gach crìdh a' leantainn `on_detach` àbhaisteach 's a' tilleadh `Ok(())`.

## Stad Gràdail

Gabh `run_pinned_with_stop` facta bacadh. Gairtear an fhacta aon tur airson gach crìdh, ach ma crìochnaich **future sam bith**, sgaoil an t-ruadair an tachartas-stad don fhoirceann de chrìghan; is leor cead-stòrachd `Notify::notify_one` airson an uinneag "gun a bhith air a pholl" a chòmhdach, ach nuair nach eil feusair ann, tèid tachartas a chall le `notify_waiters`.

Tha `itun::stop::ctrl_c` a' cur gu crìoch aig a' chiad Ctrl+C, is a' freagairt `SIGTERM` aig an aon àm air Unix. Feumaidh e a bhith air a pholl aig an toiseach taobh a-staigh ùine-rèine hio mus armaich e; bheir cùlaibh nach urrainn comharra a armaich future a chur fang gu bràth, a' cumail an uidheim a' ruith, seach a bhith a' toirt comharra air a bhith a' cur stad gu sàmhach.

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
  // Gairtear an dùnadh aon tur airson gach crìdh; nuair a dh'fhuaireas future sam bith crìoch, stadair na crìghan uile.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Chan eil aghaidh-smachd ann ach air a' chrìdh a tha a' cumail làmh-smachd. Bidh an crìdh sin a' pròiseasadh àrdaichean gu bràth, gus am bi `on_detach` nan crìghan eile air a chrìochnachadh; tha meadhan 5 dheug airson a bhith a' feitheamh air port a dhùnadh, mar sin faodaidh gach crìdh seòladaidh is slighean a ghlanadh sa dhìthachadh. Ach tha tilleadh a' ghairim fhathast an urra ri a bheil future gach crìdh air a chrìochnachadh; mura tillidh an lìonra fhèin a-riamh, chan tèid a chur an null gu forsmach.

Gabh `serve_local` cuideachd future `stop`. Faighinn eisimpleir stèidhichte-mòdail sàmhlaiche gu h-ìomhaigh ann an `examples/ctrl_c.rs`.

Nuair a dh'fheumar a chuairt-pholl san lùb-chriogachaidh gun a bhith a' feitheamh ri future, cleachd latha `CtrlC` bho [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Armaich Ctrl+C is Unix SIGTERM taobh a-staigh ùine-rèine hio.
  if !sig.watch_shutdown() {
    // Chan eil an t-snàith làithreach taobh a-staigh ùine-rèine hio; comharra gun armaichte.
    return;
  }
  loop {
    // Criogach frama aon; dèan leugh atharrom aon-tur airson gach frama, gun a bhith a' cruthachadh future.
    if sig.hit() {
      break;
    }
  }
}
```

Tha `itun::stop::ctrl_c` is `hio_ctrl_c` a' roinn an aon chùlaibh chomharr. Mura gairtear `watch` / `watch_shutdown`, chan stàlaich a bhith a' cumail an latha fhèin pròiseasaiche pròiseis, is gun aon buaidh taobhail iomraidh.

## Smachd Dinimigeach

Bheir gach ionad aon `CtlHandle` a ghabhar a dhèanamh eile dhan lìonra brìoghte. Faodaidh obair strom-sìos seòladaidh IPv6 brìoghte is slighean a chur ris no a toirt air falbh fad uidheamh a' ruith, no MTU a dh'atharrachadh.

Cuiridh an làmh aon thilleadh a-steach 's a feuchas e gus am bi crìdh-smachd a' cur an gnìomh: gun lag troimhe, tèid an tillidh fhèin a ghluasad seach a dhiùbladh, is chan eil cuairt air a stòradh ach nuair a dh'fhuaraicheas i.

- Thillea làmh a chaidh a chruthachadh airson ruith a dh'fhuair crìoch `Closed` sa bhad.
- Thèid làmh a chaidh a chruthachadh mus robh ruadair a' cumail seirbheis-smachd a faicinn a' ruathar eile, oir is e sin an àm nuair a tha crìdh-smachd ann a' pròiseasadh tilltean.
- Nuair a dh'fhuareas ruith, dhùin an t-seirbheis-smachd gine làithreach 's fosglaich i gin ùr falamh, mar sin gheibh cur a-steach a' ruith aig deireadh a' cho-fharpaidh `Closed` cuideachd, seach gun a bhith a' cur a-null a-riamh.

## Eisimpleir Cleachdaidh

### Lìonra Brìoghte Dìleabaidh is Smachd Dinimigeach

Cruthaich `Vnet` gus paiceagan IPv6 a thig bho chrith a phròiseasadh, is cùm a' cur ris no a toirt air falbh seòladaidh, slighean no MTU aig ùine-rèine tro `CtlSink`:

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
    // Sgrìobh seòladh IPv6 brìoghte tùsail aig àm a' cheangail.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Cuir marc-chuairteachaidh ris an t-sreath-geall sa mheadhan, gun a bhith a' gluasad dàta cosgais.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Aig a' chiad phacaid, cuir seòladh, slighe is atharraich MTU aon tur; chan eil bailearan nas fhaide a' dèanamh gairm siostaim a-rithist.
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

Faighinn eisimpleir iomlan ruithneach ann an `examples/echo_mock.rs`.

### Ruith Ionadail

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

Tha `MockTunPair` ann an `itun::mock`, gun a bhith air ath-luachadh aig freumh a' chraidh; thèid `CtlServer`, `serve_local`, `run_pinned_with_stop` a thogail gu dìrect bho fhrùm `itun`.

### Sgaradh Iomra Lìonra Brìoghte Tro Aon Chaidh-lìn

Bidh aonad `mux` (air a chur an gnìomh mar àbhaist) a' cleachdadh `ClaimTable` gus aghaidh-roimhe ath-dhùnadh 's mìn smachd as lugha a sgaoileadh, a' roinn gu lìonra brìoghte co-freagarrach tro `MuxRouter` le còmhda guth:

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
  // Is e MTU an uidheim fhèin an treas paramadair: nuair a dh'fhalbh an lìonra mu dheireadh a chur a-steach MTU, cleachdar e gus ath-thagradh.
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

Faighinn eisimpleir iomlan ann an `examples/mux_demo.rs`.

## Eadar-aghaidh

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

Treòrach cuairt aon is lìonra brìoghte aon air a' chrìdh làithreach. Ath-dhùn `Vnet::spec` a bhi a' gabhail a-nis le bloca linn an toiseach, an uair sin ceangail an lìonra, cur is faighinn mairt, 's a chur an gnìomh `on_detach` às dèidh stad no mearachd. Mearachd an lùb air a chur an toiseach, ma chasair mearachd an t-ath-ghlanadh.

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

Ruithe ceangailte ri crìdh a rèir `queue_cnt`, aon lìonra brìoghte gach crìdh. Tagh `Placement` CPU, le brìgheadas do chrith-phàirfiansaidh fhiosa mar àbhaist. Gun tùs stad, chan urrainn ach a thilleadh nuair a tha mearachd uidheim no crìoch crìdh-obrach sgaraidh ann.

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

Co-ionann ri `run_pinned`, ach gheibh gach crìdh future stad aon; nuair a dh'fhuaireas aon crìoch, sgaoilear stad, 's crìochnaich le `Ok(())`. Thèid àireamh nan crìghan, topos is gheoimeatraidh a sgrùdadh mus fhoilighear an t-uidhe.

### `CtlServer::new`

Pasgachaidh làmh-smachd uidheim shioncronach fosgailte. Bu chòir aon eisimplear seirbheis a bhith aig gach crìdh uidheim.

### `CtlServer::handle`

Cruthaich `CtlHandle` a' sealltainn do gheine smachd làithreach. An dèidh ruith a chrìochnachadh, thillea an làmh sin `Closed` nuair a chuireas i tillidh a-steach; làmh a chaidh a chruthachadh mus robh ruith a' tòiseachadh a' feumail air a' ruathar eile.

### `CtlServer::ctl`

Emprèist àr-dhealbh uidheim shioncronach a tha an t-seirbheis a' cumail, airson cùrsadh mus ruith no leughadh-tilleadh às dèidh ruith.

### `CtlHandle`

Cruthaich `CtlSink`, `'static + Send + Sync + Clone`. Cuir `CtlCmd` a-steach do chuairt gun lag le `submit` 's a chrìochnaich às dèidh crìdh-smachd a chur an gnìomh; bidh modhan luath airson seòladaidh, slighean is MTU aig `CtlSink`.

### `stop::ctrl_c`

Feas a' chiad Ctrl+C, is `SIGTERM` aig an aon àm air Unix. Cleachd mar fhacta do `run_pinned_with_stop` no mar future stop do `serve_local`. Gun chùlaibh chomharr ri fhaighinn, tèid e a chur fang gu bràth.

### `open_plat`

Fosgail an t-uidhe a rèir a' phlata-targaid 's tilleadh `(PlatCtl, Vec<PlatQueue>)`. Thuga Linux an t-eadar-aghaidh suas; bheir macOS cuairt fosgailte an toiseach, an uair sin cruthaich e aghaidh-smachd bho ainm; bheir Windows aiseachdaiche is seusan Wintun fosgailte no cruthaichte.

### `PlatCtl` / `PlatQueue`

Seòrsa làmh-smachd is cuairt a chaidh a thaghadh aig ùine-rèine: `LinuxTunCtl` / `LinuxTunQueue` do Linux, `MacTunCtl` / `MacTunQueue` do macOS, `WinTunCtl` / `WinTunQueue` do Windows. Bidh gach tè a' cur an gnìomh `TunCtl` is `TunQueue<Batch = PktBatch>` gu fa leth.

### `Error`

Mearachdan an ìre facaid: `Tun(TunError)` a' sgaoileadh dhiùltadh cionn, `Io(std::io::Error)` a' sgaoileadh theip siostaim-oblaid ùine-rèine no uidheim.

### `Result`

Is e eilean air `std::result::Result<T, Error>` a th' ann an `Result<T>`; cleachdaidh `serve_local`, `run_pinned` is `run_pinned_with_stop` e.

## Feartan Roghainneil

- `mux` (àbhaisteach): ath-luach `itun_mux` mar `itun::mux`, a' cleachdadh aon chaidh-lìn airson ioma lìonra brìoghte a ghiùlan.
- `mock`: ath-luach `itun_mock` mar `itun::mock`, a' toirt uidheamh deuchainn gun fhorneart. Chan urrainn `MockTunPair` a chur an sàs ach bho an seo.
- `hot`: ath-luach `elev` gu mionaid; ath-luach `hotup` mar `itun::hot`, is `hotup::abi` mar `itun::abi`, airson fòirneart, seirbheis siostaim, làibhriosan dinimigeach is faill ruidheadair le àrdachadh te.
- `full`: cuir an gnìomh `mux`, `hot` is `mock` aig an aon àm.

## Mion-fhiosrachadh Luachaidh Coileanaidh

${ ./bench/detail.md }

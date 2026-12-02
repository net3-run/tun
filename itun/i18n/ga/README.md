# itun

Litrín chlóc glic aigéin fhicseanaigh IPv6 trasphlátafoirme, bunaithe ar [hio](https://atomgit.com/net3/hio).

Dúntar ar an gcodáin ghno idirleacaidh eangail croí OS idir Linux, macOS agus Windows; seoltar luaimphoistigh tarlaigh/ghabhála ceangailte le núc, paicéadphuíll aon-núic, rialú seoladh agus rúit rith-ama, agus cumas glic aigéin fhicseanaigh amháin iolraí náisiúin fhicséanach a iompar.

D'fhéadfadh codáin churtha i bhfeidhm ar líonra, túinn agus prótacail iompair an crate seo aon mhodh amháin a dhíriú ar; níl gá cúltaca plaform a roghnú go díreach.

## Tomhas Feidhmíochta

${ ./bench.md }

## Structúr Muidre

- [itun_trait](https://crates.io/crates/itun_trait): rialú gléas IPv6, athrú dinimiciúil seoladh/rúit, aontais asionchrónacha `TunQueue` agus `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` nialaí aon-núc (128 bhead ceangailte ag an gceann agus 32 bhead ceangailte ag an taoi de réir réamhghabhála), scagaire parsála IPv6, cumasc RFC 1071 agus innléirí GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): cuaill ghéasaithe ar ghnúc le `IFF_MULTI_QUEUE`, eascaíocht GSO/GRO TCP/UDP le `IFF_VNET_HDR`, rialú `AF_NETLINK` agus `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` in éineacht le `recvmsg_x` / `sendmsg_x` chun tarlaigh/ghabhála braithe vectarach a dhéanamh, agus `ioctl` / `PF_ROUTE` BSD.
- [itun_win](https://crates.io/crates/itun_win): fásc comhroinnte cuimhne Wintun go lios IOCP le haídhint phacáite, cumraíocht IP Helper le `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): glic aigéin shiméadaigh dhátheacha chinnte gan ceannas.
- [itun_mux](https://crates.io/crates/itun_mux): tábla bailiúcháin forluíochta réimse, méid rialaithe is lú, agus roinnteoir sraithe cuimhne ghaire aon-núc (gníomhaithe de réir réamhghabhála le gcaractar `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): ardú ceannais agus seirbhísí córais trasphlátafoirme, eascthó teo leabharlainne dinimiciúla agus comhcheadais rithiúla agus aiseamhú asionchrónach leagananna seana (gníomhaithe le gcaractar `hot`).

Roghaíonn aidéilteama compile-ama `PlatCtl`, `PlatQueue`, `open_plat` na cúltaca plaform; ní bhíonn eangáil `dyn` ar aon bhealach pacáid ná ar aon bhealach rialaithe.

## Gaol le hio

Tugtar luaimphoist, canail agus prósú comharthaí in aonacht le [hio](https://atomgit.com/net3/hio), agus déantar dáilíocht bloc pacáin in aonacht le [hio_buf](https://crates.io/crates/hio_buf).

Osclaíonn an crate seo gcaractair `chan` agus `signal` hio:

- Úsáideann `CtlHandle` canail MPMC gan eascáin ó `hio::chan` agus aonad freagrach aonair, chun ordú rialaithe a sheoladh ó núc ar bith go núc an ghléise.
- Úsáideann `stop::ctrl_c` breathnú stóip aonair ó `hio::signal`, agus roinneann sé an ceanc céanna le cúltaca comhartha próisis.

Osclaíonn gach cúltaca plaform gcaractar `watch`, ag úsáid `hio::watch::wait_raw_fd` chun aídhint a bheith ag toscaire TUN, soicéad rialaithe nó tionscnamh Wintun, gan rothlú folamh.

Braitheann an chodáin ghnó ar `itun` amháin, gan gá aon draí plaform hio a roghnú nó a chumraíocht a dhéanamh go díreach.

## Modh Rith

Glacann `run_pinned` `&TunCfg` agus cloistín "créatht na náisiúna fhicséanaigh de réir innéacs"; glacann `serve_local` cuaill oscailte cheana, aghaidh rialaithe, paicéadphuíll agus náisiún ficseanach amháin.

### `serve_local`

Tá cuid aon chuaill ag an léine reatha; luaimh agus glacadh ingearaithe san aon fhart; oiriúnach do thuaralú aon-núc, tástáil nó scéalta ina mbainíonn an glaoigh léinte a rialú féin.

Tíomántar an chanáil rialaithe go comhaimseach ar an núc céanna, mar sin d'fhéadfadh ordú rialaithe áitiúil nó idir-núc an núc rialaithe a oireadh, gan brath ar rothlú amaithe.

### `run_pinned`

Rithtear gach núc ceangailte de réir `queue_cnt`. Cruthaítear náisiún ficseanach gach núc ag an gclistín de réir innéacs; glaochfaidh an cloistín dhá uair: sula n-osclófar an gléas, léigh `Vnet::spec` amháin chun geoiméadracht atá ró-mhór a dhiúltú, ansin cruthaítear an sampla fíor oibrithe ar an núc sin. Ní féidir le conasgnóir acmhainní ceannasa a ghlacadh, mar scarfar an t-uisnigh tuairim láithreach.

Gaol idir líon na ngláir agus líon na núc:

- Nuair a bhíonn líon na ngláir a fhearrann an gcúltaca cothrom le líon na núc, tá cuaill ghéasaithe ag gach núc, agus tiomáintear an gléas go díreach.
- Nuair a nochtann an gcúltaca cuaill amháin amháin (`utun`, Wintun), coimeádann núc 0 an gléas, agus déanann sé "fan-out" pacáin do na núc eile de réir heisiúin an sraithe.
- Má tá líon na ngláir neamh-ionann le líon na núc ná le 1 (0, nó níos mó ná aon cheann ach neamh-ionann le líon na núc), glactar leis nach dtacaíonn an gcúltaca leis, agus scaipteann sé earráid go díreach in ionad na ngláir fágtha a bhriseadh amach ar iolraí núc.

Is heisiún cúigthéarbhach aon-ionsnámhach eochair rúit an "fan-out"; titheonn an dá threorú an naisc chéanna ar núc éagsúla, mar sin caithfear staid gach sraithe a scaradh de réir treo.

Nuair atá an tsáile "fan-out" lán, déantar pacáin a scaradh de réir glic aigéin gan an núc rialaithe a bhlocáil. Ní níos mó ná thart ar `64 - 64/(líon núc+1)` a úsáideann freagraí tarlaigh gach bairille, ag ligean spás don eangach an núc féin.

Tá eangacha ceangal díreach, "fan-out" owner agus núc oibre ag rothlú comhaimseach le glacadh pacáin/ullmhú: fiú nuair a bhíonn `poll_tun_tx` `Pending` ar feadh fada, d'fhéadfaí pacáin a ghlacadh agus freagairt do stóip; caithfidh a bheith cealaithe. Tar éis `Ok(0)` a fhreagra, fan go dtí an chéad glacadh pacáin, aisfhreagairt nó tionscnamh tosaigh eile chun athrothlú.

### Bailiú Geoiméadrachta

Cinneann `TunCfg` geoiméadracht chosán glacála pacáin; is féidir le `Vnet::spec` níos lú a iarraidh amháin. Nuair a thiteann ceangal ceann, ceangal taoice nó MTU thar an luach cumraithe, diúlt `run_pinned` an náisiún sula n-osclófar an gléas, gan bloc níos ingille ná an t-éileamh a sheoladh air.

Níl `TunCfg` ar fáil do `serve_local`; tá an choimparáid seo ar an nglaontóir.

### Stóip agus Earráidí

Má chríochnaíonn aon núc (earráid nó stóip), scaiptear stóip do na núc eile; tá comphórt ceangal díreach agus "fan-out" comhsheasmhach.

Tar éis gach a bheith críochnaithe, freagraítear earráid an núc theip a bhfuil an t-innéacs is lú aige, seachas an ceann is luaithe ar an am; `Closed` mar chosán amháin, agus nuair a bhíonn earráid fhíor ann, freagraítear an earráid fhíor.

Níl paraiméadar stóip ag `run_pinned` féin; ní chríochnaíonn an fhoinse stóip riamh, mar sin ní féidir ach le hearráid a chríochnú. Má theastaíonn stóip ghlan, úsáid `run_pinned_with_stop`; tar éis an chríoch, déanann gach núc an ghnáth-`on_detach` agus freagraíonn sé `Ok(())`.

## Stóip Ghrásta

Glacann `run_pinned_with_stop` fháinne stóip. Glaochfaidh an fháinne ar gach núc uair amháin, ach má chríochnaíonn **aon** fhíortheagmhnach, scaipfidh an rithseach tionscnamh stóip do na núc eile; tá cead stóraithe `Notify::notify_one` leor chun an fhinneán "gan poll fós" a ghlacadh, ach caillfidh `notify_waiters` tionscnamh nuair nach bhfuil aon chiontóir ann.

Críochnaíonn `itun::stop::ctrl_c` ar an gcéad Ctrl+C, agus freagraíonn sé `SIGTERM` in éineacht air ar Unix. Caithfidh sé a bheith armaithe ag an gcéad poll laistigh den rithseach hio; ligfeadh cúltaca a d'éiríonn chun comhartha a armáil an fhíortheagmhnach a cheangal go buan, ag coinní an ghléise ag rath, seachas an sábháilteacht chomhartha a dhéanamh ina stóip shiosta.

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
  // Glaochfaidh an fháinne ar gach núc uair amháin; má chríochnaíonn aon fhíortheagmhnach, stopfar na núc uilig.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Níl an aghaidh rialaithe ann ach ar an núc a choinníonn an lámhscéal rialaithe. Déanfidh an núc sin ordú a phróiseáil go dtí go gcríochnóidh `on_detach` na núc eile; tá teorainn 5 soicind ar aídhint an phort a dhúnú, mar sin is féidir le gach núc seoltaí agus rúite a ghlanadh sa detach. Ach braitheann an fhreagra ar an bhfíortheagmhnach gach núc a bheith críochnaithe, agus má ní fhreagraíonn an náisiún féin riamh, ní gcuirfear de chéann go foréigneach.

Glacann `serve_local` freisin fhíortheagmhnach `stop`. Féach ar `examples/ctrl_c.rs` d'abhar stóip shiméadaigh áitiúla iomlán.

Má theastaíonn rothlú sa chuaird léiríochta gan aídhint fhíortheagmhnach, úsáid ceanc `CtrlC` ó [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Armáil Ctrl+C agus SIGTERM Unix laistigh den rithseach hio.
  if !sig.watch_shutdown() {
    // Níl an léine reatha laistigh den rithseach hio; ní bhíonn an comhartha armaithe.
    return;
  }
  loop {
    // Léirigh frám; déan léamh atomach amháin ar ghrám, gan fíortheagmhnach a chruthú.
    if sig.hit() {
      break;
    }
  }
}
```

Roinneann `itun::stop::ctrl_c` agus `hio_ctrl_c` an chéad chúltaca chomhartha. Mura nglaontar `watch` / `watch_shutdown`, ní bhaineann an lámhscéal córais próisis, agus ní dhéanfar tionchar uilíoch.

## Rialú Dinimiciúil

Tabhairfidh gach ionad `CtlHandle` clónaithe don náisiún ficseanach. Is féidir le tascanna síos an sruth seoltaí agus rúite IPv6 fhicséanacha a chur leis nó a bhaint le linn an ghléise ag rath, nó MTU a choigeartú.

Seolann an lámhscéal ordú amháin agus fanann sé go dtí go n-implíonn an núc rialaithe: gan eascáin ar fad, bogtar an t-ordú féin seachas é a chopáil, agus ní dháilítear an glár ach nuair a shéascann sé.

- Freagraíonn lámhscéal a chruthaítear do rith chríochaithe `Closed` láithreach.
- Fanann lámhscéal a chruthaítear agus rithseach gan aon sheirbhís rialaithe go dtí an chéad rith eile, mar sin é an t-am nuair a bhíonn an núc rialaithe ann agus ag próiseáil ordú.
- Nuair a chríochnaíonn an rith, dúnnann an tseirbhís rialaithe an ghlúir reatha agus oscailtear glúir nua folamh, mar sin faigheann seoltaí mall i gcomhphlé `Closed` seachas a bheith gan aon fhreagra go buan.

## Taispeántas Úsáide

### Náisiún Ficséanach Dleachtach agus Rialú Dinimiciúil

Cuir `Vnet` chun feidhme chun pacáin IPv6 ón gcroí a phróiseáil, agus úsáid `CtlSink` chun seoltaí, rúite a chur leis nó a bhaint, nó MTU a choigeartú ag am rith:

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
    // Scríobh an seoladh IPv6 fhicséanach tosaigh ag am ceangail.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Cuir comhartha insillte leis in áit an taoice chomhroinnte, gan gá le sonraí uirléise a ghluaiseadh.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Cuir seoladh, rúite le chéile agus coigeartaigh MTU ag an chéad phacáin, gan gá le gaothóirí córais a dhul arís le hairimhe eile.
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

Féach ar `examples/echo_mock.rs` d'abhar rithiúil iomlán.

### Rith Áitiúil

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

Tá `MockTunPair` i `itun::mock`, nach seoltar ó mhúil an chrate; `CtlServer`, `serve_local`, `run_pinned_with_stop` a n-importháil go díreach ó mhúil `itun`.

### Roinnt iolra Náisiúin Fhicséanacha ar Ghlic Aigéin Aonair

Úsáideann an t-uidhir `mux` (gníomhachtaithe de réir réamhghabhála) `ClaimTable` chun forluíocht réimse a bhearradh agus méid rialaithe is lú a scaipeadh, ag déanamh roinnte sraithe cuimhnithe do gach náisiún ficseanach baineach le `MuxRouter`:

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
  // Is MTU an ghléise féin an tríú paraiméadar: nuair a fhágann an náisiún deireanach a dh'fhógraigh MTU, athshocraítear leis.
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

Féach ar `examples/mux_demo.rs` d'abhar iomlán.

## Eangail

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

Tiomáinigh cuaill amháin agus náisiún ficseanach ar an núc reatha. Déan `Vnet::spec` a bhearradh go bhfuil bloic an phuíle ag éalú, ansin ceangail an náisiún, luaimh agus glacadh ingearaithe, agus cuir `on_detach` i gcrích tar éis stóip nó earráide. Scaoiltear teip an fhart ar dtús, mura bhfuil, scaoiltear teip an dhuaisc.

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

Rithtear gach núc ceangailte de réir `queue_cnt`, náisiún ficseanach amháin ar gach núc. Roghnaíonn `Placement` an CPU, agus tosaíonn núc féise fisiciúla de réir réamhghabhála. Gan fhoinse stóip, ní féidir ach ar earráid ghléise nó críoch núc oibre "fan-out" a fhreagairt.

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

Cosúil le `run_pinned`, ach faigheann gach núc fíortheagmhnach stóip; má chríochnaíonn aon cheann, scaipítear stóip agus críochnaítear le `Ok(())`. Scaoiltear líon núc, topolóipeacht agus geoiméadracht roimh an gléas a bheith oscailte.

### `CtlServer::new`

Pacáil lámhscéal rialaithe gléise srónach oscailte. Ba cheart sampla seirbhíse amháin a bheith ar gach núc ghléise.

### `CtlServer::handle`

Cruthaigh `CtlHandle` a thagann le hathbhreithne rialaithe reatha. Tar éis an rith a chríochnú, freagraíonn an lámhscéal `Closed` nuair a chuirtear ordú; lámhscéal a chruthaítear sula n-osaíonn an rith fanfaidh go dtí an chéad rith eile.

### `CtlServer::ctl`

Emprach lámhscéal gléise srónach a bhíonn ag an seirbhís, le húsáid chumraíocht roimh rith nó athléamh tar éis rith.

### `CtlHandle`

Cuir `CtlSink` chun feidhme, `'static + Send + Sync + Clone`. Seolann `submit` `CtlCmd` isteach i gcuaird gan eascáin agus críochnaíonn sé nuair a implíonn an núc rialaithe; soláthraíonn `CtlSink` bealaí gasta do sheoltaí, rúite agus MTU.

### `stop::ctrl_c`

Fan go dtí an chéad Ctrl+C, agus ar Unix, fan go `SIGTERM` in éineacht. Úsáidtear mar fháinne do `run_pinned_with_stop` nó mar fhíortheagmhnach stóip do `serve_local`. Má níl cúltaca comhartha ar fáil, ceanglaítear go buan.

### `open_plat`

Osclaíonn an gléas de réir an phlátafoirm sprioc agus freagraíonn `(PlatCtl, Vec<PlatQueue>)`. Archaíonn Linux an aghaidh; ar macOS, osclaítear cuaill ar dtús agus ansin tógann an t-ainm an aghaidh rialaithe; ar Windows, osclaítear nó cruthaítear oibreán agus seisean Wintun.

### `PlatCtl` / `PlatQueue`

Aicrithe lámhscéal rialaithe agus cuaill an phlátafoir a roghaítear ag am compile: Linux mar `LinuxTunCtl` / `LinuxTunQueue`, macOS mar `MacTunCtl` / `MacTunQueue`, Windows mar `WinTunCtl` / `WinTunQueue`. Cuirtear `TunCtl` agus `TunQueue<Batch = PktBatch>` chun feidhme acu aghaidh araon.

### `Error`

Earráidí an chlóca: `Tun(TunError)` scaoiltear teip aontais, `Io(std::io::Error)` scaoiltear teip córais oibriúcháin an rithseach nó an ghléise.

### `Result`

Is aidéil `Result<T>` é do `std::result::Result<T, Error>`, agus úsáideann `serve_local`, `run_pinned` agus `run_pinned_with_stop` é.

## Gcarachtair Roghnacha

- `mux` (réamhghabháil): seolann arís `itun_mux` mar `itun::mux`, chun iolraí náisiúin fhicséanach a iompar ar ghlic aigéin aonair.
- `mock`: seolann arís `itun_mock` mar `itun::mock`, ag soláthar gléas tástála gan ceannas. Ní féidir `MockTunPair` a importháil ach ó shuíomh seo.
- `hot`: seolann arís `elev` go díreach; seolann arís `hotup` mar `itun::hot`, agus seolann arís `hotup::abi` mar `itun::abi`, le húsáid do ardú ceannais, seirbhísí córais, eascthó teo leabharlainne dinimiciúla agus comhcheadais rithiúla.
- `full`: cinníonn `mux`, `hot` agus `mock` ag an am céanna.

## Sonraí Tomhais Feidhmíochta

${ ./bench/detail.md }

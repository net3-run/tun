# itun

Llyfrgell fasad cerdyn rhwydwaith gwyryddol IPv6 rhwng-lwyfan ar sail [hio](https://atomgit.com/net3/hio).

Cuddio gwahaniaethau rhyngwyneb craidd Linux, macOS a Windows o gòd busnes, darparu cylch anfon a derbyn wedi'i gysylltu â chraidd, pyllgell pacied un craidd, rheolaeth cyfeiriad a llwybr ar amser-rhediad, ac allu i un cerdyn rhwydwaith gwyryddol gludo nifer o rwydweithiau gwyryddol.

I gysylltu gweithredu rhwydwaith, tunel a protocol cludo, rhaid dibynnu ar y craidd hwn yn unig, heb orfod dewis cefndir lwyfan yn uniongyrchol.

## Arofynnu Perfformiad

${ ./bench.md }

## Strwythur Modwlau

- [itun_trait](https://crates.io/crates/itun_trait): rheolaeth dyluniad IPv6, newid cyfeiriad a llwybr dinamig, `TunQueue` a `Vnet` cymeriad asyncron.
- [itun_pkt](https://crates.io/crates/itun_pkt): pyllgell pacied un craidd heb wastraffu `PktPool` (rhagosod pen 128 bwt a gwythyn olaf 32 bwt yn rhagosod), deholi a hidlo IPv6, gwirio crymi RFC 1071 a bechnydd GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` dolydd annibynnol i bob craidd, `IFF_VNET_HDR` arhos GSO/GRO TCP/UDP, rheolaeth `AF_NETLINK` a `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` gyda `recvmsg_x` / `sendmsg_x` ar gyfer anfon a derbyn cylchdroi, ac `ioctl` / `PF_ROUTE` BSD.
- [itun_win](https://crates.io/crates/itun_win): Wintun stôr gyfrannol cylch gweithgorn IOCP disgwylion, gosod `DadTransmits = 0` gan IP Helper.
- [itun_mock](https://crates.io/crates/itun_mock): cerdyn rhwydwaith simiadu dwylo difrifol heb bwerau.
- [itun_mux](https://crates.io/crates/itun_mux): tabl gwirio gwasg blaen, cynnydd rheolaeth lleiaf a rhannydd stôr llif un craidd (weithgorn yn ôl nodwedd `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): codi pwerau rhwng-lwyfan a gwasanaethau system, hot-argraffu llyfrgellau dinamig a ffeiliau gweithredol gydag arwain, ac ailgyrchu fersiynau hen yn asynchron (weithgorn â nodwedd `hot`).

Mae cysyniadau lwyfan yn cael eu dewis gan aliaes cyfyngu `PlatCtl`, `PlatQueue`, `open_plat`; nid oes gwasgu `dyn` yn llwybr pacell na llwybr rheoli.

## Perthynas â hio

Mae amser-rhediad, sianelau a chadw signalau wedi'u hunifadu i [hio](https://atomgit.com/net3/hio), dosbarthu bloc pacell wedi'i hunifadu i [hio_buf](https://crates.io/crates/hio_buf).

Mae'r craidd hwn yn agor nodweddau `chan` a `signal` hio:

- `CtlHandle` yn defnyddio sianel MPMC heb wial o `hio::chan` ac uned ateb syth, yn symud gorchymynau rheoli o unrhyw graidd i graidd y dyluniad.
- `stop::ctrl_c` yn defnyddio golygydd stop syth o `hio::signal`, yn rhannu'r un lach â chysyniad signalau broses.

Mae pob cysyniad lwyfan yn agor nodwedd `watch`, gan ddefnyddio `hio::watch::wait_raw_fd` i aros am ddisgrifiad TUN, sglosion rheoli neu ddigwyddion Wintun yn barod, heb gylchu gwag.

Mae côd busnes yn dibynnu ar `itun` yn unig, heb orfod dewis neu gyflwyno gyrrwr lwyfan hio yn uniongyrchol.

## Ffyrdd Rhedeg

`run_pinned` yn derbyn `&TunCfg` a chlysau ar gyfer creu rhwydwaith gwyryddol yn ôl is-sgript; `serve_local` yn derbyn dolydd agored, wyneb rheoli, pyllgell pacell a rhwydwaith gwyryddol.

### `serve_local`

Mae'r llinell gyfredol yn cymryd un dolydd, mae anfon a derbyn yn cyfuno yn yr un cylch, addas ar gyfer cyflawniadau un craidd, prawf, neu sefyllfaoedd lle mae'r galwr yn rheoli llinellau ei hun.

Mae sianel rheoli yn cael ei chyrchu ar y un craidd, felly mae gorchymynau rheoli lleol neu draws-craidd yn gallu deffro craidd rheoli, heb ddibynnu ar gylchu amser.

### `run_pinned`

Cysylltu â chraidd yn ôl `queue_cnt`. Mae rhwydwaith gwyryddol pob craidd wedi'i greu gan y clysau yn ôl is-sgript; caiff y clysau ei alwi ddwywaith: cyn agor y dyluniad mae'n darllen `Vnet::spec` i gwrthod geometreg heb orlawn, yna creu'r enghraifft weithredol ar y craidd hwnnw. Ni all y cysyniad adeiladu ddefnyddio adnoddau unigol, gan mai bydd yr enghraifft arbrawf yn cael ei chael oddynau ar unwaith.

Y berthynas rhwng nifer y dolydd a nifer y craidd:

- Pan fo nifer y dolydd a ddychodir gan y cysyniad yn hafal i nifer y craidd, mae pob craidd yn cymryd un dolydd, gan gyrru'r dyluniad yn uniongyrchol.
- Pan fo'r cysyniad yn dangos un dolydd yn unig (`utun`, Wintun), mae craidd 0 yn dal y dyluniad, ac mae'n gwasga pacellau i gaeidd eraill yn ôl hash llif.
- Pan fo nifer y dolydd naill ai ddim nifer y craidd na 1 (0, neu fwy na dolydd un a ddim yn hafal i nifer y craidd), yn cael ei ystyried nad yw'r cysyniad yn cefnogi, ac mae'n gadael gwall yn uniongyrchol, yn hytrach na chael gollwng dolydd at gaeidd eraill.

Mae allwedd llwybr y gwasga yn hash pum elfen un cyfeiriad, mae ddwy gyfeiriad o'r un cysylltiad yn mynd i gaeidd gwahanol, felly rhaid gwanedu cyflwr pob llif yn ôl cyfeiriad.

Pan fo sianel y gwasga yn llawn, mae'n gwrthod pacellau fel cerdyn rhwydwaith, heb atal craidd rheoli. Mae atebion uchfrym pob cyfresi yn defnyddio am `64 - 64/(核数+1)`, gan adael gofod ar gyfer allfa'r craidd ei hun.

Mae allfa'r cysylltiad uniongyrchol, deallwr y gwasga a chraidd gwaith, yn cael eu cylchu'n gytwain â derbyn/anfon/uchfrym: os yw `poll_tun_tx` yn `Pending` am amser hir, mae'n dal i dderbyn pacellau ac yn ymateb i stop; rhaid iddo fod yn canslo. Ar ôl dychod `Ok(0)`, rhaid aros i derbyn, ateb neu ddigwyddiad gorsylf nesaf i ail-gylchu.

### Gwirio Geometreg

Mae geometreg buffer derbyn wedi'i bennu gan `TunCfg`, mae `Vnet::spec` yn gallu gofyn dim ond llai. Os mae rhagosod pen, rhagosod olaf neu MTU yn goror y gwerth osodiadol, mae `run_pinned` yn gwrthod y rhwydwaith cyn agor y dyluniad, heb gyflwyno bloc mwy cul na'r addewid iddo.

Nid oes gennydd `TunCfg` i `serve_local`, mae'r cymhariaeth hon ar gyfrif y galwr.

### Stop a Gwallau

Pan fo craidd unigol yn goror (gwall neu stop), mae'n rhwystr stop i gaeidd eraill, mae ymddygiad cysylltiad uniongyrchol a gwasga yn gyson.

Ar ôl i bob un oror, mae'n dychod gwall y craidd â'r is-sgript lleiaf, yn hytrach na'r cyntaf amser; mae `Closed` yn gweithredu fel gwahardd yn unig, pan fo gwall gwirioneddol mae'n dychod y gwall gwirioneddol.

Nid oes parameter stop gan `run_pinned` ei hun, nid mae cysyniad stop byth yn goror, felly dim ond yn goror gyda gwall. Os oes angen stop glân, defnyddia `run_pinned_with_stop`, ar ôl goror mae pob craidd yn mynd trwy `on_detach` arferol ac yn dychod `Ok(())`.

## Stop Cyfoethog

`run_pinned_with_stop` yn derbyn ffatri stop. Mae'r ffatri yn cael ei alwi unwaith bob craidd, ond pan fo **unrhyw** ffytur wedi goror, mae'r rheddwr yn rhwystr digwyddiad stop i gaeidd eraill; mae caniatâd stôr `Notify::notify_one` yn ddigonol i gorchfyddo'r gwanwyn "heb gylchu eto", tra bydd `notify_waiters` yn colli digwyddiad pan na fo arhoswyr.

`itun::stop::ctrl_c` yn goror ar y tro Cyntaf Ctrl+C, ar Unix mae'n ymateb i `SIGTERM` ar yr un pryd. Rhaid iddo gael ei arfau yn y cyrchyn cyrchyn o fewn amser-rhediad hio; bydd cysyniad heb allu arfau signalau yn gwneud y ffytur yn disgwyl am byth, gan gadw'r dyluniad rhedeg, yn hytrach na gwneud gollwng cyfle signalau i stop diddyn.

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
  // Mae'r ffatri yn cael ei alwi unwaith bob craidd; os yw ffytur unigol yn goror, bydd yn stopio pob craidd.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Mae'r wyneb rheoli'n bodi ar y craidd sydd â'r dolydd rheoli yn unig. Bydd y craidd hwnnw'n parhau i brosesu gorchymynion tan i `on_detach` gaeidd eraill oror; mae terfyn 5 eiliad i aros i'r porthau gau, felly gall pob craidd glirio cyfeiriadau a llwybrau yn `detach`. Ond mae dychod y galw yn dibynnu ar faint mae ffytur pob craidd wedi goror; os nad yw'r rhwydwaith ei hun yn dychod byth, ni chaiff ei ganslo gorfodol.

`serve_local` yn derbyn ffytur `stop` hefyd. Gweler `examples/ctrl_c.rs` ar gyfer enghraifft lawn stop simiadu lleol.

Wrth gylchu mewn cylch adwaith heb ddisgwyl ffytur, defnyddia lach `CtrlC` [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arfau Ctrl+C a SIGTERM Unix o fewn amser-rhediad hio.
  if !sig.watch_shutdown() {
    // Mae'r llinell gyfredol arall naill ai amser-rhediad hio, signalau heb eu harfau.
    return;
  }
  loop {
    // Cylch un ffre; un darlleniad atomig pob ffre, dim ffytur newydd.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` a `hio_ctrl_c` yn rhannu'r un cysyniad signalau. Tra na chael galw `watch` / `watch_shutdown`, mae dal y lach ei hun yn gosod cynllun signalau broses, na phob effaith glonol.

## Rheolaeth Ddinamig

Mae pob porth agor yn rhoi `CtlHandle` gopïo i'r rhwydwaith gwyryddol. Gall gweithgareddau is afreiddio cyfeiriadau IPv6 gwyryddol a llwybrau wrth i'r dyluniad fod yn gweithio, neu addasu MTU.

Mae'r dolydd yn cyflwyno gorchymyn ac yn aros i craidd rheoli ei wneud: heb wial trwy'r llwybr cyfan, mae'r gorchymyn ei hun yn cael ei symud yn hytrach na'i gopïo, dim ond pan fo'n ehangu mae'r dolydd yn cyfaddodi.

- Mae dolydd a grefyddwyd ar gyfer gweithgariad wedi goror yn dychod `Closed` ar unwaith.
- Mae dolydd a grefyddwyd cyn i unrhyw redwr dal gwasanaeth rheoli yn disgwyl nesaf gweithgariad, gan fod hynny y mae craidd rheoli bodoli ac yn gweithredu gorchymynau.
- Mae gwasanaeth rheoli yn cau'r genhedlaeth gyfredol ar ddiwedd gweithgariad ac yn agor genhedlaeth wag newydd, felly mae gorchymynau ardiwr mewn rasio'n cael `Closed` hefyd, yn hytrach na phan byddai ateb.

## Dangos Defnydd

### Rhwydwaith Gwyryddol Personol a Rheolaeth Ddinamig

Gweithredu `Vnet` i broseso data pacell IPv6 o'r craidd, a thros `CtlSink` i ychwanegu a dileu cyfeiriadau, llwybrau neu addasu MTU ar amser-rhediad:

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
    // Sgrifennwch y cyfeiriad IPv6 gwyryddol cychwynnol ar gysylltu.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Ychwanegwch arwydd trwywr yn y lleoliad gwaedlyn olaf, heb orfod symud data llwyth.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Ychwanegwch gyfeiriad, llwybr a addasu MTU unwaith ar y ffedran pacell cyntaf; nid bydd cyfresi dilynol yn ailadrodd galwadau system.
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

Gweler `examples/echo_mock.rs` ar gyfer enghraifft lawn gweithredol.

### Rhedeg Lleol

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

Mae `MockTunPair` yn `itun::mock`, nid ar ail-ecsport gwreiddyn craidd; mae `CtlServer`, `serve_local`, `run_pinned_with_stop` yn cael eu haulio yn uniongyrchol o gwreiddyn `itun`.

### Rhannu Traws Nifer o Rwydweithiau Gwyryddol ar Un Cerrdyn Rhwydwaith

Mae modwl `mux` wedi'i alluog yn rhagosodedig yn defnyddio `ClaimTable` i wirio gwasg blaen a darparu cynnydd rheolaeth lleiaf, trwy `MuxRouter` i rannu stôr llif i'r rhwydwaith gwyryddol cyfatebol:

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
  // Yr drydedd parameter yw MTU y dyluniad ei hun: mae'r rhwydwaith diwethaf a ddatganodd MTU yn defnyddio hyn i'w adfer.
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

Gweler `examples/mux_demo.rs` ar gyfer enghraifft lawn.

## Rhyngwyneb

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

Cylch un dolydd a rhwydwaith gwyryddol ar y craidd cyfredol. Gwirio `Vnet::spec` gall gael ei gorlawn gan bloc pyllgell yn gyntaf, yna cysylltu'r rhwydwaith, cyfuno anfon a derbyn, ar stopio neu gwall gweithredu `on_detach`. Os ffail y cylch mae'n atgoffa cyntaf, os nad mae'n atgoffa methiant gweithredu.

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

Cysylltu â chraidd yn ôl `queue_cnt`, un rhwydwaith gwyryddol bob craidd. Mae `Placement` yn dewis CPU, yn rhagosodi craidd perfformiad ffisegol. Heb gysyniad stop dim ond gwall dyluniad neu oror craidd gwaith gwasga.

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

Yn debyg i `run_pinned`, ond mae pob craidd yn cael ffytur stop; os yw un yn goror, rhwystr stop, ac yn goror gyda `Ok(())`. Bydd nifer y craidd, topoleg a geometreg yn cael eu gwirio cyn agor y dyluniad.

### `CtlServer::new`

Cylch dolydd rheoli dyluniad syncron agored. Rhaid i bob craidd dyluniad fod ag un enghraifft gwasanaeth.

### `CtlServer::handle`

Creu `CtlHandle` sy'n pwyntio at genhedlaeth rheoli gyfredol. Ar ôl diwedd gweithgariad, mae cyflwyno gorchymyn y dolydd yn dychod `Closed`; dolydd a grefyddwyd cyn dechrau gweithgariad yn disgwyl nesaf gweithgariad.

### `CtlServer::ctl`

Bynwyd dolydd dyluniad syncron a dalir gan y gwasanaeth, yn defnyddiol ar gyfer cynllunio cyn rhedeg neu darllen ar ôl rhedeg.

### `CtlHandle`

Gweithredu `CtlSink`, `'static + Send + Sync + Clone`. Mae `submit` yn rhoi `CtlCmd` i dolydd heb wial ac yn goror ar ôl i craidd rheoli ei wneud; dull cyfleus cyfeiriad, llwybr a MTU gan `CtlSink`.

### `stop::ctrl_c`

Disgwyl tro cyntaf Ctrl+C, ar Unix yn disgwyl `SIGTERM` ar yr un pryd. Defnyddia fel ffatri ar gyfer `run_pinned_with_stop` neu ffytur stop ar gyfer `serve_local`. Os na fo cysyniad signalau gweithredol, disgwyl am byth.

### `open_plat`

Agor dyluniad yn ôl y lwyfan targed a dychod `(PlatCtl, Vec<PlatQueue>)`. Bydd Linux yn codi'r rhyngwyneb; bydd macOS yn agor dolydd yn gyntaf ac yna creu wyneb rheoli o'i enw; bydd Windows yn agor neu creu addatwyr a sesiwn Wintun.

### `PlatCtl` / `PlatQueue`

Mathau dolydd rheoli a dolydd lwyfan a ddewiswyd gan gompilio: Linux yw `LinuxTunCtl` / `LinuxTunQueue`, macOS yw `MacTunCtl` / `MacTunQueue`, Windows yw `WinTunCtl` / `WinTunQueue`. Mae'r ddau yn gweithredu `TunCtl` a `TunQueue<Batch = PktBatch>` yn unigol.

### `Error`

Gwallau haen fasad: `Tun(TunError)` yn cyflwyno methiant cymeriad, `Io(std::io::Error)` yn cyflwyno gwall gweithredu neu dyluniad OS.

### `Result`

`Result<T>` yw ail-enw `std::result::Result<T, Error>`, defnyddia gan `serve_local`, `run_pinned` a `run_pinned_with_stop`.

## Nodweddau Opsiynol

- `mux` (rhagosod): ail-ecsport `itun_mux` fel `itun::mux`, gan ddefnyddio un cerdyn i gludo nifer o rwydweithiau gwyryddol.
- `mock`: ail-ecsport `itun_mock` fel `itun::mock`, gan darparu dyluniad prawf heb bwerau. Rhaid i `MockTunPair` gael ei haulio o hyn yn unig.
- `hot`: ail-ecsport `elev` fel y mae; ail-ecsport `hotup` fel `itun::hot`, ail-ecsport `hotup::abi` fel `itun::abi`, ar gyfer codi pwerau, gwasanaethau system, hot-argraffu llyfrgellau dinamig a ffeiliau gweithredol.
- `full`: alluog `mux`, `hot` a `mock` ar yr un pryd.

## Manyledu Arofynnu Perfformiad

${ ./bench/detail.md }

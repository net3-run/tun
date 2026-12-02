# itun

Koka rûyî ya sînyaloka torî ya vîrtûel a IPv6 ya nav-platform li ser [hio](https://atomgit.com/net3/hio).

Ji koda xizmetê cuda kirina rûberên kernelê yên Linux, macOS û Windows veşêre, çerxa werandin-û-şandinê ya girêdayî navzimanê, hêza pakêta navzimanî, kontrola nûser û rê di dema pêkanînê de, û karîgeriya ku sînyalokek torî ya vîrtûel çend torên vîrtûel dihilgirîne, peyda dike.

Ji bo peywandina protokolên tor, tunel û parastinê tenê serbixwe bi vê crate e, ne hewce ye paşpera platformê raster hilbijêrin.

## Lêzkirina Performansê

${ ./bench.md }

## Pêkhateya Modulan

- [itun_trait](https://crates.io/crates/itun_trait): kontrola amûra IPv6, guherîna nûser/rê ya dînamîk, peymana asîmkrî a `TunQueue` û `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` a sifirkirinê ya navzimanî (bi awayê xweş 128 bayta berhevkirî ya serê û 32 bayta berhevkirî ya devê), guhertina IPv6, lêzkirina RFC 1071 û motorê GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): rêza serbixwe ya her navzimanê bi `IFF_MULTI_QUEUE`, barkirina GSO/GRO ya TCP/UDP bi `IFF_VNET_HDR`, kontrola `AF_NETLINK` û `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` bi `recvmsg_x` / `sendmsg_x` ji bo werandin-û-şandina vektorî ya qatî û BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): girtina wingeza bîrê hevpar a Wintun bi IOCP ji bo çavdêriya pakêtan, rêkûpêka `DadTransmits = 0` ya IP Helper.
- [itun_mock](https://crates.io/crates/itun_mock): sînyaloka torî ya simulasyona herdu-alî ya diyarî ya bê-maf.
- [itun_mux](https://crates.io/crates/itun_mux): tabloya lêzkirina têkiliya pêşgirtinê, zêdekirina kêmîna kontrolê û parçekerê qadepêşiya rê ya navzimanî (bi awayê xweş bi taybetmendiya `mux` ve hatine çalak kirin).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): bilindkirina mafan û xizmeta pergalê ya nav-platform, nûvekirina germ a koka dînamîk û pelên çalak bi şopandin û veguhestina asîmkrî ya nifşên kevn (bi taybetmendiya `hot` ve hatine çalak kirin).

Paşpera platformê bi navgoyîna dema kompîlerê `PlatCtl`, `PlatQueue`, `open_plat` tê hilbijartin; ne li rêya pakeyê ne li rêya kontrolê belavkirina `dyn` tune.

## Têkiliya bi hio

Dema pêkanînê, kanîl û destpêkirina nîşanan xweya [hio](https://atomgit.com/net3/hio) ve hatine yekirin, veqandina bloka pakeyan xweya [hio_buf](https://crates.io/crates/hio_buf) ve hatine yekirin.

Ev crate taybetmendiyên `chan` û `signal` yên hio vedike:

- `CtlHandle` kanîla MPMC ya bê-çavkanî û yekîneya bersiva yekcarî ya `hio::chan` bikar tîne da ku fermanên kontrolê ji her navzimanekî bigihîne navzimana amûrê.
- `stop::ctrl_c` şopandina rawestandina yekcarî ya `hio::signal` bikar tîne û li gel paşpera nîşana pêvajoyê heman lîs parve dike.

Paşperên platformê her yek taybetmendiya `watch` vedikin û bi `hio::watch::wait_raw_fd` çavdêriya biderxistina nûnera TUN, sokeka kontrolê an bûyera Wintun dikin, baskirina bêkar nakin.

Koda xizmetê tenê serbixwe bi `itun` e, ne hewce ye raster hilbijêrin an rast bikin paşberên platformê yên hio.

## Awayên Çalakiyê

`run_pinned` `&TunCfg` û girtîyekê ya "torê vîrtûelê li gorî nîşanê çêkirin" distîne; `serve_local` rêza vekirî, rûbera kontrolê, hêza pakeyan û tora vîrtûelê distîne.

### `serve_local`

Hêla niha rêzekê bi tenê digire, werandin û şandin di heman çerxê de têkçûn dibin; guncav e ji bo parastina navzimanî, testê an dîmenan ku dawîkar hêlê bi xwe bi kar tîne.

Kanîla kontrolê li ser heman navzimanê bi hevbeş tê lêtin, lewma fermanên kontrolê yên her cihî an nav navzimanan jî dikarin navzimana kontrolê bixebatîkin, serbixwe bi baskirina periyodîk nîne.

### `run_pinned`

Bi `queue_cnt` ve girêdayî navzimanê çalak dibe. Tora vîrtûel a her navzimanê ji hêla girtiyê ve li gorî nîşanê tê çêkirin; girtî du caran tê dawîkarî: berî vekirina amûrê tenê `Vnet::spec` tê xwendin da ku geometrîya ku naqebije were redkirin, paşê li ser wê navzimanê nîmuna rastîn a çalak tê çêkirin. Fonksiyona çêkirinê nikare çavkaniya xwerû dagir bike, ji ber ku nîmuna lêzkirinê derhal tê dûrxistin.

Têkiliya navbera hejmara rêzan û hejmara navzimanan:

- Dema hejmara rêzan ku paşper vedigere wekî hejmara navzimanan be, her navzimanekî rêzekê bi tenê digire û amûrê raster lêtin dike.
- Dema paşper tenê yek rêz nîşan dide (`utun`, Wintun), navzimana 0 amûrê digire û li gorî harîşa rê pakêtan bi fanout bigihîne navzimanên mayî.
- Dema hejmara rêzan ne wekî hejmara navzimanan e ne 1 e (0, an zêdetirî yekî lê ne wekî hejmara navzimanan) wekî nehatina piştgiriya paşper tê hesibandin, raster xebe raporkirî ye, ne rêzên mayî zorê di nav navzimanên pir de veqetînin.

Klîlê rêyê ya fanout harîşa pênc-tupla yek-alî ye; herdu aliyên heman girêdanê li navzimanên cuda diçin, lewma rewşa her rêya divê bi alî ve were cudakirin.

Dema kanîla rêya fanout tijî be wekî dûxbûna pakêtê ya sînyaloka torî tê destnûsîkirin, navzimana kontrolê nayê rawestandin. Bersiva jorver her qatî zêdetirî `64 - 64/(hejmara navzimanan+1)` dagir dike, ji bo derketina xwe ya vê navzimanê cih dihêle.

Derketina raster, xwedîya fanout û navzimana karê herdu jî bi werandina pakêtan/jêrver bi hevbeş tê baskirin: dema `poll_tun_tx` dirêj `Pending` be hîn jî pakêtan wer digire û bersiva rawestandinê dide; divê betalbar be. Piştî `Ok(0)` wergerandin, divê çavdêriya jiyayîna pakêtê, bersivê an bûyera jêrver bike berî ku carek din baskirî.

### Lêzkirina Geometrîyê

Geometriya bufferê werandinê ji hêla `TunCfg` ve tê diyarkirin, `Vnet::spec` tenê kêmtir dixwaze. Dema berhevkirina serê, berhevkirina devê an MTU ji nirxa rastkirî zêdetir be, `run_pinned` berî vekirina amûrê vê torê red dike û ne bloka ji belengê tenêtir wê bide.

`serve_local` `TunCfg` nayê girtin; vê berhevkirinê berpirsîtiya dawîkare ye.

### Rawestandin û Xebeyên

Dema her navzimanekî bi dawî be (xebe an stop) rawestandina navzimanên mayî belav dike; tevgera raster û fanout wekhev e.

Piştî hemû dawîbûnê xebeya navzimana birînî ya bi nîşana herî biçûk vedigere, ne ya herî zû di demê de; `Closed` tenê wekî rawestgoy e, dema xebeya rastîn hebe ewa xebeya rastîn vedigere.

`run_pinned` bi xwe parametra rawestandinê nîne; çavkaniya stop qet nakome, lewma tenê bi xebeyê dikare bi dawî be. Dema rawestandina paqij hewce be `run_pinned_with_stop` bikar bîne; piştî dawîbûnê her navzimanê `on_detach` a xweş dike û `Ok(())` vedigere.

## Rawestandina Nerm

`run_pinned_with_stop` fîlîkekê ya rawestandinê distîne. Fîlık her navzimanekî carekî tê dawîkarî, lê dema **her futureyekî** kome be, runner bûyera rawestandinê ji navzimanên mayî belav dike; destûra veqetandî ya `Notify::notify_one` têr e ji bo pêwendîna "hîn nehatine poll", lê `notify_waiters` dema çavdêrên bê tune be bûyeran winda dike.

`itun::stop::ctrl_c` dema yekem Ctrl+C de kome, li Unixê heman demê bersiva `SIGTERM` jî dide. Divê di yekem pollê di nav dema pêkanîna hio de were rastkirin; paşperên ku nikaribin nîşanê rast bikin futureyê bêdawî rawestînin, bi vî awayî amûrê çalak digirin, ne xebata nîşanê ya winda bide rawestandina bête.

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
  // Fîlık her navzimanekî carekî tê dawîkarî; dema her futureyekî kome be hemû navzimanan rawestîne.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Rûbera kontrolê tenê li ser navzimana ku destnûsa kontrolê digire heye. Ew navziman fermanan heta ku `on_detach` ya navzimanên mayî bi dawî be destnûs dike; çavdêriya girtina poertê 5 çerxevîn sînor e, lewma her navziman dikare di detach de nûser û rêyên paqij bike. Lê wergerandina dawîkarî hîn jî serbixwe bi wê yekê ye ku futureyên her navzimanê bi dawî bibin; dema tora xwe qet na vegere nayê zorî betal kirin.

`serve_local` heman awayê futureya `stop` qebûl dike. Nûmuneya temamîn a rawestandina simulasyona cihê her di `examples/ctrl_c.rs` de heye.

Dema di çerxa nûvekirinê de baskirin hewce be bêyî çavdêriya future, lîsa `CtrlC` ya [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) bikar bîne:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Di nav dema pêkanîna hio de Ctrl+C û SIGTERM ya Unixê rast bike.
  if !sig.watch_shutdown() {
    // Hêla niha di nav dema pêkanîna hio de nîne, nîşan nehatiye rastkirin.
    return;
  }
  loop {
    // Yek çarçoveke nûvekirinê; her çarçovekê carekê xwendina atomî dike, future çênakin.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` û `hio_ctrl_c` heman paşpera nîşanan parve dikin. Heta ku `watch` / `watch_shutdown` neyên dawîkarî, lîsa xwe destnûsera pêvajoyê nazastîne û bandora global çênakin.

## Kontrola Dînamîk

Her deriyekî `CtlHandle` ya kopîbar dibexe tora vîrtûel. Karên jêrver dikarin di nav dema çalakiya amûrê de nûser û rêyên vîrtûel ên IPv6 zêde an jê bigirin, an MTU biguherînin.

Destnûs fermanekê dide û çavdêriya navzimana kontrolê dike ku wê bide destnûsî: di tevahî de bê-çavkanî, fermana xwe tê guhestin ne kopîkirin, rêz tenê dema mezinbûnê tê veqandin.

- Destnûsa ji bo çalakiyekê qatî çêkirî derhal `Closed` vedigere.
- Destnûsa ku dema hîn runner xizmeta kontrolê nagire tê çêkirin çavdêriya çalakiya jiyayî dike, ji ber ku ew dema navzimana kontrolê heye û fermanan destnûs dike ye.
- Xizmeta kontrolê dema çalakiyê bi dawî dibe nifşa niha digire û nifşa nû ya vala vedike, lewma danîna dereng di pênaseyê de jî `Closed` distîne, ne ku qet bersiv nade.

## Nîşandana Bikaranînê

### Tora Vîrtûel a Xwerû û Kontrola Dînamîk

`Vnet` bi kar bîne da ku pakêtên IPv6 yên ji kernelê destnûs bike, û bi `CtlSink` di dema pêkanînê de nûser, rê an MTU zêde/jê bike an biguherîne:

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
    // Dema girêdanê nûsera destpêka vîrtûel a IPv6 binivîse.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Nîşana pakêtkirinê di devê berhevkirî de li cihê xwe zêde bike, ne hewce ye daneyên baskar werin veguhestin.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Dema pakêta yekem nûser, rê û MTU carekî zêde bike; qatên paşîn dawîxistinên pergalê dubare nakin.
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

Nûmuneya temamîn a çalakî `examples/echo_mock.rs` de ye.

### Çalakiya Cihê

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

`MockTunPair` li `itun::mock` de ye, li kokê crate nayê derguhêzandin; `CtlServer`, `serve_local`, `run_pinned_with_stop` raster ji kokê `itun` têne mebestandin.

### Parvekirina Hevpariya Çend Torên Vîrtûel li ser Sînyalokekê Torî

Modûla `mux` a bi awayê xweş ve hate çalak kirin `ClaimTable` bikar tîne da ku têkiliya pêşgirtinê lêz bike û zêdekirina kêmîna kontrolê bide, bi `MuxRouter` li gorî qadepêşiya rê li tora vîrtûel a têkilî belav dike:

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
  // Sêyem parametra MTU ya xwe ya amûrê ye: dema dawiya tora ku MTU daxwaz kir derkeve, bi wê vegerîne.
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

Nûmuneya temamîn `examples/mux_demo.rs` de ye.

## Rûber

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

Li navzimana niha rêzekê û tora vîrtûelê lêtin. Pêşî lêz bike ku `Vnet::spec` dikare ji bloka hêzê were hilgirtin, paşê torê bike girê, werandin û şandina têkçûyî, piştî rawestandinê an xebeyê `on_detach` bide destnûsî. Xebeya çerxê pêşî tê raporkirin, neyên raporkirina birînîna.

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

Bi `queue_cnt` ve girêdayî navzimanê çalak dibe, her navzimanekî yek tora vîrtûel. `Placement` CPUyê dihewîne, bi awayê xweş navzimanên performansê fîzîkî yên pêşiyê. Dema çavkaniya rawestandinê tune be tenê dema xebeya amûrê an dawîbûna navzimana fanout karê de dikare vegere.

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

Wekî `run_pinned` e, lê her navzimanekî futureyekî rawestandinê distîne; her komekirin belavkirina rawestandinê dike û bi `Ok(())` diqede. Hejmara navzimanan, topoloçî û geometrî berî vekirina amûrê têne lêzkirin.

### `CtlServer::new`

Destnûsa kontrolê amûrê hember a vekirî pêçîn. Her navzimana amûrê divê tenê yek nîmuna xizmetê hebe.

### `CtlServer::handle`

`CtlHandle` ya nîşanda nifşa kontrolê ya niha çê bike. Piştî dawîbûna çalakiyê ew destnûs fermanê bide û `Closed` vegere; destnûsa berî destpêka çalakiyê çêkirî çavdêriya çalakiya jiyayî dike.

### `CtlServer::ctl`

Destnûsa amûrê hember a ku xizmet digire bixe; dikare ji rastkirina berî çalakiyê an xwendina paş-çalakiyê were bikaranîn.

### `CtlHandle`

`CtlSink` bi kar bîne, `'static + Send + Sync + Clone`。`submit` `CtlCmd` dixe rêza bê-çavkanî û piştî navzimana kontrolê wê bide destnûsî temam dike; rêyên lezgîn ji nûser, rê û MTU ji hêla `CtlSink` ve tên peydakirin.

### `stop::ctrl_c`

Çavdêriya yekem Ctrl+C dike, li Unixê heman demê çavdêriya `SIGTERM` jî dike. Wekî fîlık ji `run_pinned_with_stop` an futureya stop ji `serve_local` bikar bîne. Dema paşpera nîşana bikarhênar tune be bêdawî rawestîne.

### `open_plat`

Amûrê li gorî platforma armancê veke û `(PlatCtl, Vec<PlatQueue>)` vegere. Linux rûberê dalişîne; macOS pêşî rêzê vedike û paşê bi navê wî rûbera kontrolê çêdike; Windows adaptera û seansa Wintun vedike an çêdike.

### `PlatCtl` / `PlatQueue`

Cûreyên destnûsa kontrolê û rêzê ya platformê ya bi awayê kompîlerê hilbijartî: Linux wekî `LinuxTunCtl` / `LinuxTunQueue`, macOS wekî `MacTunCtl` / `MacTunQueue`, Windows wekî `WinTunCtl` / `WinTunQueue`. Her yek cuda `TunCtl` û `TunQueue<Batch = PktBatch>` bi kar tîne.

### `Error`

Xebeya qata rûyî: `Tun(TunError)` birînîna peymana parastinê vedigere, `Io(std::io::Error)` birînîna pergalê ya dema pêkanînê an amûrê vedigere.

### `Result`

`Result<T>` navgoyîna `std::result::Result<T, Error>` ye; `serve_local`, `run_pinned` û `run_pinned_with_stop` wê bikar tînin.

## Taybetmendiyên Vebijêrkî

- `mux` (bi awayê xweş): `itun_mux` wekî `itun::mux` derguhêze, sînyalokek torî çend torên vîrtûel dihilgirîne.
- `mock`: `itun_mock` wekî `itun::mock` derguhêze, amûra testê ya bê-mafê bide. `MockTunPair` tenê ji vir dikare were mebestandin.
- `hot`: `elev` wekî xwe derguhêze; `hotup` wekî `itun::hot` derguhêze, `hotup::abi` wekî `itun::abi` derguhêze, ji bo bilindkirina mafan, xizmeta pergalê, koka dînamîk û nûvekirina germ a pelên çalak.
- `full`: hema hema `mux`, `hot` û `mock` çalak bike.

## Hûrguliyên Lêzkirina Performansê

${ ./bench/detail.md }

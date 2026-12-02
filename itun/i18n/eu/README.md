# itun

[hio](https://atomgit.com/net3/hio)-n oinarritutako plataforma anitzeko IPv6 sare-txartel birtualerako fatxada-liburutegia.

Aplikazio-kodeari Linux, macOS eta Windows-eko kernel-interfazeen ezberdintasunak ezkutatzen dizkio, eta nukleora lotutako bidalketa-jasoketa begizta, nukleo bakarreko pakete-putzua, exekuzio-denborako helbide eta bide kontrola eta sare-txartel birtual bakar batean sare birtual anitz eramateko gaitasuna eskaintzen ditu.

Sarea, tunelak eta garraio-protokoloak inplementatzeko crate honen mendean egotea besterik ez da behar; ez da plataforma-backend-a zuzenean aukeratu behar.

## Errendimenduaren ebaluazioa

${ ./bench.md }

## Moduluen egitura

- [itun_trait](https://crates.io/crates/itun_trait)：IPv6 gailuen kontrola, helbide/bide aldaketa dinamikoak eta `TunQueue` eta `Vnet` kontratu asinkronoak.
- [itun_pkt](https://crates.io/crates/itun_pkt)：zeroz betetzerik gabeko nukleo bakarreko `PktPool` (lehenespenez 128 byte-ko buru-erreserba eta 32 byte-ko isats-erreserba), IPv6 analisia eta iragazketa, RFC 1071 kontrol-batura eta GRO/GSO motorra.
- [itun_linux](https://crates.io/crates/itun_linux)：`IFF_MULTI_QUEUE` nukleo bakoitzeko ilara independenteak, `IFF_VNET_HDR` TCP/UDP GSO/GRO deskarga, `AF_NETLINK` kontrola eta `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` eta `recvmsg_x` / `sendmsg_x` erabiliz sortako bidalketa-jasoketa bektorizatua eta BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win)：Wintun-eko memoria partekatuko eraztuna IOCPra lotuta paketeen zain egoteko; IP Helper bidez `DadTransmits = 0` konfiguratzen da.
- [itun_mock](https://crates.io/crates/itun_mock)：pribilegiorik gabeko sare-txartel simulatu bidirekzional determinista.
- [itun_mux](https://crates.io/crates/itun_mux)：aurrizkien gainjartzea baliozkotzen duen taula, kontrol-inkrementu minimoak eta nukleo bakarreko fluxu-cache demultiplexorea (lehenespenez `mux` eginbidearekin gaituta).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：plataforma anitzeko baimen-igoera eta sistemako zerbitzuak, liburutegi dinamikoen eta exekutagarrien berritze beroen gainbegiratzea eta bertsio zaharren berreskuratze asinkronoa (`hot` eginbidearekin gaituta).

Plataforma-backend-a konpilazio-garaiko `PlatCtl`, `PlatQueue` eta `open_plat` alias bidez aukeratzen da; ez pakete-bidean ez kontrol-bidean ez dago `dyn` banaketarik.

## hio-rekin duen harremana

Exekuzio-motorra, kanalak eta seinaleen kudeaketa dagoeneko [hio](https://atomgit.com/net3/hio)-n bateratu dira, eta pakete-blokeen esleipena [hio_buf](https://crates.io/crates/hio_buf)-n bateratu da.

Crate honek hio-ren `chan` eta `signal` eginbideak gaitzen ditu:

- `CtlHandle`-ek `hio::chan`-en blokeorik gabeko MPMC kanala eta erantzun bakarreko gelaxka erabiltzen ditu, kontrol-aginduak edozein nukleotik gailuaren nukleora bidaltzeko.
- `stop::ctrl_c`-k `hio::signal`-en itzaltze-behaketa bakuna erabiltzen du, eta prozesuaren seinale-backend-arekin latch bera partekatzen du.

Plataforma-backend bakoitzak `watch` eginbidea gaitzen du eta `hio::watch::wait_raw_fd` erabiltzen du TUN deskriptorea, kontrol-socket-a edo Wintun gertaera prest egon arte itxaroteko, polling hutsik egin gabe.

Aplikazio-kodeak `itun`-en mendean baino ez dago; ez du hio-ren plataforma-driverrak zuzenean aukeratu edo konfiguratu behar.

## Exekutze-modua

`run_pinned`-ek `&TunCfg` bat eta “indizearen arabera sare birtuala sortzen duen” itxiera bat jasotzen ditu; `serve_local`-ek dagoeneko irekitako ilarak, kontrol-planoa, pakete-putzua eta sare birtual bat jasotzen ditu.

### `serve_local`

Uneko hariak ilara bat esklusiboki du; bidalketa eta jasoketa txanda berean txartatzen dira, eta nukleo bakarreko birbideratzerako, probetarako edo deitzaileak berak hariak kudeatzen dituen kasuetarako egokia da.

Kontrol-kanala nukleo berean aldi berean gidatzen denez, lokalki zein nukleoartean bidalitako kontrol-aginduek kontrol-nukleoa esna dezakete, eta ez dago aldizkako polling-aren mende.

### `run_pinned`

`queue_cnt`-ren arabera nukleoetara lotuta exekutatzen da. Nukleo bakoitzeko sare birtuala itxierak indizearen arabera sortzen du; itxiera bi aldiz deituko da: gailua ireki aurretik `Vnet::spec` soilik irakurtzen da, kabitu ezin den geometria baztertzeko, eta gero nukleo horretan benetan exekutatuko den instantzia sortzen da. Eraikitzaileak ezin ditu baliabide esklusiborik okupatu, zundaketa-instantzia berehala baztertzen delako.

Ilara-kopuruaren eta nukleo-kopuruaren arteko korrespondentzia:

- Backend-ak itzultzen duen ilara-kopurua nukleo-kopuruaren berdina denean, nukleo bakoitzak ilara bat esklusiboki du eta gailua zuzenean gidatzen du.
- Backend-ak ilara bakarra eskaintzen duenean (`utun`, Wintun), 0. nukleoak gailua du eta fluxuaren hash-aren arabera gainerako nukleoetara banatzen ditu paketeak.
- Ilara-kopurua ez nukleo-kopurua ez 1 denean (0, edo bat baino gehiago baina nukleo-kopurua ez denean), backend-ak onartzen ez duen konfigurazio gisa tratatzen da eta zuzenean errorea ematen da, gainerako ilarak nukleo askoren artean indarrez banatu ordez.

Banaketa-bidearen gakoa norabide bakarreko bost-tuplaren hash-a da; konexio beraren bi norabideak nukleo desberdinetara joango dira eta, beraz, fluxu bakoitzaren egoera norabidearen arabera bereizi behar da.

Banaketa-estekaren kanala beteta dagoenean, sare-txartel batek egingo lukeen bezala paketeak galtzen dira, kontrol-nukleoa blokeatu gabe. Igoerako erantzunek sorta bakoitzeko gehienez `64 - 64/(nukleo-kopurua+1)` inguru okupatzen dute, nukleo honen bere irteerarako lekua uzteko.

Zuzeneko kudeaketaren, banaketa-jabearen eta lan-nukleoen irteerak pakete-jasoketa eta behera-noranzkoarekin aldi berean polling bidez kudeatzen dira: `poll_tun_tx` denbora luzez `Pending` egon arren, paketeak jaso eta itzaltzei erantzun ahal izango zaie; ezeztatzeko modukoa izan behar du. `Ok(0)` itzuli ondoren, hurrengo pakete-jasoketa, erantzun edo behera-noranzko gertaera arte itxaron behar da berriro polling egin aurretik.

### Geometriaren balidazioa

Jasotako paketeen bufferraren geometria `TunCfg`-k zehazten du, eta `Vnet::spec`-ek eskaera txikiagoa baino ezin du egin. Buru-erreserba, isats-erreserba edo MTUa konfiguratutako balioa baino handiagoa denean, `run_pinned`-ek sarea gailua ireki aurretik baztertzen du eta ez dio aitortutakoa baino bloke estuagorik emango.

`serve_local`-ek ez du `TunCfg` atzitzen; konparazio hori deitzailearen ardura da.

### Itzaltzea eta erroreak

Nukleo edozein amaitzen denean (erroreagatik edo stop dela eta), gelditzeko seinalea gainerako nukleo guztiei broadcast egiten zaie; zuzeneko eta banaketako portaera berbera da.

Dena amaitu ondoren, indizerik txikiena duen nukleo huts egilearen errorea itzultzen da, denboran lehenik gertatu dena ordez; `Closed` erreserban baino ez da erabiltzen, eta benetako errorerik dagoenean errore hori itzultzen da.

`run_pinned`-ek berak ez du itzaltze-parametrorik; stop iturria inoiz ez da amaitzen eta, beraz, errore bidez soilik amitu daiteke. Itzaltze garbia behar denean, erabili `run_pinned_with_stop`; amaitu ondoren, nukleo bakoitzak `on_detach` normala exekutatzen du eta `Ok(())` itzultzen da.

## Itzaltze ordenatua

`run_pinned_with_stop`-ek itzaltze-fabrika bat jasotzen du. Fabrika nukleo bakoitzeko behin deitzen da, baina **edozein** future amaitu bezain laster, runner-ak gelditzeko gertaera gainerako nukleoei broadcast egiten die; `Notify::notify_one`-en gordetako baimenak “oraindik poll ez den” leihoa estaltzeko nahikoa da, eta `notify_waiters`-ek itxaroten ari denik ez dagoenean gertaera galtzen du.

`itun::stop::ctrl_c` lehen Ctrl+Crekin amaitzen da eta Unixen `SIGTERM`eri ere erantzuten dio. hio exekuzio-motorraren barruan lehen aldiz poll egin behar da aktibatzeko; seinalea aktibatu ezin duen backend-ak future-a betiko etenda utziko du, gailua martxan mantenduz, seinale-azpiegitura falta isileko itzaltze bihurtu beharrean.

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
  // Fabrika nukleo bakoitzeko behin deitzen da; edozein future amaitzean nukleo guztiak geldituko dira.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Kontrol-planoa kontrol-heldulekua duen nukleoan baino ez dago. Nukleo horrek komandoak prozesatzen jarraituko du gainerako nukleoen `on_detach` amaitu arte; ataka itxi arte itxaroteak 5 segundoko gehienezko muga du eta, beraz, nukleo guztiek helbideak eta bideak garbitu ditzakete detach barruan. Hala ere, deia itzultzea nukleo bakoitzaren future-a amaitzen denaren mende dago oraindik, eta sareak berak inoiz itzultzen ez denean ez da behartuta ezeztatzen.

`serve_local`-ek ere `stop` future bat onartzen du. Simulazio lokalaren itzaltze osoaren adibidea `examples/ctrl_c.rs`-n dago.

Future baten zain egin beharrean errendatze-begiztan polling egin behar denean, erabili [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)-ren `CtrlC` latch-a:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Aktibatu Ctrl+C eta Unix SIGTERM hio exekuzio-motorraren barruan.
  if !sig.watch_shutdown() {
    // Uneko haria ez dago hio exekuzio-motorraren barruan; seinaleak ez daude aktibatuta.
    return;
  }
  loop {
    // Errendatu fotograma bat; fotogramako irakurketa atomiko bat baino ez da egiten, futurerik sortu gabe.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c`-k eta `hio_ctrl_c`-k seinale-backend bera partekatzen dute. `watch` / `watch_shutdown` deitzen ez den bitartean, latch-a edukitzeak berez ez du prozesu-manegatzailea instalatzen eta ez du albo-efektu globalik sortzen.

## Kontrol dinamikoa

Sarrera bakoitzak klonatzeko moduko `CtlHandle` bat ematen dio sare birtualari. Beheragoko atazek IPv6 helbide eta bide birtualak gehitu edo kendu, edo MTUa doitzea ahal dute gailua martxan dagoen bitartean.

Heldul-lekuak agindu bat bidaltzen du eta kontrol-nukleoak aplikatzen duenaren zain egoten da: prozesu osoa blokeorik gabekoa da, agindua bera mugitzen da kopiatu beharrean, eta ilarak handitzean baino ez du memoria esleitzen.

- Amaitu den exekuzio baterako sortutako heldulekuek berehala `Closed` itzultzen dute.
- Oraindik runner-ik kontrol-zerbitzua ez duenean sortutako heldulekuek hurrengo exekuzioaren zain egongo dira, kontrol-nukleoa orduan existitzen eta aginduak prozesatzen hasten delako.
- Kontrol-zerbitzuak exekuzioa amaitzean uneko belaunaldia ixten du eta belaunaldi berri hutsa irekitzen du; horrela, lasterketan berandu iristen diren bidalketek ere `Closed` jasoko dute eta ez dira erantzunik gabe geratuko.

## Erabilera-adibidea

### Sare birtual pertsonalizatua eta kontrol dinamikoa

Inplementatu `Vnet` kernel-etik datorren IPv6 paketeak prozesatzeko eta erabili `CtlSink` exekuzio-denboran helbideak eta bideak gehitu edo kentzeko, edo MTUa doitzeko:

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
    // Muntatzean hasierako IPv6 helbide birtuala idazten da.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Enkapsulamendu-marka erreserbatutako isatsean bertan gehitzen da, karga-datuak mugitu beharrik gabe.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Lehen paketearekin helbideak eta bideak behin gehitzen dira eta MTUa doitzen da; hurrengo sortetan ez dira sistemako deiak errepikatzen.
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

Adibide exekutagarri osoa `examples/echo_mock.rs`-n dago.

### Exekuzio lokala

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

`MockTunPair` `itun::mock`-en dago eta ez da crate-erroan berriz esportatzen; `CtlServer`, `serve_local` eta `run_pinned_with_stop`, berriz, zuzenean `itun` errotik inporta daitezke.

### Sare birtual anitzak sare-txartel bakarra partekatzea eta demultiplexatzea

Lehenespenez gaitutako `mux` moduluak `ClaimTable` erabiltzen du aurrizkien gainjartzeak baliozkotzeko eta kontrol-inkrementu minimoak aplikatzeko, eta `MuxRouter` bidez fluxuaren cache arabera dagokion sare birtualera banatzeko:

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
  // Hirugarren parametroa gailuaren MTUa da: MTUa deklaratzen duen azken sarea aldentzean, berrezartzeko erabiltzen da.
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

Adibide osoa `examples/mux_demo.rs`-n dago.

## Interfazeak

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

Uneko nukleoan ilara bat eta sare birtual bat gidatzen ditu. Lehenik `Vnet::spec` putzu-blokeek koadra dezaketela egiaztatzen du, gero sarea muntatzen du, bidalketa eta jasoketa txartatzen ditu eta gelditzean edo errore bat gertatzean `on_detach` exekutatzen du. Begiztaren hutsegitea lehenetsita jakinarazten du; bestela, desmuntatze-hutsegitea jakinarazten du.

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

`queue_cnt`-ren arabera nukleoetara lotuta exekutatzen da, nukleo bakoitzeko sare birtual batekin. `Placement`-ek CPUa aukeratzen du eta lehenespenez errendimendu handiko nukleo fisikoei lehentasuna ematen die. Itzaltze-iturririk ez dagoenean, gailuaren errore batekin edo banaketako lan-nukleo bat amaitzean baino ez da itzul daiteke.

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

`run_pinned`-en berdina da, baina nukleo bakoitzak itzaltzeko future bat jasotzen du; edozein amaitzean gelditzeko broadcast egiten da eta `Ok(())` itzultzen da. Nukleo-kopurua, topologia eta geometria gailua ireki aurretik egiaztatzen dira.

### `CtlServer::new`

Dagoeneko irekita dagoen gailuaren kontrol-helduleku sinkronoa biltzen du. Gailu-nukleo bakoitzeko zerbitzu-instantzia bakarra egon behar da.

### `CtlServer::handle`

Uneko kontrol-belaunaldira zuzendutako `CtlHandle` bat sortzen du. Exekuzioa amaitu ondoren, helduleku horrek aginduak bidaltzean `Closed` itzultzen du; exekuzioa hasi aurretik sortutako heldulekuek hurrengo exekuzioaren zain egiten dute.

### `CtlServer::ctl`

Zerbitzuak dituen gailu-helduleku sinkronoaren mailegua; exekuzio aurretik konfiguratzeko edo ondoren berriro irakurtzeko erabil daiteke.

### `CtlHandle`

`CtlSink` inplementatzen du, `'static + Send + Sync + Clone`. `submit`-ek `CtlCmd` blokeorik gabeko ilarara bidaltzen du eta kontrol-nukleoan aplikatu ondoren amaitzen da; helbideen, bideen eta MTUaren metodo laburrak `CtlSink`-ek eskaintzen ditu.

### `stop::ctrl_c`

Lehen Ctrl+Cren zain egiten du eta Unixen `SIGTERM`eren zain ere. `run_pinned_with_stop`-en fabrika gisa edo `serve_local`-en stop future gisa erabiltzen da. Seinale-backend erabilgarririk ez dagoenean betiko etenda geratzen da.

### `open_plat`

Helburu-plataformaren arabera gailua irekitzen du eta `(PlatCtl, Vec<PlatQueue>)` itzultzen du. Linuxek interfazea aktibatzen du; macOSek lehenik ilarak irekitzen ditu eta gero haien izenetik kontrol-planoa ezartzen du; Windows-ek Wintun moldagailua eta saioa irekitzen edo sortzen ditu.

### `PlatCtl` / `PlatQueue`

Konpilazioan aukeratutako plataforma-kontrolaren helduleku eta ilara motak: Linuxen `LinuxTunCtl` / `LinuxTunQueue`, macOSen `MacTunCtl` / `MacTunQueue` eta Windowsen `WinTunCtl` / `WinTunQueue`. Bi mota horiek `TunCtl` eta `TunQueue<Batch = PktBatch>` inplementatzen dute, hurrenez hurren.

### `Error`

Fatxada-geruzako erroreak: `Tun(TunError)` kontratu-hutsegiteak birbidaltzen ditu eta `Io(std::io::Error)` exekuzio-motorraren edo gailuaren sistema eragileko hutsegiteak birbidaltzen ditu.

### `Result`

`Result<T>` `std::result::Result<T, Error>`-ren alias-a da eta `serve_local`, `run_pinned` eta `run_pinned_with_stop`-ek erabiltzen dute.

## Aukerako eginbideak

- `mux` (lehenespenez)： `itun_mux` `itun::mux` gisa berriz esportatzen du, sare-txartel bakar batean sare birtual anitz eramateko.
- `mock`： `itun_mock` `itun::mock` gisa berriz esportatzen du eta pribilegiorik gabeko proba-gailua eskaintzen du. `MockTunPair` hemendik soilik inporta daiteke.
- `hot`： `elev` horrelaxe berriz esportatzen du; `hotup` `itun::hot` gisa eta `hotup::abi` `itun::abi` gisa berriz esportatzen ditu, baimen-igoerarako, sistemako zerbitzuentzako eta liburutegi dinamikoen eta exekutagarrien berritze berorako.
- `full`： `mux`, `hot` eta `mock` aldi berean gaitzen ditu.

## Errendimenduaren ebaluazioaren xehetasunak

${ ./bench/detail.md }

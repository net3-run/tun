# itun

Librari fasade për ndërfaqe virtuale IPv6 të rrjetit me kalim në platforma, e bazuar në [hio](https://atomgit.com/net3/hio).

Vetonte kodit të biznesit dallimet e ndërfaqeve bërthamore midis Linux, macOS dhe Windows; ofron cikle TX/RX të lidhura me bërthorën, pamje paketash për një bërthorë, kontroll të adresave dhe rrugëve në kohë ekzekutimi, si dhe aftësinë që një NIC virtuale të mbajë shumë rrjete virtuale。

Zbatimet që mbulojnë protokole rrjeti, tuneli dhe transporti duhet të varur vetëm nga ky crate, pa zgjedhur drejtpërdrejt backend platforme.

## Vlerësim i performancës

${ ./bench.md }

## Struktura modulare

- [itun_trait](https://crates.io/crates/itun_trait): kontroll i pajiseve IPv6, ndryshime dinamike adresash/rrugësh, kontrata asinkrone `TunQueue` dhe `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` me zero-copy për një bërthorë (rezervim default 128 bajte krye dhe 32 bajte fund), analizë/filtrim IPv6, shuma e kontrollit RFC 1071 dhe motor GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): radha të pavarura për secilën bërthorë me `IFF_MULTI_QUEUE`, offload TCP/UDP GSO/GRO me `IFF_VNET_HDR`, kontroll `AF_NETLINK` dhe `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` me `recvmsg_x` / `sendmsg_x` për TX/RX vektorial në lote dhe BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): unazë e memorisë së ndarur Wintun e lidhur me IOCP për pritje pakrash, IP Helper me konfigurim `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): NIC simullimi bidirektionale me përcaktueshmëri pa privilegje.
- [itun_mux](https://crates.io/crates/itun_mux): tabelë verifikimi mbivendosje prefiksesh, delta kontrolle minimale dhe shpërthyes me cache rrjedhjesh për një bërthorë (aktivizohet default me veçorinë `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): ngjeshje privilegjesh dhe shërbime sisteme me kalim në platforma, mbikëqyrje përditësimi në nxehtë të librarisë dinamike dhe skedarëve ekzekutues si dhe rikthyerje asinkrone e versioneve të vjetra (aktivizohet me veçorinë `hot`).

Backendet e platformave zgjidhen me aliase kompilimi `PlatCtl`, `PlatQueue`, `open_plat`; as rruga e pakrave as rruga e kontrollit përdorin shpërndarje `dyn`.

## Marrëdhënia me hio

Runtime, kanale dhe trajtimi i sinjalit janë unifikuar në [hio](https://atomgit.com/net3/hio); ndarja e bllokeve të pakrave është unifikuar në [hio_buf](https://crates.io/crates/hio_buf).

Ky crate aktivizon veçoritë `chan` dhe `signal` të hio:

- `CtlHandle` përdor kanale MPMC pa kyç dhe njësi përgjigjeje one-shot nga `hio::chan` për të dërgur urdhrat e kontrollit nga çdo bërthorë te bërthora e pajises.
- `stop::ctrl_c` përdor vëzhgim ndalimi one-shot nga `hio::signal`, duke ndarë të njëjtin latch me backend-in e sinjaleve të procesit.

Çdo backend platforme aktivizon veçorinë `watch`, duke përdorur `hio::watch::wait_raw_fd` për të pritur gatishmërinë e deskriptorit TUN, soketit të kontrollit ose ngjarjes Wintun, pa ankim pollimi.

Kodi i biznesit varet vetëm nga `itun`, pa nevojë të zgjedhësh ose konfigurosh drejtpërdrejt drivert e platformës së hio。

## Mënyrat e ekzekutimit

`run_pinned` merr `&TunCfg` dhe një closure që "krijojë rrjet virtual sipas indezit"; `serve_local` merr radha të hapura, planin e kontrollit, pakun e pakrave dhe një rrjet virtual.

### `serve_local`

Thread-i aktual zotën një radhë në mënyrë ekskluzive; TX/RX ndërrin në të njëjhtën rrugë. E përshtatshme për transpozicion me një bërthorë, testim ose skenarë ku thirrësi menaxhon thread-et vetë.

Kanali i kontrollit drejtohet konkuremt në të njëjtin bërthorë, prandaj urdhrat e kontrollit të dërguar lokalisht ose cross-core mund ta zgjojnë bërthorën e kontrollit pa u varur nga pollimi me orar.

### `run_pinned`

Ekzekutohet e lidhur sipas `queue_cnt`. Rrjeti virtual i secilës bërthorë krijohet nga closure sipas indezit; closure thithet dy herë: para hapjesë së pajises lexohet vetëm `Vnet::spec` për t'ia refuzuar gjeometritë që nuk iu përshtaten, pastaj krijohet instanca reale e ekzekutimit në atë bërthorë. Konstruktori s'mund të zotërojë burime ekskluzive, pasi instanca e sondimit hedhet menjëherë.

Korrespondenca midis numrit të radhave dhe numrit të bërthorave:

- Kur numri i radhave kthyer nga backend barazohet me numrin e bërthorave, çdo bërthorë zotën një radhë ekskluzive dhe drejton pajisën direkt.
- Kur backend-i ofron vetëm një radhë (`utun`, Wintun), bërthora 0 mbajti pajisën dhe shpërndan paksat te bërthorat e tjera sipas hash-it të rrjedhjes.
- Numeri i radhave që nuk është as numri i bërthorave as 1 (0, ose më shumë se një por jo i barabartë me numrin e bërthorave) konsiderohet i pakëtësishëm nga backend-i dhe raportohet si gabim, jo se radhat e mbetura dërpiten dhunshëm në shumë bërthora.

Çelësi i rrugës për shpërndarje është hash i njëdrejtë 5-tuple; dy drejtimet e të njëjtës lidhje bie në bërthora të ndryshme, prandaj gjendja për çdo rrjedhje duhet të ndahet sipas drejtimit.

Kur kanali i rrugës së shpërndarjes plotësohet, paksat trajtohen si humbje në nivel NIC, pa bllokuar bërthorën e kontrollit. Përgjigjet e lartës zënë deri në `64 - 64/(numri_e_bërthorave+1)` për lot, duke lënë hapësirë për dalje-në e vetë bërthorës。

Dalja e lidhjes direkte, owner-i i shpërndarjes dhe bërthorat e punës poll-ohet konkuremt me RX/dyshore: kur `poll_tun_tx` qëndron `Pending` për kohë të gjatë, marrja pakrash dhe përgjigja e ndalimit vazhdojnë të funksionojnë; ai duhet të jetë anulueshëm. Pas kthimit `Ok(0)`, ripollimi pret ngjarjen tjetër të marrjes, përgjigjes ose dyshores.

### Verifikim gjeometrie

Gjeometria e buferit RX përcaktohet nga `TunCfg`; `Vnet::spec` mund të kërkojë vetëm më pak. Kur rezervimi i kryesë, rezervimi i fundit ose MTU tejkalojnë vlerat e konfigurimit, `run_pinned` e refuzon atë rrjet para hapjesë së pajises, pa ia dhënë blloke më të ngushta se ato të premtuara.

`serve_local` nuk ka qasje te `TunCfg`; kjo krahasim është përgjegjësi e thirrësit.

### Ndanim dhe gabime

Përfundimi i çdo bërthore (gabim ose stop) shpërndan ndalimin te bërthorat e mbetura; sjellja është e njëjtë për lidhje direkte dhe shpërndarje.

Pas përfundimit të të gjithëve, kthehet gabimi i bërthorës dështuese me indeksin më të vogël, jo ajo më e hershja në kohë; `Closed` shërben vetëm si rrugë e dytë — kur ekziston gabim real, kthehet gabimi real.

`run_pinned` vetë nuk merr parametër ndalimi; burimi i stopit kurrë s'mbaron, prandaj mund të përfundojë vetëm me gabim. Për ndalim të pastër, përdor `run_pinned_with_stop`; pas përfundimit çdo bërthorë ndjek `on_detach` normal dhe kthen `Ok(())`.

## Ndalm i butë

`run_pinned_with_stop` merr një fabrikë ndalimi. Fabrika thërrilet një herë për bërthorë, por sapo **një** future të përfundojë, runner-i e transmeton ngjarjen e ndalimit te bërthorat e tjera; leja e ruajtur e `Notify::notify_one` mjafton për të mbuluar dritaren "endërsjellëse poll", ndërsa `notify_waiters` i humbet ngjarjet kur nuk ka pritës.

`itun::stop::ctrl_c` përfundon te Ctrl+C e parë; në Unix përgjigjet gjithashtu te `SIGTERM`. Ai duhet të poll-ohet për herë të parë brenda runtime-it të hio për t'u armatosur; backendet që s'mund të armatojnë sinjale do ta lënë future-n varur përgjithmonë, duke mbajtur pajisën në punë, jo duke bërë ndalim të heshtur mungesë të infrastrukturës së sinjalit.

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
  // Fabrika thërrilet një herë për bërthorë; përfundimi i çdo future ndalon të gjitha bërthorat.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Plani i kontrollit ekziston vetëm në bërthorën që mban dorën e kontrollit. Aja vazhdon të përpunojë komandat derisa `on_detach` e bërthorave të tjera të përfundojë; pritja për mbyllje portash ka kufi 5 sekonda, prandaj çdo bërthorë mund të pastrojë adresa dhe rrugë në detach. Por kthimi i thirrjes vazhdon të varet nga përfundimi i future-ve të secilës bërthorë; nëse rrjeti vetë kurrë s'kthen, ai s'do të anulohet me dhunë.

`serve_local` gjithashtu merr future `stop`. Shembull i plotë ndalimi lokal me simulim, shih `examples/ctrl_c.rs`.

Kur kërkohet pollim në cikel renderimi pa pritur future, përdorni latch-in `CtrlC` të [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Armaton Ctrl+C dhe SIGTERM Unix brenda runtime-it të hio.
  if !sig.watch_shutdown() {
    // Thread-i aktual nuk është brenda runtime-it të hio; sinjalet nuk janë armatosur.
    return;
  }
  loop {
    // Rendojë një kadrë; vetëm një lexim atomik për kadrë, pa krijuar future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` dhe `hio_ctrl_c` ndajnë të njëjtin backend sinjalësh. Nëse s'thirojnë `watch` / `watch_shutdown`, mbajtja e latch-it vetë s'instalon trajtues procesesh dhe s'prodhon efekte anësore globale.

## Kontroll dinamik

Çdo pikë hyrje i kalon rrjetit virtual një `CtlHandle` të klonueshëm. Detyrat poshtërrimore mund të shtojnë/hiqin adresa dhe rrugë virtuale IPv6 ose të rregullojnë MTU gjatë punës së pajises.

Dorëzja dërgon një urdhër dhe pret që bërthora e kontrollit ta aplikojë: plotësisht pa kyç, urdhri lëvizet (jo kopjohet), dhe radha ndahet vetëm te zgjerimi.

- Dorëza e krijuar për një ekzekutim që ka përfunduar kthen menjëherë `Closed`.
- Dorëza e krijuar para se ndonjë runner të mbajë shërbimin e kontrollit pret ekzekutimin tjetër, sepse atëherë ekziston bërthora e kontrollit dhe përpilon urdhrat.
- Shërbimi i kontrollit mbyll gjeneratën aktuale në fund të ekzekutimit dhe hap një gjeneratë të re boshe, prandaj dërgesat e vona në race gjithashtu marrin `Closed`, jo pranim pa përgjigje.

## Demo përdorimi

### Rrjete virtuale të personalizuara dhe kontroll dinamik

Zbatoni `Vnet` për të trajtuar paksat IPv6 nga bërthora, dhe përdorni `CtlSink` për shtim/hiqje adresash dhe rrugësh ose rregullim MTU në kohë ekzekutimi:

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
    // Shkruani adresa virtuale IPv6 fillestare te montimi.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Shtoni shenjat e enkapsulimit në fundin e rezervuar, në vend, pa lëvizur të dhënat e ngarkesës.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Te paku i parë, shtoni adresa, rrugë dhe rregulloni MTU në një operacion; lotet e mëvonshme s'përsëritin thirrjet e sistemit.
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

Shembull i plotë i ekzekutueshëm, shih `examples/echo_mock.rs`.

### Ekzekutim lokal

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

`MockTunPair` ndodhet në `itun::mock`, nuk re-ekspozohet në rrënjën e crate-it; `CtlServer`, `serve_local`, `run_pinned_with_stop` importohen drejtpërdrejt nga rrënjja e `itun`.

### Shpërndarje e shumë rrjetave virtualëve mbi një NIC të vetme

Moduli `mux` (aktiv default) përdor `ClaimTable` për verifikim mbivendosje prefiksesh dhe dërgim delta kontrole minimale, duke shpërndarë përmes cache-it të rrjedhjes së `MuxRouter` te rrjeti virtual përkatës:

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
  // Parametri i tretë është MTU-i i vetë pajises: përdoret për rikthyerje kur rrjeti i fundit që deklaron MTU tërhiqet.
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

Shembull i plotë, shih `examples/mux_demo.rs`.

## Interfaced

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

Drejtonte një radhë dhe një rrjet virtual në bërthorën aktuale. Së pari verifikon se `Vnet::spec` mund të mbahet nga bllokat e pakut, pastaj monton rrjetin, ndërron TX/RX, dhe ekzekuton `on_detach` pas ndalimit ose gabimit. Gabimet e ciklit raportohen me përparësi; përndryshe raportohen dështimet e shkarkimit.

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

Ekzekutohet e lidhur sipas `queue_cnt`, një rrjet virtual për bërthorë. `Placement` zgjedh CPU-të, default i jep përparësi bërthorave fizike performese. Pa burim ndalimi, kthehet vetëm te gabimi i pajises ose përfundimi i bërthorës punëtore të shpërndarjes.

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

E njëjta me `run_pinned`, por çdo bërthorë merr një future ndalimi; çfarëdo të përfundojë e transmeton ndalimin dhe mbaron me `Ok(())`. Numri i bërthorave, topologjia dhe gjeometria verifikohen para hapjesë së pajises.

### `CtlServer::new`

Mbështjeton një dorëzë sinkrone të kontrollit të pajises të hapur. Çdo bërthorë e pajises duhet të ketë vetëm një instancë shërbimi.

### `CtlServer::handle`

Krijon një `CtlHandle` që tregon te gjenerata aktuale e kontrollit. Pas përfundimit të ekzekutimit, urdhrat e dërguara nga ky dorëzë kthejnë `Closed`; dorëzat e krijuara para fillimit të ekzekutimit presin ekzekutimin tjetër.

### `CtlServer::ctl`

Huaz dorëzën sinkrone të pajises të mbajtur nga shërbimi; mund të përdoret për konfigurim para ekzekutimit ose lexim pas ekzekutimit.

### `CtlHandle`

Zbaton `CtlSink`, `'static + Send + Sync + Clone`. `submit` vendos `CtlCmd` në radhë pa kyç dhe përfundon pas aplikimit nga bërthora e kontrollit; metodat shkurtime për adresa, rrugë dhe MTU ofrohen nga `CtlSink`.

### `stop::ctrl_c`

Prit Ctrl+C të parën; në Unix pret edhe `SIGTERM`. Përdoret si fabrikë për `run_pinned_with_stop` ose si future ndalimi për `serve_local`. Kur s'ka backend sinjalësh të disponueshëm, mbetet varur përgjithmonë.

### `open_plat`

Hap pajisën sipas platformës së synuar dhe kthen `(PlatCtl, Vec<PlatQueue>)`. Linux ngrin ndërrimën; macOS hap radhën fillimisht pastaj ndërton planin e kontrollit me emrin e saj; Windows hap ose krijon adapterin dhe sesionin Wintun.

### `PlatCtl` / `PlatQueue`

Tipet e dorëzës së kontrollit dhe radhës së platformës, të përcaktuara në kohë kompilimi: Linux përdor `LinuxTunCtl` / `LinuxTunQueue`, macOS përdor `MacTunCtl` / `MacTunQueue`, Windows përdor `WinTunCtl` / `WinTunQueue`. Ato zbatojnë përkatësisht `TunCtl` dhe `TunQueue<Batch = PktBatch>`.

### `Error`

Gabime në shtresën e fasades: `Tun(TunError)` transmeton dështime kontrate, `Io(std::io::Error)` transmeton dështime OS nga runtime ose pajisja.

### `Result`

`Result<T>` është alias i `std::result::Result<T, Error>`, përdoret nga `serve_local`, `run_pinned` dhe `run_pinned_with_stop`.

## Veçori opsionale

- `mux` (default): re-ekspozon `itun_mux` si `itun::mux`, duke mbajtur shumë rrjete virtuale mbi një NIC.
- `mock`: re-ekspozon `itun_mock` si `itun::mock`, duke ofruar pajisje testimi pa privilegje. `MockTunPair` importohet vetëm nga këtu.
- `hot`: re-ekspozon `elev` pa ndryshime; re-ekspozon `hotup` si `itun::hot` dhe `hotup::abi` si `itun::abi`, për ngjeshje privilegjesh, shërbime sisteme, përditësime në nxehtë të librarisë dinamike dhe skedarëve ekzekutues.
- `full`: aktivizon njëkohësisht `mux`, `hot` dhe `mock`.

## Detaje vlerësimi performancës

${ ./bench/detail.md }

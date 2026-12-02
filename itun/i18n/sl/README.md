# itun

Nadzorna plast za virtualno mrežno kartico IPv6, medplatformno, osnovana na [hio](https://atomgit.com/net3/hio).

Ščit poslovno kodo pred razlikami jedrskih vmesnikov med Linux, macOS in Windows ter ponuja krogovnico prenosa/sprejema, vezano na jedro, enojedrni paketni predpomnilnik, dinamični nadzor naslovov in poti ter možnost, da ena virtualna mrežna kartica nosi več virtualnih omrežij.

Za izvedbe, ki pokrivajo mrežne, tunelske in prenosne protokole, je potrebna odvisnost samo od tega cratea, brez neposrednega izbiranja platformskega gonilnika.

## Zmogostni testi

${ ./bench.md }

## Struktura modulov

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 nadzor naprave, dinamične spremembe naslovov/poti, asinhrona pogodba `TunQueue` in `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): enojedrni `PktPool` brez ničlenja (privzeto 128 B rezerv glave in 32 B rezerv vrste), IPv6 razčlanjevalno filtriranje, kontrolni seštevec po RFC 1071 in GRO/GSO gonilnik.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` neodvisne vrste na jedro, `IFF_VNET_HDR` oddaljevanje TCP/UDP GSO/GRO, `AF_NETLINK` nadzor in `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` s `recvmsg_x` / `sendmsg_x` za batchno vektorsko prenašanje ter BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun deljena pomnilniška krožna vrsta, povezana s IOCP čakanjem na pakete, IP Helper konfiguracija `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): nedovoliloča deterministična dvoosmna simulacijska mrežna kartica.
- [itun_mux](https://crates.io/crates/itun_mux): tabela preverjanja prekrivanja predpon, minimalni nadzorni pripon in enojedrni pretočni predpomnilni razdeljevalec (privzeto omogočen s funkcionalnostjo `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): medplatno pvišanje privilegov in sistemsko storitve, varenje vročega nadgradnje dinamičnih knjižnic ter izvornih datotek in asinhrono čiščenje starih različic (omogočeno s funkcionalnostjo `hot`).

Platformski gonilniki se izberejo s kompilacijskimi zimeni imeni `PlatCtl`, `PlatQueue` in `open_plat`; paketna in nadzorna pot ne uporabljata `dyn` razporejanja.

## Razmerje s hio

Pritok, kanali in obdelava signalov so združeni v [hio](https://atomgit.com/net3/hio), alokacija paketnih blokov pa v [hio_buf](https://crates.io/crates/hio_buf).

Ta crate omogoči hio funkcionalnosti `chan` in `signal`:

- `CtlHandle` uporablja zaklen MPMC kanal in enkratno enoto odgovora iz `hio::chan`, da pošlje nadzorne ukaze iz poljubnega jedra na jedro naprave.
- `stop::ctrl_c` uporablja enkratno opazovanje zaustavitve iz `hio::signal` in deli isti latch s signalnim gonilnikom procesa.

Vsak platformski gonilnik samostojno omogoči funkcionalnost `watch` in z `hio::watch::wait_raw_fd` čaka, da TUN deskriptor, nadzorni soket ali Wintun dogodek postanejo pripravljeni, brez vrtenja v krogu.

Poslovna koda je odvisna samo od `itun` in ne potrebuje neposrednega izbiranja ali konfiguriranja hio platformskih gonilnikov.

## Načini zagona

`run_pinned` sprejme `&TunCfg` in zapeto za »ustvarjanje virtualnega omrežja po indeksu«; `serve_local` sprejme že odprto vrsto, nadzorno ploskev, paketni predpomnilnik in eno virtualno omrežje.

### `serve_local`

Trenutna nit izključno uporablja eno vrsto; prenos in sprejem se izmenjujejo v isti zanki, kar je primerno za enojedrno posredovanje, testiranje ali scenarije, kjer klicatelj sam upravlja niti.

Nadzorni kanal se sočasno poganja na isti jedri, zato lokalno ali medjedrsko oddane nadzorne ukaze zbudi nadzorno jedro brez obveznosti do občasnega kroženja.

### `run_pinned`

Poganjanje je vezano na jedra glede na `queue_cnt`. Virtualno omrežje vsakega jedra ustvari zapeto po indeksu; zapeto se pokliče dvakrat: pred odpiranjem naprave prebere samo `Vnet::spec`, da zavrže geometrijo, ki se ne prilega, nato pa na tem jedru ustvari dejansko delujočo instanco. Konstruktorska funkcija ne sme zasedati izključnih virov, ker raziskovalna instanca takoj izpade.

Razmerje med številom vrst in številom jeder:

- Ko gonilnik vrne število vrst, enako številu jeder, vsako jedro izključno uporablja eno vrsto in neposredno gonilo naprave.
- Ko gonilnik ponuja samo eno vrsto (`utun`, Wintun), jedro 0 drži napravo in razprši pakete na ostala jedra po žagu pretočnega ključa.
- Število vrst, ki ni enako številu jeder niti 1 (0 ali več od enega, a ne enako številu jeder), se obravnava kot nepodprtost gonilnika in se takoj vrne napaka, namesto da bi preostale vrste silovito razdelili na več jeder.

Razpolnilni ključ poti je enosmerno žago petorke; obe smeri iste povezave padejo na različna jedra, zato je treba stanje po pretoku ločiti po smeri.

Ko je kanal razpolnilne poti poln, se obnaša kot izguba paketa na mrežni kartici in ne blokira nadzornega jedra. Sestavni odgovor v vsaki šarži porabi največ približno `64 - 64/(št. jeder+1)`, da ohrani prostor za izhod tega jedra.

Izhodi neposredne povezave, razpolnilnega lastnika in delovnih jeder se sočasno krožijo s sprejemom paketov / navzodnimi dogodki: tudi kadar je `poll_tun_tx` dolgo `Pending`, še vedno sprejema pakete in odziva na zaustavitev; mora biti prekinjiv. Po vrnitvi `Ok(0)` ponovno krožite šele po naslednjem sprejemu, odgovoru ali navzodnem dogodku.

### Preverjanje geometrije

Geometrijo sprejemnega odseka določa `TunCfg`, `Vnet::spec` pa lahko zahteva le manj. Ko glava, vrsta ali MTU presegajo nastavljeno vrednost, `run_pinned` omrežje zavrne, preden odpre napravo, in mu ne bo dalo bloka, ožjega od obljubljene vrednosti.

`serve_local` nima dostopa do `TunCfg`, zato to primerjavo opravi klicatelj.

### Zaustavitev in napake

Kadar katero koli jedro konča (napaka ali zaustavitev), se zaustavitev razširi na ostala jedra; vedenje je enako za neposredno in razpolnilno povezavo.

Po koncu vseh se vrne napaka jedra z najmanjšim indeksom, ne tistega, ki je časovno prvi odpovedal; `Closed` služi samo kot varnostna mreža, če obstaja dejanska napaka, pa se vrne dejanska napaka.

`run_pinned` sam po sebi nima parametra za zaustavitev, vir zaustavitve se nikoli ne konča, zato lahko konča samo s napako. Za čisto zaustavitev uporabite `run_pinned_with_stop`; po koncu vsako jedro izvede navaden `on_detach` in vrne `Ok(())`.

## Čista zaustavitev

`run_pinned_with_stop` sprejme tovarno za zaustavitev. Tovarna se pokliče enkrat na jedro, a ko se **katerekoli** future konča, gonilnik razširi dogodek zaustavitve na ostala jedra; shranjena dovoljenja `Notify::notify_one` pokrijejo okno, kjer še ni `poll`, medtem ko `notify_waiters` pri manjku čakalcev dogodek izgubi.

`itun::stop::ctrl_c` se konča ob prvem Ctrl+C, na Unixu pa hkrati odziva na `SIGTERM`. Oboroži se šele ob prvem pollu znotraj hio pritoča; gonilnik, ki signala ne more oborožiti, bo future večno suspendiral in s tem napravo pustil delovati, namesto da bi manjkajočo signalno opremo pretvoril v tiho zaustavitev.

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
  // Tovarna se pokliče enkrat na jedro; ko se katerekoli future konča, se ustavijo vsa jedra.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Nadzorna ploskev obstaja le na jedru, ki drži nadzorni ročaj. To jedro obdeluje ukaze, dokler se `on_detach` ostalih jeder ne konča; čakanje na zaprtje vrat ima 5-sekundno omejitev, zato vsako jedro med odvezi čisti naslove in poti. Vrnitev kliča pa je še vedno odvisna, ali se future vsakega jedra konča; če omrežje samo po sebi nikoli ne vrne, se ga ne bo močno prekinilo.

`serve_local` prav tako sprejme `stop` future. Celoten primer lokalne simulacijske zaustavitve je v `examples/ctrl_c.rs`.

Ko v izrisovalni zanki potrebujete kroženje brez čakanja na future, uporabite latch `CtrlC` iz [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // V hio pritoču oboroži Ctrl+C in Unix SIGTERM.
  if !sig.watch_shutdown() {
    // Trenutna nit ni v hio pritoču, signal ni oborožen.
    return;
  }
  loop {
    // Izriši eno sliko; na sliko samo eno atomno branje, ne ustvari future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` in `hio_ctrl_c` delita isti signalni gonilnik. Dokler ne pokličete `watch` / `watch_shutdown`, držanje latcha samega ne namesti procesnega obdelovalnika in ne povzroči nobenih globalnih stranskih učinkov.

## Dinamični nadzor

Vsak vhod podeli virtualnemu omrežju klonabilen `CtlHandle`. Dolenje naloge lahko med delovanjem naprave dodajajo in odstranjujejo virtualne IPv6 naslove in poti ali prilagodijo MTU.

Ročaj odda ukaz in počaka, da ga nadzorno jedro uporabi: celotna pot je brez ključav, ukaz se premakne namesto da bi se kopiral, vrsta pa se dodeli samo pri razširitvi.

- Ročaj, ustvarjen za že končano izvedbo, takoj vrne `Closed`.
- Ročaj, ustvarjen, ko gonilnik še nima nadzorne storitve, bo čakal na naslednjo izvedbo, saj je to čas, ko nadzorno jedro obstaja in obdeluje ukaze.
- Nadzorna storitev ob koncu izvedbe zapre trenutno generacijo in odpre prazno novo generacijo, zato bo tudi zamudna oddaja v tekuči situaciji prejela `Closed` namesto večne tišine.

## Primer uporabe

### Prilagojeno virtualno omrežje in dinamični nadzor

Izvedite `Vnet` za obdelavo IPv6 paketov iz jedra in preko `CtlSink` med delovanjem dodajanje/odstranjevanje naslovov, poti ali prilagajanje MTU:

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
    // Ob privijačanju zapišite začetni virtualni IPv6 naslov.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // V rezervirano vrsto na mestu dodajte označbo enkapsulacije, brez preseljevanja podatkov.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Ob prvem paketu enkratno dodajte naslov, pot in prilagodite MTU; naslednje šarže ne ponavljajo sistemskih klicev.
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

Celoten delujoč primer je v `examples/echo_mock.rs`.

### Lokalno delovanje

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

`MockTunPair` je v `itun::mock`, ni ponovno izvožen na korenu cratea; `CtlServer`, `serve_local`, `run_pinned_with_stop` pa se neposredno uvožijo s korena `itun`.

### Razporejanje več virtualnih omrežij na eno mrežno kartico

Privzeto omogočen modul `mux` s `ClaimTable` preverja prekrivanje predpon in izdaja minimalni nadzorni pripon ter s `MuxRouter` po pretočnem predpomnilniku razporeja na ustrezno virtualno omrežje:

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
  // Tretji parameter je MTU same naprave: zadnje omrežje, ki je razglasilo MTU, ga uporabi za obnovo ob odhodu.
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

Celoten primer je v `examples/mux_demo.rs`.

## Vmesnik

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

Na trenutnem jedru poganja eno vrsto in eno virtualno omrežje. Najprej preveri, da `Vnet::spec` zmore blok predpomnilnika, nato pripne omrežje in izmenjuje prenos ter sprejem; po zaustavitvi ali napaki izvede `on_detach`. Napaka v zanki se poroča prednostno, sicer se poroča napaka odveze.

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

Poganjanje je vezano na jedra glede na `queue_cnt`, na jedro eno virtualno omrežje. `Placement` izbere CPU, privzeto prioriteto dajejo fizična zmogostna jedra. Brez vira zaustavitve se vrne le ob napaki naprave ali ob koncu razpolnilnega delovnega jedra.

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

Enako kot `run_pinned`, a vsako jedro dobi en future za zaustavitev; ko se katerekoli konča, se zaustavitev razširi in konča s `Ok(())`. Število jeder, topologija in geometrija se preverijo pred odpiranjem naprave.

### `CtlServer::new`

Ovoj okoli že odprtega sinhronega nadzornega ročaja naprave. Vsako jedro naprave naj ima samo eno instanco storitve.

### `CtlServer::handle`

Ustvari `CtlHandle`, ki kaže na trenutno nadzorno generacijo. Po koncu izvedbe oddaja tega ročaja vrne `Closed`; ročaj, ustvarjen pred začetkom izvedbe, bo čakal na naslednjo izvedbo.

### `CtlServer::ctl`

Posodaja sinhroni ročaj naprave, ki ga drži storitev; uporaben za konfiguracijo pred izvedbo ali branje po izvedbi.

### `CtlHandle`

Izvede `CtlSink`, `'static + Send + Sync + Clone`. `submit` vrže `CtlCmd` v ključavniško vrsto in se konča, ko nadzorno jedro uporabi ukaz; hitre metode za naslove, poti in MTU ponuja `CtlSink`.

### `stop::ctrl_c`

Čaka na prvi Ctrl+C, na Unixu hkrati na `SIGTERM`. Uporablja se kot tovarna za `run_pinned_with_stop` ali stop future za `serve_local`. Če signalni gonilnik ni na voljo, se večno suspendira.

### `open_plat`

Odpre napravo za ciljno platformo in vrne `(PlatCtl, Vec<PlatQueue>)`. Linux dvigne vmesnik; macOS najprej odpre vrsto, nato iz njegovega imena vzpostavi nadzorno ploskev; Windows odpre ali ustvari Wintun adapter in sejo.

### `PlatCtl` / `PlatQueue`

Platformski nadzorni ročaj in vrstni tip, izbrana ob kompilaciji: Linux `LinuxTunCtl` / `LinuxTunQueue`, macOS `MacTunCtl` / `MacTunQueue`, Windows `WinTunCtl` / `WinTunQueue`. Obe izvedba `TunCtl` in `TunQueue<Batch = PktBatch>`.

### `Error`

Napaka na nadzorni ravni: `Tun(TunError)` posreduje neuspeh pogodbe, `Io(std::io::Error)` posreduje operacijski sistemski neuspeh pritoča ali naprave.

### `Result`

`Result<T>` je sinonim za `std::result::Result<T, Error>`; uporabljajo ga `serve_local`, `run_pinned` in `run_pinned_with_stop`.

## Izbirne funkcionalnosti

- `mux` (privzeto): ponovno izvozi `itun_mux` kot `itun::mux`, omogoči eni mrežni kartici, da nosi več virtualnih omrežij.
- `mock`: ponovno izvozi `itun_mock` kot `itun::mock`, ponudi testno napravo brez privilegov. `MockTunPair` se lahko uvozi samo od tukaj.
- `hot`: nespremenjeno izvozi `elev`; ponovno izvozi `hotup` kot `itun::hot` in `hotup::abi` kot `itun::abi`, za pvišanje privilegov, sistemske storitve in vročo nadgradnjo dinamičnih knjižnic ter izvornih datotek.
- `full`: hkrati omogoči `mux`, `hot` in `mock`.

## Podrobeni zmogostni testi

${ ./bench/detail.md }

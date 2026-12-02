# itun

Ein kryssplattformsfasade for virtuelt IPv6-nettverkskort basert på [hio](https://atomgit.com/net3/hio).

Skjuler kjernegrensesnittskilnadane mellom Linux, macOS og Windows for forretningskoden, og gir ein mottaks-/sendsløyfe bunden til ein kjerne, énkjernepakkepool, runtime-adresse- og rutekontroll, samt evna til at eitt virtuelt nettverkskort kan bære fleire virtuelle nettverk.

Implementasjonar for nettverk, tunnelar og transportprotokollar krev berre denne crate, utan at ein må velje plattformbackend direkte.

## Yttingsevaluering

${ ./bench.md }

## Modulstruktur

- [itun_trait](https://crates.io/crates/itun_trait)：IPv6-enhetkontroll, dynamiske endringar av adressar/ruter, asynkrone `TunQueue` og `Vnet`-kontraktar.
- [itun_pkt](https://crates.io/crates/itun_pkt)：Nullstillande énkjernepakkepool `PktPool` (standard: 128 byte hovudreservasjon og 32 byte bakkantreservasjon), IPv6-parsingsfiltrering, RFC 1071-sjekksum og GRO/GSO-motor.
- [itun_linux](https://crates.io/crates/itun_linux)：`IFF_MULTI_QUEUE` eigne køar per kjerne, `IFF_VNET_HDR` offlastning av TCP/UDP GSO/GRO, `AF_NETLINK`-kontroll og `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` saman med `recvmsg_x` / `sendmsg_x` for bulk-vektorisert sending og mottak, og BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win)：Wintun delt-minnesring tilkopla IOCP for pakkeventar, IP Helper konfigurert med `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock)：Deteministisk todireksjonalt simulert nettverkskort utan privilegium.
- [itun_mux](https://crates.io/crates/itun_mux)：Prefiks-overlappingsvalideringstabell, minimal kontrollinkrement og énkjernestrømningscache fordeling (aktivert som standard via `mux`-eigenskap).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：Kryssplattformforretting og systemtjenester, oppsyn med hot-upgradering av dynamiske bibliotek og kørbare filar, samt asynkron gjenvinning av gamle versjonar (aktivert via `hot`-eigenskap).

Plattformbackend vert vald ved kompilerings-tid via aliasane `PlatCtl`, `PlatQueue` og `open_plat`; pakkelei og kontrolllei har ingen `dyn`-distribusjon.

## Samanheng med hio

Runtime, kanalar og signalbehandling er no samla i [hio](https://atomgit.com/net3/hio), og pakkeblokkallokering er samla i [hio_buf](https://crates.io/crates/hio_buf).

Denne crate opnar `chan`- og `signal`-eigenskapane til hio:

- `CtlHandle` brukar låsfri MPMC-kanal og engangs svar-einheit frå `hio::chan`, og sender kontrollkommandoar frå vilkårlig kjerne til enhetskjernen.
- `stop::ctrl_c` brukar engangs stopp-observasjon frå `hio::signal` og deler same lås som prosess-signalsbackend.

Plattformbackendar opnar kvar sin `watch`-eigenskap og brukar `hio::watch::wait_raw_fd` for å vente på at TUN-deskriptor, kontroll-socket eller Wintun-hending er klar, utan tom-gang polling.

Forretningskoden er berre avhengig av `itun`, utan at ein må velje eller konfigurere hio-platformasjånar direkte.

## Driftsmåte

`run_pinned` tek imot `&TunCfg` og ein closure som «skapar eit virtuelt nettverk basert på indeks»; `serve_local` tek imot allereie opna kø, kontrollflate, pakkepool og eit virtuelt nettverk.

### `serve_local`

Nåverande tråd monopoliserer éin kø, og sending/mottak vekslar i same runde, egna for énkjernetransit, test eller scenario der kalleren sjølv administrerer trådar.

Kontrollkanalen drivs konkurrerande på same kjernen, slik at både lokale og tvers-over-kjerne-innsendingar av kontrollkommandoar vekjar kontrollkjernen, utan avheng av tidsbasert polling.

### `run_pinned`

Drift bunden til kjernar per `queue_cnt`. Det virtuelle nettverket for kvar kjerne skapast av closure-en basert på indeksen; closure-en vert kalla to gonger: før enheten opnast lesast berre `Vnet::spec` for å avvise geometri som ikkje passar, deretter skapast den eigentlege drivande instansen på kjernen. Konstruktøren kan ikkje opptake eksklusive ressursar, fordi sonderingsinstansen vert kasta bort med eitt.

Samanheng mellom talet på køar og talet på kjernar:

- Når backend returnert talet på køar er lik talet på kjernar, monopoliserer kvar kjerne sin eigen kø og driv enheten direkte.
- Når backend berre eksponerer éin kø (`utun`, Wintun), held kjerne 0 enheten og fordelar pakkar til dei andre kjernane via strøming-hash.
- Når talet på køar verken er lik talet på kjernar eller 1 (0, eller fleire enn éin men ikkje lik talet på kjernar), vert dette sett som ikkje støtta av backend, og det gjev direkte feil i staden for å tvinge fordeling av restkøane over fleire kjernar.

Fordelingsnøkkelen er éinvegs femtupel-hash, og dei to retningane i same tilkopling fell på ulike kjernar, slik at per-strøm tilstand må skiljast etter retning.

Når kanalen i fordelingsleia er full, vert det handla som pakkeforlaring i nettverkskortet, utan å blokkere kontrollkjernen. Oppgåande svar per part tek opptil ca. `64 - 64/(kjernetal+1)`, for å reservere plass for kjernen sin eigen utgang.

Utgangen for direkte tilkopling, fordelt-eigar og arbeidskjernar pollast konkurrerande med mottaking/nedgang: `poll_tun_tx` som langvarig `Pending` kan framleis motta pakkar og svare på stopp; den må vere avbrottbar. Etter å ha returnert `Ok(0)`, ventast det på neste mottak, svar eller nedgangshending før ny polling.

### Geometrivalidering

Geometrien til mottaksbufferen er bestemt av `TunCfg`, og `Vnet::spec` kan berre krevje mindre. Når hovudreservasjon, bakkantreservasjon eller MTU overstig konfigurasjonsverdien, avviser `run_pinned` nettverket før enheten vert opna og leverer ikkje blokker som er smalare enn det som er lova.

`serve_local` kan ikkje få tilgang til `TunCfg`, og denne samanlikninga er kallaransvar.

### Stopp og feil

Når nokon kjerne sluttar (feil eller stopp), vert stopp spredd til dei andre kjernane; atferda er den same for direkte tilkopling og fordeling.

Etter at alle er slutta, returnerast feilen frå kjernen med minste indeks, ikkje den tidlegaste i tid; `Closed` er berre backstop, og ved reell feil vert den reelle feila returnert.

`run_pinned` har i seg sjølv ingen stopp-parameter, stoppekjelda sluttar aldri og må difor ende med feil. Ved behov for ren stopp bruk `run_pinned_with_stop`; etter at kvar kjerne har gjennomgått normal `on_detach` returnerast `Ok(())`.

## Greidig stopp

`run_pinned_with_stop` tek imot ein stopp-fabrikk. Fabrikk vert kalla ein gong per kjerne, men så snart **nokon** future er fullført, spreier runner stopphendinga til dei andre kjernane; den lagra tillatsen i `Notify::notify_one` rekkjer å dekkje vindauget for «ikkje pollet ennå», medan `notify_waiters` vil miste hendingar når det ikkje er ventande.

`itun::stop::ctrl_c` fullførst ved fyrste Ctrl+C og svarer samstundes på `SIGTERM` på Unix. Han må polast første gong innanfor hio-runtime for å bli aktivert; backend som ikkje klarar å aktivere signal vil la future hengje permanent, slik at enheten held fram med å køyre, i staden for å gjere manglande signalmaskineri til stillsamt stopp.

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
  // Fabrikk vert kalla ein gong per kjerne; når nokon future er fullført, stoppar alle kjernar.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Kontrollflaten finst berre på kjernen som held kontrollhandelen. Denne kjernen prosesserer kommandoar til `on_detach` for dei andre kjernane er ferdig; portluting har eittak på 5 sekund, slik at alle kjernar kan rydde adressar og ruter i detach. Men returnen av kallet heng framleis av om dei respektive kjarnar sine future sluttar; nettverket vert ikkje tvinga til avbrot om det sjølv aldri returnerer.

`serve_local` accepterer òg ein `stop`-future. Fullt lokalt simulert stopp-døme finnast i `examples/ctrl_c.rs`.

Når ein må polle i ein renderingssøyle utan å vente på ein future, bruk `CtrlC`-låsen frå [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Aktiver Ctrl+C og Unix SIGTERM innanfor hio-runtime.
  if !sig.watch_shutdown() {
    // Nåverande tråd er ikkje i hio-runtime, signalet er ikkje aktivert.
    return;
  }
  loop {
    // Render eitt bilde; kvar bilde berre éin atomlesing, skaper ingen future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` og `hio_ctrl_c` deler same signalsbackend. Så lenge ikkje `watch` / `watch_shutdown` er kalla, monterer ikkje å halde låsen sjølv noka prosessbehandler, og det oppstår ingen globale sideverkningar.

## Dynamisk kontroll

Kvar inngang overleverer ein klonbar `CtlHandle` til det virtuelle nettverket. Nedstrøms oppgåver kan leggje til og fjerne virtuelle IPv6-adressar og ruter medan enheten køyrer, eller justere MTU.

Handelen sender inn éin kommando og ventar til kontrollkjernen har handla han: heile vege låsfri, kommandoen vert flytt i staden for kopiert, og køen blir berre allokkert ved utviding.

- Handlar skapte for ein allereie avslutta drift returnerer umiddelbart `Closed`.
- Handlar skapte før nokon runner held kontrolltjenesten, ventar på neste drift, for det er då kontrollkjernen finst og prosesserer kommandoar.
- Kontrolltjenesten lukkar gjeldande generasjon ved driftsslut og opnar ein tom ny generasjon, slik at seint innsende i eit race òg får `Closed`, i staden for å halde fram med å ikkje svare.

## Bruksdemonstrasjon

### Egendefinert virtuelt nettverk og dynamisk kontroll

Implementer `Vnet` for å handtere IPv6-pakkar frå kjernen, og legg til/fjern adressar, ruter eller juster MTU i runtime via `CtlSink`:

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
    // Skriv utgangsleg virtuelle IPv6-adresse ved montering.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Legg til enkapsuleringsmerke i den reserverte bakkanten på staden, utan å flytte lastdataa.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Legg til adresse, ruter og juster MTU ved fyrste pakke; seinare partar gjev ikkje gjentekne systemkall.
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

Fullt kørbart døme finnast i `examples/echo_mock.rs`.

### Lokal drift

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

`MockTunPair` finst i `itun::mock` og er ikkje omeksponert frå crate-rota; `CtlServer`, `serve_local` og `run_pinned_with_stop` importererast direkte frå `itun`-rota.

### Fordeling av fleire virtuelle nettverk via éin nettverkskort

`mux`-modulen (aktiv som standard) brukar `ClaimTable` for å validere prefiks-overlapping og sende ned minimal kontrollinkrement, og fordelar via `MuxRouter` basert på strømningscache til det tilsvarande virtuelle nettverket:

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
  // Tredje parameteret er enhetens eigen MTU: den siste nettverk som erklærte MTU vert restaurert med denne ved avhald.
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

Fullt døme finnast i `examples/mux_demo.rs`.

## Grensesnitt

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

Driv éin kø og eitt virtuelt nettverk på gjeldande kjerne. Først valider at `Vnet::spec` kan bærast av poolblokk, deretter monter nettverket, veksle sending/mottak, og køyr `on_detach` ved stopp eller feil. Sløyfefeil rapporterast i førsteprioritet, ellers rapporterast avmonteringsfeil.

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

Drift bunden til kjernar per `queue_cnt`, eitt virtuelt nettverk per kjerne. `Placement` vel CPU, standard med fysiske yttingskjernar i prioritet. Utan stoppekjelde kan ein berre returnere ved enhetsfeil eller når fordelingsarbeidskjernen sluttar.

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

Som `run_pinned`, men kvar kjerne får ein stopp-future; når nokon fullfører spreddst stopp, og sluttar med `Ok(())`. Kjernetal, topologi og geometri vert validera før enheten opnast.

### `CtlServer::new`

Viklar om ein allereie opna synkron enhetskontrollhadel. Kvar enhetkjerne bør berre ha éin tenesteinstans.

### `CtlServer::handle`

Skaper ein `CtlHandle` som peikar på gjeldande kontrollgenerasjon. Etter driftsslut returnerer handelen `Closed` ved innsending av kommandoar; handlar skapte før starten ventar på neste drift.

### `CtlServer::ctl`

Lener den synkone enhetshandelen som tenesta held, kan brukast til konfigurasjon før drift eller lesing etter drift.

### `CtlHandle`

Implementerer `CtlSink`, `'static + Send + Sync + Clone`. `submit` set `CtlCmd` i låsfri kø og fullfører når kontrollkjernen har handla han; snøggleiarar for adresse, ruter og MTU gjevast av `CtlSink`.

### `stop::ctrl_c`

Ventar på fyrste Ctrl+C, og på Unix samstundes på `SIGTERM`. Bruk som fabrikk for `run_pinned_with_stop` eller som stopp-future for `serve_local`. Heng permanent utan tilgjengeleg signalsbackend.

### `open_plat`

Opnar enheten for måletplattform og returnerer `(PlatCtl, Vec<PlatQueue>)`. Linux reiser grensesnittet; macOS opnar først køen og etablerer deretter kontrollflaten frå navnet; Windows opnar eller skaper Wintun-adapter og sesjon.

### `PlatCtl` / `PlatQueue`

Kompilerings-vald plattformkontrollhadel og køtype: Linux: `LinuxTunCtl` / `LinuxTunQueue`, macOS: `MacTunCtl` / `MacTunQueue`, Windows: `WinTunCtl` / `WinTunQueue`. Dei to implementerer høvesvis `TunCtl` og `TunQueue<Batch = PktBatch>`.

### `Error`

Fasade-lagsfeil: `Tun(TunError)` forspret kontraktfeil, `Io(std::io::Error)` forspret OS-feil frå runtime eller enhet.

### `Result`

`Result<T>` er ein alias for `std::result::Result<T, Error>`, og blir brukt i `serve_local`, `run_pinned` og `run_pinned_with_stop`.

## Valfrie eigenskapar

- `mux` (standard): Omeksporterer `itun_mux` som `itun::mux`, for å bære fleire virtuelle nettverk via éin nettverkskort.
- `mock`: Omeksporterer `itun_mock` som `itun::mock`, og gjev uprivilegerte testenheter. `MockTunPair` kan berre importast herfrå.
- `hot`: Eksporterer `elev` uendra; eksporterer `hotup` som `itun::hot`, og `hotup::abi` som `itun::abi`, for forretting, systemtjenester og hot-upgradering av dynamiske bibliotek og kørbare filar.
- `full`: Slår på `mux`, `hot` og `mock` samstundes.

## Detaljert yttingsevaluering

${ ./bench/detail.md }

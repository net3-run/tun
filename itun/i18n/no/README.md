# itun

Plattformuavhengig fasadbibliotek for virtuelt IPv6-nettverkskort basert på [hio](https://atomgit.com/net3/hio).

Skjuler forretningskoden for kjernegrensesnittforskjellene mellom Linux, macOS og Windows, og tilbyr send- og mottaksleseløp bundlet til kjerner, pakkeskjede for en kjerne, adresse- og rutekontroll i kjøreleiet samt mulighet for at ett virtuelt nettverkskort bærer flere virtuelle nettverk.

Implementasjoner som dekker nettverks-, tunnell- og transportprotokoller behøver bare å avhenge av denne crate-en, uten å direkte velge en plattformbakende.

## Ytelsesmålinger

${ ./bench.md }

## Modulstruktur

- [itun_trait](https://crates.io/crates/itun_trait): IPv6-enhetskontroll, dynamiske adresse- og ruteendringer, asynkrone kontrakter for `TunQueue` og `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): null-nullstilt `PktPool` for en kjerne (standard 128 bytes headerreservering og 32 bytes footerreservering), IPv6-parsingsfiltrering, RFC 1071-kontrollsum og GRO/GSO-motor.
- [itun_linux](https://crates.io/crates/itun_linux): uavhengige køer per kjerne via `IFF_MULTI_QUEUE`, TCP/UDP GSO/GRO-avlasting via `IFF_VNET_HDR`, kontroll via `AF_NETLINK` og `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` med `recvmsg_x` / `sendmsg_x` for vektorisert partisamling ved sending og mottak, samt BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun delt minnering koblet til IOCP for pakkeventing, IP Helper-konfigurasjon med `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): privilegiefri, deterministisk toveis simulert nettverksenhet.
- [itun_mux](https://crates.io/crates/itun_mux): prefiks-overlappingsvalideringstabell, minstekontrollinkrementer og enkjernestrøm-avbuffer-parkutter (standard aktivert med `mux`-egenskapen).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): plattformuavhengig privilegieskaling og systemtjenester, oppsikt over oppgradering av dynamiske biblioteker og kjørbare filer samt asynkron opprydding av eldre versjoner (aktivert med `hot`-egenskapen).

Plattformbakende velges ved kompiletid via aliasene `PlatCtl`, `PlatQueue` og `open_plat`. Verken pakkebanen eller kontrollbanen bruker `dyn`-fordeling.

## Sammenheng med hio

Kjøreleie, kanaler og signalbehandling er samlet i [hio](https://atomgit.com/net3/hio), og blokkallokering for pakker er samlet i [hio_buf](https://crates.io/crates/hio_buf).

Denne crate-en aktiverer hio-egenskapene `chan` og `signal`:

- `CtlHandle` bruker låsfrie MPMC-kanaler og engangssvarenheter fra `hio::chan` for å sende kontrollkommandoer fra vilkårlige kjerner til enhetskjernen.
- `stop::ctrl_c` bruker engangs-stopsupervisjon fra `hio::signal` og deler samme låseledd med prosessets signalbakende.

Hver plattformbakende aktiverer `watch`-egenskapen og bruker `hio::watch::wait_raw_fd` for å vente på at TUN-beskriveren, kontrollsokkelen eller Wintun-hendelsen er klar, uten tomme pollekter.

Forretningskoden avhenger kun av `itun` og behøver ikke direkte velge eller konfigurere hio-plattformdriver.

## Kjøringsmåter

`run_pinned` mottar `&TunCfg` og en luke som «lager virtuelt nettverk per indeks»; `serve_local` mottar allerede åpne køer, kontrollflate, pakkeskjede og et virtuelt nettverk.

### `serve_local`

Gjeldende tråd eier én kø eksklusivt; sending og mottak veksles i samme runde. Egnede for enkjerner, testing eller der kalleren selv håndterer tråder.

Kontrollkanalen drives konkurrenster på samme kjerne, så både lokale og tverr-kjernekommandoer vekker kontrollkjernen uten å avhenge av tidsbasert polleting.

### `run_pinned`

Kjør bundet til kjerner med `queue_cnt`. Hver kjernes virtuelle nettverk lages av luken per indeks; luken kalles to ganger: før enheten åpnes leses kun `Vnet::spec` for å avvise geometri som ikke passer, deretter lages den egentlige kjøreinstansen på kjernen. Konstruktøren må ikke reservere eksklusive ressurser, fordi probeinstansen kastes umiddelbart.

Sammenheng mellom antall køer og antall kjerner:

- Når bakenden returnerer like mange køer som kjerner, får hver kjerne en eksklusiv kø og driver enheten direkte.
- Når bakenden kun stiller én kø til rådighet (`utun`, Wintun), holder kjerne 0 enheten og vifter pakker ut til de øvrige kjerner basert på strømhessing.
- Hvis antall køer hverken er lik antall kjerner eller 1 (0, eller mer enn én uten å være lik antall kjerner) anses det som ikke støttet av bakenden, og det rapporteres feil i stedet for å tvinge fordeling av gjenværende køer til flere kjerner.

Vifterutningsnøkkelen er éntidsrettet femtupel-hessing; de to retningene i samme tilkobling havner på ulike kjerner, så per-strømtilstand må oppdeles per retning.

Når kanalen på fan-out-lenken er full, behandles det som pakkedropping på nettverkskortet og blokkerer ikke kontrollkjernen. Oppstrøms-svar per parti opptar maks ca. `64 - 64/(antall_kjerner+1)`, for å reservere plass for kjernens egen utgang.

Utgangen for direkte tilkobling, fan-out-eier og arbeidskjerner polls konkurrenster med mottak/nedstrøms: selv når `poll_tun_tx` lenge er `Pending` kan det mottas pakker og respondes på stopp; den må være avbrytelig. Etter at `Ok(0)` returneres, skal det ventes på neste mottak, svar eller nedstrøms-hending før polling gjentas.

### Geometrivaleridering

Geometrien til mottaksbuffer bestemmes av `TunCfg`, og `Vnet::spec` kan kun be om mindre. Når headerreservering, footerreservering eller MTU overskrider konfigurasjonsverdiene, avviser `run_pinned` nettverket før enheten åpnes, og leverer ikke blokker som er smalere enn lovet.

`serve_local` har ikke tilgang til `TunCfg`; denne sammenligningen er kallerens ansvar.

### Stopp og feil

Når noen kjerne avslutter (feil eller stopp), sendes stopphending til alle øvrige kjerner, uansett om det er direkte tilkobling eller fan-out.

Når alle er ferdig, returneres feilen fra den feilende kjernen med laveste indeks, ikke den tidligst forekommende; `Closed` brukes bare som tilbakestilling, og hvis en ekte feil finnes, returneres den.

`run_pinned` har i seg selv ingen stoppparameter; stoppkilden fullføres aldri, så den kan kun avsluttes med feil. For ryddig stopp brukes `run_pinned_with_stop`, og ved avsluttning gjennomgår hver kjerne vanlig `on_detach` og returnerer `Ok(())`.

## Forsvarlig nedstenging

`run_pinned_with_stop` mottar en stoppfabrikk. Fabrikkens luke kalles én gang per kjerne, men så snart **noen** future fullføres, sender runner stopphendingen til de øvrige kjerner; `Notify::notify_one` sin lagrede tillatelse dekker «ikke polled»-vinduet, mens `notify_waiters` mister hendelser når ingen venter.

`itun::stop::ctrl_c` fullføres ved første Ctrl+C og svarer samtidig på `SIGTERM` på Unix. Den må polls første gang inne i hio-kjøreleiet for å våpnes; bakender som ikke kan vapne signaler lar future henge evig, slik at enheten forblir i drift i stedet for at manglende signalanlegg blir til en stilling stopp.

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
  // Fabrikkens luke kalles én gang per kjerne; når noen future fullføres stoppes alle kjerner.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Kontrollflaten eksisterer kun på kjernen som holder kontrollhåndtaket. Denne kjernen behandler kommandoer inntil de øvrige kjerners `on_detach` er ferdig; ventering på at portene lukkes har et tak på 5 sekunder, slik at hver kjerne kan rydde adresser og ruter i detach. Men kallesvaret avhenger fortsatt av om hver kjernes future er fullført; hvis nettverket selv aldri returnerer, avbrytes det ikke tvunget.

`serve_local` aksepterer også en `stop`-future. Fullstendig eksempel på lokal simulert stopp finnes i `examples/ctrl_c.rs`.

Når polleting i en renderingsløkke uten å vente på future er nødvendig, bruker man [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) sin `CtrlC`-låseledd:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Vapner Ctrl+C og Unix SIGTERM inne i hio-kjøreleiet.
  if !sig.watch_shutdown() {
    // Gjeldende tråd er ikke inne i hio-kjøreleiet; signalene er ikke vapnet.
    return;
  }
  loop {
    // Renderer en ramme; én atomar lesing per ramme, ingen future lager.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` og `hio_ctrl_c` deler den samme signalbakenden. Så lenge `watch` / `watch_shutdown` ikke kalles, installerer selve besittelset av låseleddet ingen prosesshåndterer og skaper ingen globale sidevirkninger.

## Dynamisk kontroll

Hver inngang overleverer et klonbart `CtlHandle` til det virtuelle nettverket. Nedstrømsoppgaver kan legge til eller fjerne virtuelle IPv6-adresser og ruter mens enheten kjører, eller justere MTU.

Håndtaket sender inn en kommando og venter til kontrollkjernen har utført den: låsfritt hele veien, kommandoen selve flyttes ikke kopieres, og køen allokres kun ved utvidelse.

- Håndtak laget for en allerede avsluttet kjøringsfase returnerer umiddelbart `Closed`.
- Håndtak laget før noen runner holder kontrolltjenesten venter til neste kjøringsfase, fordi det er da kontrollkjernen eksisterer og behandler kommandoer.
- Kontrolltjenesten lukker gjeldende generasjon ved kjøringsavslutt og åpner en tom ny generasjon, slik at sent ankomster i en race også får `Closed` i stedet for evig uresponsivitet.

## Bruksdemonstrasjon

### Egendefinert virtuelt nettverk og dynamisk kontroll

Implementer `Vnet` for å behandle IPv6-pakker fra kjernen, og bruk `CtlSink` for å legge til eller fjerne adresser og ruter eller justere MTU i kjøreleiet:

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
    // Skriv inn de initiale virtuelle IPv6-adressene ved montering.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Legg til inkapslingsmerke i reservefoten på plass, uten å flytte lastdata.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Ved første pakke: legg til adresse, ruter og juster MTU på én gang; senere partier repeterer ikke systemkall.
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

Fullstendig kjørbar eksempel finnes i `examples/echo_mock.rs`.

### Lokal kjøringsfase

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

`MockTunPair` befinner seg i `itun::mock` og er ikke omeksportert fra crate-roten; `CtlServer`, `serve_local` og `run_pinned_with_stop` importeres derimot direkte fra `itun`-roten.

### Fan-out ved delt nettverkskort for flere virtuelle nettverk

`mux`-modulen, aktiv som standard, bruker `ClaimTable` til å verifisere prefiks-overlapp og distribuere minstekontrollinkrementer, og `MuxRouter` fordeler per strømpedbuffer til de respektive virtuelle nettverkene:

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
  // Tredjeparameteret er selve enhetens MTU: når det siste nettverket som deklarerte MTU forlater, brukes det til gjenoppretting.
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

Fullstendig eksempel finnes i `examples/mux_demo.rs`.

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

Driver én kø og ett virtuelt nettverk på gjeldende kjerne. Først valideres at `Vnet::spec` kan bæres av skjedeblokkene, deretter monteres nettverket, sending og mottak veksles, og `on_detach` utføres ved stopp eller feil. Løkkefeil rapporteres i første rekke, ellers rapporteres avmonteringsfeil.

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

Kjør bundet til kjerner med `queue_cnt`, ett virtuelt nettverk per kjerne. `Placement` velger CPU, standard foretrekker fysiske ytelseskjerner. Uten stoppkilde returneres kun ved enhetsfeil eller når fan-out-arbeidskjernen avslutter.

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

Som `run_pinned`, men hver kjerne får en stopp-future; når noen fullføres sendes stopp til alle, og avsluttes med `Ok(())`. Antall kjerner, topologi og geometri sjekkes før enheten åpnes.

### `CtlServer::new`

Pakker inn et allerede åpent synkront enhetskontrollhåndtak. Hver enhetskjerne skal ha kun én tjenesteinstans.

### `CtlServer::handle`

Lager et `CtlHandle` som peker på gjeldende kontrollgenerasjon. Etter at kjøringsfasen er over returnerer håndtaket `Closed` ved kommandosubmittering; håndtak laget før kjøringsfasen venter til neste kjøringsfase.

### `CtlServer::ctl`

Lener det synkrone enhetshåndtaket som tjenesten holder; kan brukes til konfigurasjon før kjøringsfase eller tilbakelesing etter kjøringsfase.

### `CtlHandle`

Implementerer `CtlSink`, `'static + Send + Sync + Clone`. `submit` sender `CtlCmd` inn i en låsfri kø og fullføres når kontrollkjernen har utført den; hurtigmetoder for adresse, ruter og MTU tilbys av `CtlSink`.

### `stop::ctrl_c`

Venter på første Ctrl+C og samtidig på `SIGTERM` på Unix. Brukes som fabrikk for `run_pinned_with_stop` eller som stopp-future for `serve_local`. Henger permanent hvis ingen signalbakende er tilgjengelig.

### `open_plat`

Åpner enheten for målplattformen og returnerer `(PlatCtl, Vec<PlatQueue>)`. Linux slår opp grensesnittet; macOS åpner køene først og etablerer deretter kontrollflaten via navnet; Windows åpner eller lager Wintun-adapter og sesjon.

### `PlatCtl` / `PlatQueue`

Kompiletidsvalgte plattformkontrollhåndtak og køtype: Linux bruker `LinuxTunCtl` / `LinuxTunQueue`, macOS bruker `MacTunCtl` / `MacTunQueue`, Windows bruker `WinTunCtl` / `WinTunQueue`. De to implementerer henholdsvis `TunCtl` og `TunQueue<Batch = PktBatch>`.

### `Error`

Fasadlag-feil: `Tun(TunError)` forwarer kontraktfeil, `Io(std::io::Error)` forwarer operativsystemfeil fra kjøreleiet eller enheten.

### `Result`

`Result<T>` er et alias for `std::result::Result<T, Error>` og brukes av `serve_local`, `run_pinned` og `run_pinned_with_stop`.

## Valgfrie egenskaper

- `mux` (standard): omeksporterer `itun_mux` som `itun::mux`, bærer flere virtuelle nettverk på ett nettverkskort.
- `mock`: omeksporterer `itun_mock` som `itun::mock`, tilbyr privilegiefri testenhet. `MockTunPair` kan kun importeres herfra.
- `hot`: omeksporterer `elev` uendret; omeksporterer `hotup` som `itun::hot` og `hotup::abi` som `itun::abi`, brukt for privilegieskaling, systemtjenester, oppgradering av dynamiske biblioteker og kjørbare filer.
- `full`: aktiverer `mux`, `hot` og `mock` samtidig.

## Detaljert ytelsesmåling

${ ./bench/detail.md }

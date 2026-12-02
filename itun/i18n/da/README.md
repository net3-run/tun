# itun

En tværplatforms IPv6-virtualt netkort facade-bibliotek baseret på [hio](https://atomgit.com/net3/hio).

Skjuler for virksomhedskode de kernegrænsefladeforskel mellem Linux, macOS og Windows, og tilbyder en modus-sending-cyklus bundet til en kerne, en en-kernepakkepool, runtime-adresse- og route-styring samt muligheden for at bære flere virtuelle netværk på ét virtualt netkort.

Implementeringer af netværks-, tunnel- og transportprotokol skal kun have afhængighed af denne crate og behøver ikke at vælge platformbackend direkte.

## Ydelsestest

${ ./bench.md }

## Modulsestruktur

- [itun_trait](https://crates.io/crates/itun_trait): IPv6-enhedskontrol, dynamisk adresse-/routeændring, `TunQueue` og `Vnet` asynkrone kontrakter.
- [itun_pkt](https://crates.io/crates/itun_pkt): nulinitiering en-kernepakke `PktPool` (standard 128 bytes forbeholdt header og 32 bytes forbeholdt trailer), IPv6-parsingfiltrering, RFC 1071 kontrolsum og GRO/GSO-motor.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` uafhængige køer pr. kerne, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, `AF_NETLINK` kontrol og `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` i kombination med `recvmsg_x` / `sendmsg_x` batch-vektoriseret modtag/sending og BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun delt minde-ring tilsluttet IOCP ventepakker, IP Helper konfigurerer `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Privilegiefri deterministisk to-vejs simuleret netkort.
- [itun_mux](https://crates.io/crates/itun_mux): Præfiks-overlæpsvalideringstabel, minimal kontrol-increment og en-kernestrømmeskabel (standardaktiveret sammen med `mux`-egenskaben).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Tværplatforms forretningsforøgelse og systemtjenester, dynamisk bibliotek og eksekverbar fil opgraderingsovervågning samt asynkron genoptagelse af ældre versioner (aktiveret sammen med `hot`-egenskaben).

Platformbackend vælges ved kompileringsstidskendte navne `PlatCtl`, `PlatQueue`, `open_plat`; hverken pakkestier eller kontrolstier bruger `dyn`-fremdeligelse.

## Relation til hio

Runtime, kanaler og signalbehandling er allerede konsolideret i [hio](https://atomgit.com/net3/hio), og pakkeblok-allokering er konsolideret i [hio_buf](https://crates.io/crates/hio_buf).

Denne crate aktiverer hio's `chan` og `signal`-egenskaber:

- `CtlHandle` bruger `hio::chan`'s låsfrie MPMC-kanal og engangs-svarenhed til at sende kontrolkommandoer fra en vilkårlig kerne til enhedskernen.
- `stop::ctrl_c` bruger `hio::signal`'s engangs stop-overvågning og deler samme lås med proces-signal-backend.

Platformbackends aktiverer hver deres `watch`-egenskab, bruger `hio::watch::wait_raw_fd` til at vente på, at TUN-deskriptor, kontrolsocket eller Wintun-hændelse er klar, uden tom-loop polling.

Virksomhedskode har kun afhængighed af `itun` og behøver ikke direkte at vælge eller konfigurerer hio's platformdrivere.

## Kørselsmåde

`run_pinned` modtager `&TunCfg` og en closure, der "opretter et virtuelt netværk pr. indeks"; `serve_local` modtager allerede åbne køer, kontrolflade, pakkepool og et virtuelt netværk.

### `serve_local`

Nuværende tråd ejer udelukkende én kø; modtag og sending vevs sammen i samme cyklus, velegnet til en-kernefremvisning, test eller scenarier hvor kaldeste selv styrer tråde.

Kontrolkanalen drives koncurrent på samme kerne, så kontrolkommandoer indgivet lokalt eller tværs kerner kan vække kontrolkerne uden at stole på tidsbestemt polling.

### `run_pinned`

Kører bundet til kerner pr. `queue_cnt`. Hver kernes virtuelle netværk oprettes af closure pr. indeks; closure kaldes to gange: før enhed åbnes læses kun `Vnet::spec` for at afvise geometri der ikke passer, derefter oprettes en faktisk kørende instans på kerne. Konstruktør må ikke reservere udelukkende ressourcer, da probe-instansen kasseres straks.

Korrespondance mellem antal køer og antal kerner:

- Når backend returnerer et antal køer lig med antallet af kerner, ejer hver kerne en kø og driver enheden direkte.
- Når backend kun exponerer én kø (`utun`, Wintun), ej kerne 0 enheden og fannout'er pakker til de øvrige kerner baseret på strømmens hash.
- Når køantallet hverken er lig med kernetallet eller 1 (0, eller flere end én men ikke lig med kernetallet), anses det som understøttet af backend og giver direkte fejl i stedet for at tvangsfordele resterende køer på flere kerner.

Fannoutens rute-nøgle er en ensretning 5-tuple hash, de to retninger af samme connection lander på forskellige kerner, så per-strøm tilstand skal adskilles pr. retning.

Når fannout-kanalen er mættet, behandles det som netkortpakketab uden at blokere kontrolkerne. Indgående svar optager højest ca. `64 - 64/(kernetal+1)` pr. batch, hvilket reserverer plads til kerne selvets udgang.

Direkte-forbindelse, fannout-ejer og arbejdskerne udgange polleres koncurrent med pakkeindtag/gående: når `poll_tun_tx` er `Pending` i længere tid kan pakker stadig modtages og stop respondere; den skal være afbrydelig. Efter `Ok(0)` må man vente til næste modtagelse, svar eller gående hændelse før genpolling.

### Geometri-validering

Modtagebufferens geometri bestemmes af `TunCfg`, `Vnet::spec` kan kun kræve mindre. Når header-forbehold, trailer-forbehold eller MTU overstiger konfigurerede værdier, afviser `run_pinned` netværket før enheden åbnes og leverer ikke blokke smalle end lovede.

`serve_local` har ikke adgang til `TunCfg`, denne sammenligning er kaldestes ansvar.

### Stop og fejl

Når en kerne afsluttes (fejl eller stop), udbredes stop til de øvrige kerner; opførsel er ens for direkte-forbindelse og fannout.

Når alle er afsluttet, returneres fejlen fra den failinge kerne med lavest indeks, ikke den tidligt forekommende; `Closed` tjener kun som faldgrub, hvis en reel fejl findes returneres den.

`run_pinned` har ingen stop-parameter; stop-kilden fuldner aldrig, så den kan kun afsluttes med fejl. Brug `run_pinned_with_stop` for rent stop, hvorefter hver kerne gennemgår normal `on_detach` og returnerer `Ok(())`.

## Graceful stop

`run_pinned_with_stop` modtager en stop-fabrikk. Fabrikken kaldes én gang pr. kerne, men så snart **en** future fuldner, udbredes stop-hændelse til de øvrige kerner; `Notify::notify_one`'s lagrede tilladelser dækker vinduet "ikke endnu pollet", mens `notify_waiters` taber hændelsen når ingen venter.

`itun::stop::ctrl_c` fuldner ved første Ctrl+C og reagerer samtidig på `SIGTERM` på Unix. Den skal polles første gang i hio runtime for at blive udløst; backends der ikke kan udløse signal lader future hænge permanent, så enheden forbliver kørende i stedet for at manglende signalinfrastructure bliver et stille stop.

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
  // Fabrikken kaldes én gang pr. kerne; når en future fuldner, stoppes alle kerner.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Kontrolflade findes kun på den kerne der ejer kontrolhåndtaget. Denne kerne behandler kommandoer indtil de øvrige kerners `on_detach` er afsluttet; portluk har 5 sekunders grænse, så hver kerne kan rydde adresser og ruter i detach. Men kaldeste returnering afhænger stadig af om kernernes futures er afsluttet, et netværk der aldrig returneres bliver ikke tvangsaafbrydt.

`serve_local` accepterer også `stop` future. Fuldt lokalt simuleret stop-eksempel ses i `examples/ctrl_c.rs`.

Når polling i en renderloop er nødvendigt uden at vente på future, brug [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)'s `CtrlC`-lås:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Udløs Ctrl+C og Unix SIGTERM i hio runtime.
  if !sig.watch_shutdown() {
    // Nuværende tråd er ikke i hio runtime, signal ikke udløst.
    return;
  }
  loop {
    // Render én ramme; én atomar læsning pr. ramme, ingen future oprettes.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` og `hio_ctrl_c` deler samme signal-backend. Så længe `watch` / `watch_shutdown` ikke kaldes, installerer låsen selv ingen proceshåndterer og har ingen globale sideeffekter.

## Dynamisk kontrol

Hver indgangspoint leverer et klonerbart `CtlHandle` til det virtuelle netværk. Nedstrøms-opgaver kan tilføje/fjerne virtuelle IPv6-adresser og ruter eller justere MTU mens enheden kører.

Håndtaget indgiver én kommando og venter på at kontrolkerne anvender den: låsfri hele vejen, kommandoen flydes i stedet for kopieres, køen allokering kun ved udvidelse.

- Håndtag oprettet til en allerede afsluttet kørsel returnerer straks `Closed`.
- Håndtag oprettet før nogen runner ejer kontrollen tjener venter til næste kørsel, da det er tidspunktet hvor kontrolkerne eksisterer og behandler kommandoer.
- Kontrollen tjener lukker den nuværende generation ved kørselsafslutning og åbner en tom ny generation, så sene indgivelser i race får `Closed` i stedet for at aldrig besvares.

## Brugsdemonstration

### Brugerdefineret virtuelt netværk og dynamisk kontrol

Implementer `Vnet` til at behandle IPv6-pakker fra kernen, og brug `CtlSink` til at tilføje/fjerne adresser, ruter eller justere MTU i runtime:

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
    // Skriv initialt virtuelt IPv6-adresse ved montering.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Appender encapsulationsmarkør i forbeholdt trailer in-place uden at flytte lastdata.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Ved første pakke: tilføj adresse, ruter og juster MTU engang; efterfølgende batch gentager ikke systemskærm.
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

Fuldt kørbart eksempel ses i `examples/echo_mock.rs`.

### Lokal kørsel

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

`MockTunPair` befinder sig i `itun::mock` og re-eksporteres ikke fra crate-rod; `CtlServer`, `serve_local`, `run_pinned_with_stop` importeres direkte fra `itun`-rod.

### Flere virtuelle netværk deler ét netkort med fannout

Standardaktiveret `mux`-modul bruger `ClaimTable` til at validerer præfiks-overlap og udgive minimale kontrol-increment, fordeler via `MuxRouter` baseret på strømmecache til tilsvarende virtuelt netværk:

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
  // Det tredje parameter er enhedens egen MTU: den bruges til at gendanne når det sidste netværk der erklærede MTU forlader.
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

Fuldt eksempel ses i `examples/mux_demo.rs`.

## Grænseflade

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

Driver én kø og et virtuelt netværk på den nuværende kerne. Validerer først at `Vnet::spec` kan bære af poolblokke, monterer netværk, vevs modtag/sending, udfører `on_detach` efter stop eller fejl. Loop-fejl rapporteres med prioritet, ellers rapporteres afmonteringsfejl.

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

Kører bundet til kerner pr. `queue_cnt`, ét virtuelt netværk pr. kerne. `Placement` vælger CPU, standard prioriterer fysiske ydelseskerner. Uden stopkilde returneres kun ved enhedsfejl eller fannout-arbejdskerne afslutning.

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

Samme som `run_pinned`, men hver kerne får en stop future; når en fuldner udbredes stop og afsluttes med `Ok(())`. Kernetal, topologi og geometri valideres alle før enhed åbnes.

### `CtlServer::new`

Wrapper over et allerede åbent synkront enhedskontrolhåndtag. Hver enhedsker skal kun have én tjeneste-instans.

### `CtlServer::handle`

Opretter `CtlHandle` der peger på den nuværende kontrol-generation. Efter kørsel afslutning returnerer indgivelse `Closed`; håndtag oprettet før kørsel venter på næste kørsel.

### `CtlServer::ctl`

Låner det synkrone enhedshåndtag som tjenesten ejer, kan bruges til konfiguration før kørsel eller læsning tilbage efter kørsel.

### `CtlHandle`

Implementerer `CtlSink`, `'static + Send + Sync + Clone`. `submit` sender `CtlCmd` ind i låsfri kø og fuldner når kontrolkerne har anvendt det; genveje for adresse, ruter og MTU leveres af `CtlSink`.

### `stop::ctrl_c`

Venter på første Ctrl+C, på Unix venter samtidig på `SIGTERM`. Bruges som fabrik til `run_pinned_with_stop` eller stop future til `serve_local`. Hænger permanent hvis ingen signal-backend tilgængelig.

### `open_plat`

Åbner enhed pr. målplatform og returnerer `(PlatCtl, Vec<PlatQueue>)`. Linux bringer interface op; macOS åbner kø først og bygger derefter kontrolflade via navnet; Windows åbner eller opretter Wintun-adapter og session.

### `PlatCtl` / `PlatQueue`

Kompilertid-valgte platformskontrolhåndtag og køtyper: Linux er `LinuxTunCtl` / `LinuxTunQueue`, macOS er `MacTunCtl` / `MacTunQueue`, Windows er `WinTunCtl` / `WinTunQueue`. De implementerer henholdsvis `TunCtl` og `TunQueue<Batch = PktBatch>`.

### `Error`

Facade-lag fejl: `Tun(TunError)` forwarder kontraktfejl, `Io(std::io::Error)` forwarder runtime eller enhedens operativsystemfejl.

### `Result`

`Result<T>` er et alias for `std::result::Result<T, Error>`, `serve_local`, `run_pinned` og `run_pinned_with_stop` bruger det.

## Valgfrie egenskaber

- `mux` (standard): re-eksporterer `itun_mux` som `itun::mux`, bærer flere virtuelle netværk på ét netkort.
- `mock`: re-eksporterer `itun_mock` som `itun::mock`, tilbyder privilegiefri testenhed. `MockTunPair` kan kun importeres herfra.
- `hot`: re-eksporterer `elev` uændret; re-eksporterer `hotup` som `itun::hot` og `hotup::abi` som `itun::abi`, til forretningsforøgelse, systemtjenester, dynamisk bibliotek og eksekverbar fil opgradering.
- `full`: aktiverer `mux`, `hot` og `mock` samtidig.

## Ydelsestest detaljer

${ ./bench/detail.md }

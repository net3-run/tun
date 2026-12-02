# itun

Een cross-platform IPv6-virtual NIC façadebibliotheek op basis van [hio](https://atomgit.com/net3/hio).

Schildert applicatiecode af tegen kernelinterfaceverschillen tussen Linux, macOS en Windows; biedt een aan een core gebonden tx/rx-loop, single-core pakketpool, runtime-adres- en routebesturing, en de mogelijkheid om meerdere virtuele netwerken op één virtuele NIC te hosten.

Implementaties voor netwerk-, tunnel- en transportprotocollen hoeven alleen van deze crate af te hangen, zonder een platformbackend expliciet te hoeven kiezen.

## Prestatietests

${ ./bench.md }

## Modulestructuur

- [itun_trait](https://crates.io/crates/itun_trait): IPv6-apparaatbesturing, dynamische adres-/route-wijzigingen, en `TunQueue`- en `Vnet`-async contracten.
- [itun_pkt](https://crates.io/crates/itun_pkt): nul-clear single-core `PktPool` (standaard 128 bytes head-reservatie en 32 bytes tail-reservatie), IPv6-parsing/filtering, RFC 1071-controlsommen en GRO/GSO-engines.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` onafhankelijke per-core queues, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, `AF_NETLINK`-besturing en `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` in combinatie met `recvmsg_x` / `sendmsg_x` voor batch-gevectoriseerde I/O en BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun shared-memory ring aangekoppeld aan IOCP-wacht-packets, IP Helper geconfigureerd met `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): privilegevrije deterministische bidirectionele gesimuleerde NIC.
- [itun_mux](https://crates.io/crates/itun_mux): prefix-overlap-validatietabel, minimale controle-delta's en single-core flow-cache-demultiplexer (standaard ingeschakeld via de `mux`-feature).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): cross-platform privilege-escalatatie en systemdiensten, hot-upgrade-toezicht op shared libraries en executables, en async herwinning van oude versies (ingeschakeld via de `hot`-feature).

Platformbackends worden geselecteerd via compile-time aliassen `PlatCtl`, `PlatQueue` en `open_plat`; noch de pakketroute noch de besturingsroute bevat `dyn`-dispatch.

## Relatie met hio

Runtime, kanalen en signaalafhandeling zijn geünificeerd in [hio](https://atomgit.com/net3/hio); pakketblokallocatie is geünificeerd in [hio_buf](https://crates.io/crates/hio_buf).

Deze crate schakelt de `chan`- en `signal`-features van hio in:

- `CtlHandle` gebruikt de lock-free MPMC-kanaal en one-shot bevestigingseenheid van `hio::chan` om besturingsopdrachten van een willekeurige core naar de apparaatcore te sturen.
- `stop::ctrl_c` gebruikt de one-shot shutdown-observer van `hio::signal` en deelt dezelfde latch met het process-signaalbackend.

Elk platformbackend schakelt de `watch`-feature in en gebruikt `hio::watch::wait_raw_fd` om te wachten tot TUN-descriptors, besturingssockets of Wintun-events ready zijn, zonder busy-polling.

Applicatiecode hangt alleen van `itun` af, zonder hio-platformdrivers expliciet te hoeven selecteren of configureren.

## Uitvoeringsmodi

`run_pinned` neemt een `&TunCfg` en een closure die virtuele netwerken per index aanmaakt; `serve_local` neemt reeds geopende queues, een controlelaag, een pakketpool en een virtueel netwerk.

### `serve_local`

De huidige thread bezit exclusief één queue; tx en rx worden binnen dezelfde ronde geïnterleaved. Geschikt voor single-core forwarding, tests of scenario's waarin de aanroeper threads zelf beheert.

Het controlekanaal wordt concurrent op dezelfde core aangedreven, zodat besturingsopdrachten die lokaal of van een andere core worden ingediend de controlecore kunnen wekken, zonder timer-polling.

### `run_pinned`

Wordt per `queue_cnt` aan cores gebonden uitgevoerd. Het virtuele netwerk van elke core wordt door de closure per index gecreëerd; de closure wordt tweemaal aangeroepen: vóór het openen van het apparaat wordt alleen `Vnet::spec` gelezen om geometrie die niet past te verwerpen, daarna wordt op die core een echt draaiend exemplaar aangemaakt. Constructoren mogen geen exclusieve resources claimmen, want proefexemplaren worden direct gediscarded.

Correspondentie tussen aantal queues en aantal cores:

- Wanneer het aantal queues dat het backend retourneert gelijk is aan het aantal cores, bezit elke core exclusief één queue en stuurt het apparaat direct aan.
- Wanneer het backend slechts één queue exposeert (`utun`, Wintun), houdt core 0 het apparaat vast en waaier het packets uit naar de overige cores op basis van flow-hash.
- Een aantal queues dat noch het aantal cores noch 1 is (0, of meer dan één maar niet gelijk aan het aantal cores) wordt als onondersteund door het backend beschouwd: er wordt direct een fout geretourneerd in plaats van de resterende queues forced over meerdere cores te verdelen.

De fan-out-routekey is een unidirectionele vijf-tupel-hash; beide richtingen van dezelfde connectie belanden op verschillende cores, dus per-flow-toestand moet per richting gescheiden worden bijgehouden.

Wanneer een fan-out-link-kanaal vol is, wordt dit als NIC-niveau packetverlies behandeld, zonder de controlecore te blokkeren. Upstream-replies bezetten per batch maximaal circa `64 - 64/(aantal cores + 1)`, zodat er ruimte overblijft voor de eigen egress van deze core.

Egress op direct, fan-out-owner en worker-cores wordt concurrent gepold naast ontvangst/downstream: zelfs wanneer `poll_tun_tx` langdurig `Pending` is, kunnen packets nog ontvangen en shutdown nog gehanteerd worden; het moet cancelbaar zijn. Na `Ok(0)` wordt er gewacht tot de volgende ontvangst, reply of downstream-event voordat er opnieuw gepold wordt.

### Geometrievalidatie

De geometrie van de ontvangstbuffer wordt bepaald door `TunCfg`; `Vnet::spec` mag alleen minder eisen. Wanneer head-reservatie, tail-reservatie of MTU de geconfigureerde waarde overschrijdt, verwerpt `run_pinned` het netwerk vóór het openen van het apparaat en wordt het geen smalere blok dan toegezegd toegewezen.

`serve_local` heeft geen toegang tot `TunCfg`; deze vergelijking is de verantwoordelijkheid van de aanroeper.

### Afsluiting en fouten

Wanneer een willekeurige core eindigt (fout of stop), wordt stop naar de overige cores gerbroadcast; directe en fan-out gedraging zijn consistent.

Nadat alle cores zijn afgesloten, wordt de fout van de faalcore met de laagste index geretourneerd, niet de chronologisch eerstelijke; `Closed` is alleen een fallback—indien een echte fout aanwezig is, wordt die geretourneerd.

`run_pinned` heeft zelf geen stopparameter; de stopbron voltooit nooit, dus de run kan alleen eindigen met een fout. Voor een schone afsluiting gebruikt men `run_pinned_with_stop`; daarna volgen de cores de normale `on_detach`-flow en wordt `Ok(())` geretourneerd.

## Graceful shutdown

`run_pinned_with_stop` neemt een stopfactory. De factory wordt per core één keer aangeroepen, maar zodra **enig** future is voltooid, broadcast de runner het stop-evenement naar de overige cores; de opgeslagen permit van `Notify::notify_one` is voldoende om het "nog niet gepold"-venster te dekken, terwijl `notify_waiters` het evenement verliest wanneer er geen waiters zijn.

`itun::stop::ctrl_c` voltooit bij de eerste Ctrl+C en reageert op Unix ook op `SIGTERM`. Het moet voor het eerst binnen de hio-runtime gepold worden alvorens het wordt geactiveerd; backends die signalen niet kunnen activeren laten het future permanent hangen, waarmee het apparaat blijft draaien in plaats van een ontbrekende signaalvoorziening tot een stille afsluiting te maken.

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
  // De factory wordt per core één keer aangeroepen; is er een future voltooid dan worden alle cores gestopt.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

De controlelaag bestaat alleen op de core die de controlehandle bezit. Deze core blijft commando's verwerken tot `on_detach` van de overige cores is afgerond; het wachten op slot van de poort is gelimiteerd tot 5 seconden, zodat elke core tijdens detach adressen en routes kan opruimen. De terugkeer van de aanroep hangt echter nog steeds af van of de futures van de cores zijn afgerond; wanneer het netwerk zelf nooit terugkeert, wordt het niet forseen geannuleerd.

`serve_local` accepteert eveneens een `stop`-future. Zie `examples/ctrl_c.rs` voor een volledig lokaal gesimuleerd shutdown-voorbeeld.

Wanneer u in een renderloop moet pollen zonder een future af te wachten, gebruikt u de `CtrlC`-latch van [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Activeer Ctrl+C en Unix SIGTERM binnen de hio-runtime.
  if !sig.watch_shutdown() {
    // De huidige thread bevindt zich niet binnen de hio-runtime; signalen zijn niet geactiveerd.
    return;
  }
  loop {
    // Render één frame; per frame slechts één atomaire leest, er wordt geen future gecreëerd.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` en `hio_ctrl_c` delen hetzelfde signaalbackend. Zolang `watch` / `watch_shutdown` niet worden aangeroepen, installeert het bezitten van de latch zelf geen process-handler en ontstaan er geen globale bijwerkingen.

## Dynamische besturing

Elke entrypoint geeft een kloonbare `CtlHandle` aan het virtuele netwerk. Downstream-taken kunnen tijdens de draaitijd van het apparaat virtuele IPv6-adressen en routes toevoegen of verwijderen, of de MTU aanpassen.

De handle dient één opdracht in en wacht tot de controlecore haar toepast: doorlopend lock-free, de opdracht zelf wordt verplaatst in plaats van gekopieerd, en de queue wordt alleen bij groei toegewezen.

- Een handle die voor een reeds afgesloten run is gecreëerd, retourneert direct `Closed`.
- Een handle die is gecreëerd wanneer nog geen runner de controle-service bezit, wacht op de volgende run, want dan pas bestaat de controlecore en verwerkt zij opdrachten.
- De controle-service sluit bij einde run de huidige generatie en opent een nieuwe lege generatie, zodat late inzendingen in een race eveneens `Closed` krijgen in plaats van permanent onbeantwoord te blijven.

## Gebruiksdemo

### Aangepast virtueel netwerk en dynamische besturing

Implementeer `Vnet` om IPv6-pakketten van de kernel te verwerken, en gebruik `CtlSink` om adressen en routes toe te voegen of te verwijderen of de MTU aan te passen tijdens de runtime:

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
    // Schrijf bij attach het initiële virtuele IPv6-adres.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Voeg in de gereserveerde tail in-place encap-markeringen toe, zonder payload-data te hoeven verplaatsen.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Voeg bij het eerste pakket in één slag adressen en routes toe en pas de MTU aan; latere batches herhalen de syscalls niet.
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

Zie `examples/echo_mock.rs` voor een volledig draaibaar voorbeeld.

### Lokaal uitvoeren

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

`MockTunPair` bevindt zich in `itun::mock` en wordt niet heruitgevoerd op het crate-root; `CtlServer`, `serve_local` en `run_pinned_with_stop` worden rechtstreeks van het `itun`-root geïmporteerd.

### Multi-virtueel-netwerk demultiplexing over één NIC

Het standaard ingeschakelde `mux`-modul gebruikt `ClaimTable` om prefix-overlap te valideren en minimale controle-delta's door te geven, en distributeert via `MuxRouter` op basis van de flow-cache naar het betreffende virtuele netwerk:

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
  // De derde parameter is de eigen MTU van het apparaat: wordt gebruikt om te herstellen wanneer het laatste netwerk dat een MTU heeft gedeclareerd vertrekt.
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

Zie `examples/mux_demo.rs` voor een volledig voorbeeld.

## Interface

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

Stuurt op de huidige core één queue en één virtueel netwerk aan. Valideert eerst of `Vnet::spec` door poolblokken gedragen kan worden, monteert dan het netwerk, interleaveert tx/rx, en voert na stop of fout `on_detach` uit. Loop-fouten worden voorrangshalve gerapporteerd; anders wordt de detach-fout gerapporteerd.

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

Wordt per `queue_cnt` aan cores gebonden uitgevoerd, één virtueel netwerk per core. `Placement` kiest de CPU; standaard voor de fysieke performance-cores. Zonder stopbron kan alleen geretourneerd worden bij apparaatfout of afsluiting van een fan-out-worker-core.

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

Gelijk aan `run_pinned`, maar elke core krijgt een stop-future; is er een voltooid dan wordt stop gerbroadcast en eindigt de run met `Ok(())`. Aantal cores, topologie en geometrie worden vóór het openen van het apparaat gecontroleerd.

### `CtlServer::new`

Verpakt een reeds geopende synchrone apparaat-ctrlhandle. Per apparaatcore mag er slechts één service-exemplaar zijn.

### `CtlServer::handle`

Maakt een `CtlHandle` die op de huidige controle-generatie wijst. Na afloop van de run retourneren via deze handle ingediende opdrachten `Closed`; handles die vóór aanvang van de run zijn gecreëerd, wachten op de volgende run.

### `CtlServer::ctl`

Leent de synchrone apparaathandle die door de service wordt bezeten; bruikbaar voor pre-run-configuratie of post-run-lezen.

### `CtlHandle`

Implementeert `CtlSink`, `'static + Send + Sync + Clone`. `submit` duwt een `CtlCmd` in de lock-free queue en voltooit nadat de controlecore hem heeft toegepast; handige methoden voor adressen, routes en MTU worden door `CtlSink` geleverd.

### `stop::ctrl_c`

Wacht op de eerste Ctrl+C en, op Unix, tegelijk op `SIGTERM`. Gebruikt als factory voor `run_pinned_with_stop` of als stop-future voor `serve_local`. Hangt permanent wanneer er geen signaalbackend beschikbaar is.

### `open_plat`

Opent het apparaat voor het doelplatform en retourneert `(PlatCtl, Vec<PlatQueue>)`. Linux brengt de interface up; macOS opent eerst de queue en vestigt vervolgens de controlelaag via de naam ervan; Windows opent of creëert een Wintun-adapter en sessie.

### `PlatCtl` / `PlatQueue`

Compile-time geselecteerde platform-ctrlhandle- en queue-types: `LinuxTunCtl` / `LinuxTunQueue` voor Linux, `MacTunCtl` / `MacTunQueue` voor macOS, `WinTunCtl` / `WinTunQueue` voor Windows. Deze respectievelijk implementeren `TunCtl` en `TunQueue<Batch = PktBatch>`.

### `Error`

Façade-laag-fouten: `Tun(TunError)` forwardt contract-fouten, `Io(std::io::Error)` forwardt runtime- of apparaat-OS-fouten.

### `Result`

`Result<T>` is een alias voor `std::result::Result<T, Error>`; wordt gebruikt door `serve_local`, `run_pinned` en `run_pinned_with_stop`.

## Optionele features

- `mux` (standaard): heruit `itun_mux` als `itun::mux`, waarmee meerdere virtuele netwerken op één NIC worden gehost.
- `mock`: heruit `itun_mock` als `itun::mock`, biedt een privilegevrij testapparaat. `MockTunPair` kan uitsluitend hieruit worden geïmporteerd.
- `hot`: heruit `elev` ongewijzigd; heruit `hotup` als `itun::hot` en `hotup::abi` als `itun::abi`, voor privilege-escalatatie, systemdiensten en hot-upgrade van shared libraries en executables.
- `full`: schakelt `mux`, `hot` en `mock` tegelijk in.

## Prestatietest-details

${ ./bench/detail.md }

# itun

'n Kruisplatform-IPv6-virtuele-netwerkkaart-fasiladeboek op [hio](https://atomgit.com/net3/hio) gebaseer.

Skerms bedryfskodes teen kern-interface-verskille tussen Linux, macOS en Windows; verskaf kern-gebinde TX/RX-lusse, enkelkern-pakkette, loop-tyd adres- en roekingbeheer, en die vermoë om een virtuele netwerkkaart met verskeie virtuele netwerke te dra.

Implementasies van netwerk-, tunnel- en oordragprotokolle hoef net af te hang van hierdie crate; daar hoef nie direk 'n platform-agterkant te kies nie.

## Prestasie-evaluasie

${ ./bench.md }

## Moduulstruktuur

- [itun_trait](https://crates.io/crates/itun_trait): IPv6-toestelbeheer, dinamiese adres/roetewisselings, `TunQueue`- en `Vnet`-assinkontrakte.
- [itun_pkt](https://crates.io/crates/itun_pkt): Null-opgepoefde enkelkern-`PktPool` (standaard 128 byte kop-reservering en 32 byte stert-reservering), IPv6-ontleding en -filtering, RFC 1071-sommetalle en GRO/GSO-enjin.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` onafhanklike wagtye per kern, `IFF_VNET_HDR` TCP/UDP GSO/GRO-uitskakeling, `AF_NETLINK`-beheer en `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` in kombinasie met `recvmsg_x` / `sendmsg_x` vir bulk-vektoriseerde stuur- en ontvangoperasies en BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun gedeelde-geheue-ring gekoppel aan IOCP vir pakkets wagting, IP Helper geconfigureer met `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Privilege-vrye, deterministiese, tweerigting-simulering-netwerkkaart.
- [itun_mux](https://crates.io/crates/itun_mux): Voorskoot-oorlaptingverifikasietabel, minimale beheer-deltas en enkelkern-vloei-bewaar-afleier (standaard geaktiveer met die `mux`-eigenskap).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Kruisplatform-hefboom en stelseldienste, warm-opgraderingstoe-sien van dinamiese biblioteke en uitvoerbare lêers en assinkronie-herwinning van ou weergawes (geaktiveer met die `hot`-eigenskap).

Platform-agterkantte word gekies via kompyleertyd-aliasse `PlatCtl`, `PlatQueue` en `open_plat`; nog pakkette en nog beheerbane gebruik `dyn`-uitdaging.

## Verhouding met hio

Loop-tyd, kanale en seintelhandelword verenig in [hio](https://atomgit.com/net3/hio); pakkette-toe-deling word verenig in [hio_buf](https://crates.io/crates/hio_buf).

Hierdie crate aktiveer hio se `chan`- en `signal`-eigenskappe:

- `CtlHandle` gebruik `hio::chan` se sluitelose MPMC-kanaal en eenmalige antwoord-eenheids om beheerbewyse van enige kern na die toestelkern te lewer.
- `stop::ctrl_c` gebruik `hio::signal` se eenmalige opskaak-waarneming en deel dieselfde lughare met die prosesseseinte-agterkant.

Elke platform-agterkant aktiveer die `watch`-eigenskap en gebruik `hio::watch::wait_raw_fd` om te wag tot TUN-beskrywers, beheer-sokkels of Wintun-gebeure gereed is, sonder omdraai-polling.

Bedryfskodes hang slegs af van `itun`; dit hoef nie direk hio se platformbestuursprogramme te kies of te konfigureer nie.

## Uitvoeringstye

`run_pinned` aanvaar `&TunCfg` en 'n sluiting wat "per indeks 'n virtuele netwerk skep"; `serve_local` aanvaar reeds oop wagtye, beheervlak, pakkette en 'n virtuele netwerk.

### `serve_local`

Die huidige draad besit onuitsluitlik een wagty; TX en RX word binne dieselfde iterasie gemeng, geskik vir enkelkern-doorgewing, toetsing of scenarios waar die aanroeper die draede self bestuur.

Die beheerkanaal word konkurend op dieselfde kern gedryf, sodat plaaslik of kruis-kern ingedien beheerbewyse die beheerkern kan wakkermaak sonder om afhanklik te wees van getyde polling.

### `run_pinned`

Lop met kerne vasgebind volgens `queue_cnt`. Elke kern se virtuele netwerk word deur die sluiting per indeks geskep; die sluiting word twee keer aangeroop: voor die toestel oopmaak word slegs `Vnet::spec` gelees om geometrie wat nie inpas nie te heropeen, daarna word op daardie kern die werklik lopende instansie geskep. Die konstruksie mag nie uitsluitlike bronne beset nie, aangesien die soek-instansie onmiddellik weggooi word.

Wagty-aantal tot kern-aantal korratering:

- Wanneer die agterkant 'n wagty-aantal teruggestuur wat gelyk is aan die kern-aantal, besit elke kern onuitsluitlik een wagty en dryf die toestel direk.
- Wanneer die agterkant slegs een wagty blootstel (`utun`, Wintun), hou kern 0 die toestel en versprei pakkette na die res van die kerne volgens vloei-hash.
- As die wagty-aantal nie die kern-aantal is of 1 (0, of meer as een maar nie gelyk aan die kern-aantal), word dit as nie-ondersteun deur die agterkant beskou en 'n fout word direk teruggegee, in plaas daarvan om oorblibbenende wagtye dwingend onder verskeie kerne te verdeel.

Die verspreidingstoe-reeks is 'n eenrigting vyftupel-hash; die twee rigtings van dieselfde verbinding beland op verskillende kerne, dus moet per-vloei-toestand per rigting geskei word.

Wanneer 'n verspreidingskanaal vol is, word dit as 'n netwerkkaart-pakketverlies hanteer sonder om die beheerkern te blokkeer. Opstroom-response beset per bondel hoogstens ongeveer `64 - 64/(kern_aantal+1)`, wat ruimte vir die kern se eie uitgang oopmaak.

Direk, verspreidingseienaar en werkkern-uitgangte word alle konkurend met ontving/afstroom gepool: selfs wanneer `poll_tun_tx` lank `Pending` bly, kan pakkette nog ontvang en opskaak reageer word; dit moet kankerbaar wees. Na `Ok(0)` teruggegee, wag dit tot die volgende pakketontving, respoen of abstroomgebeurtenis voor dit weer pool.

### Geometrieverifikasie

Die geometrie van die ontvingspakke word deur `TunCfg` bepaal; `Vnet::spec` kan slegs minder eis. As kop-reservering, stert-reservering of MTU die konfigurasiewaarde oorskry, heropeen `run_pinned` die netwerk voor die toestel oopgemaak word en gee nie 'n blok oor wat smaller is as wat beloof is nie.

`serve_local` het nie toegang tot `TunCfg` nie; hierdie vergelyking is die aanroeper se verantwoordelikhed.

### Opskaak en foute

Wanneer enige kern eindig (fout of stop), word opskaak na die res van die kerne versprei; direkte en verspreidingse gedrag is konstant.

Nadat alle kerne klaar is, word die fout van die gefaalde kern met die laagste indeks teruggestuur, nie die chronologies eerste een nie; `Closed` dien slegs as 'n valstrook, en 'n werklike fout word teruggestuur wanneer een bestaan.

`run_pinned` het self geen opskaakparameter nie; die stopbronne voltooi nooit, dus kan dit slegs met 'n fout eindig. Vir skoon opskaak, gebruik `run_pinned_with_stop`; ná voltooiing gaan elke kern deur die normale `on_detach` en gee `Ok(())` terug.

## Graceful opskaak

`run_pinned_with_stop` aanvaar 'n opskaakfabriek. Die fabriek word een keer per kern aangeroop, maar sodat **enige** future voltooi, versprei die loper die stopgebeurtenis na die res van die kerne; `Notify::notify_one` se opgeberg toelating is voldoende om die "nog nie gepool nie"-venster te dek, terwyl `notify_waiters` die gebeurtenis verloor wanneer daar geen wagters is nie.

`itun::stop::ctrl_c` voltooi by die eerste Ctrl+C en reageer ook op `SIGTERM` op Unix. Dit moet binne die hio loop-tyd die eerste keer gepool word om te bewapen; agterkantte wat seint nie kan bewapen nie, sal die future permanent opskort hou, sodat die toestel in bedryf bly in plaas daarvan om ontbrekende seintelfasiliteite in 'n stil opskaak te verander.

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
  // Die fabriek word een keer per kern aangeroop; enige future wat voltooi stop alle kerne.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Die beheervlak bestaan slegs op die kern wat die beheershendel hou. Daardie kern gaan bevels hanteer totdat die res van die kerne se `on_detach` eindig; die wag vir poonthet het 'n 5-sekonde limiet, sodat elke kern adresse en roetes in sy detach skoonmaak kan. Die aanroep se terugkeer hang egter steeds af van of elke kern se future eindig; as die netwerk self nooit terugkeer nie, word dit nie gedwing opgehef nie.

`serve_local` aanvaar ook 'n `stop`-future. Sien `examples/ctrl_c.rs` vir 'n volledige plaaslike simulering-opskaakvoorbeeld.

Wanneer jy in 'n renderlus moet pool sonder om 'n future te wag, gebruik [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) se `CtrlC`-lughare:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Bewapen Ctrl+C en Unix SIGTERM binne die hio loop-tyd.
  if !sig.watch_shutdown() {
    // Die huidige draad is nie binne die hio loop-tyd nie; seint is nie bewapen nie.
    return;
  }
  loop {
    // Render een raam; doen per raam slegs een atoom-leesing en skep nie 'n future nie.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` en `hio_ctrl_c` deel dieselfde seint-agterkant. Solank `watch` / `watch_shutdown` nie aangeroop word nie, installeer die lughare self nie 'n prosessseintehanter nie en veroorsaak geen globale negeeffekte nie.

## Dinamiese beheer

Elke ingangspunt oorhandig 'n kloonbare `CtlHandle` aan die virtuele netwerk. Afstroomtakke kan virtuele IPv6-adresse en roetes by- of afskaf, of MTU aanpas terwyl die toestel loop.

Die hendel dien 'n bevel in en wag tot die beheerkern dit toepas: sluiteloos regdeur, die bevel self word beweeg in plaas daarvan om gekopieer te word, en die wagty word slegs by uitbreiding toegewys.

- 'n Hendel wat vir 'n reeds afgekeurde loop geskep is, gee onmiddellik `Closed` terug.
- 'n Hendel wat geskep word terwyl nog geen loper die bediening hou nie, wag vir die volgende loop, want dat is wanneer die beheerkern bestaan en bevels hanteer.
- Die bediening sluit die huidige generasie by loop-einde en maak 'n nuwe leë generasie oop, sodat 'n laat inskrywing in 'n wedloop ook `Closed` kry in plaas daarvan om nooit geantwoord te word nie.

## Gebruiksdemo

### Eie virtuele netwerk en dinamiese beheer

Implementeer `Vnet` om IPv6-pakkette van die kern te hanteer, en gebruik `CtlSink` om adresse, roetes of MTU by- of afskaf of aanpas by loop-tyd:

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
    // Skryf die aanvanklike virtuele IPv6-adres by montage.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Voeg inkapselingstems by in die gereserveerde stert in plek, sonder om beldata te beweeg.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // By die eerste pakket, voeg eenmaal 'n adres, roete by en pas MTU aan; latere bates herhaal nie die stelselaanroep nie.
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

Sien `examples/echo_mock.rs` vir 'n volledige uitvoerbare voorbeeld.

### Plaaslike uitvoering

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

`MockTunPair` is geleë in `itun::mock`, nie by die crate-woort heruitgevoer nie; `CtlServer`, `serve_local` en `run_pinned_with_stop` word direk vanaf die `itun`-woort ingevoer.

### Gedeelde enkele-NIC-deming vir verskeie virtuele netwerke

Die `mux`-moduul, standaard geaktiveer, gebruik `ClaimTable` om voorskoot-oorlapting te verifieer en minimale beheer-deltas uit te lewer, en versprei via `MuxRouter` se stroombewaar na die ooreenstemkende virtuele netwerk:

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
  // Die derde parameter is die toestel se eie MTU: word gebruik om te herstel wanneer die laaste netwerk wat MTU verklaar weggaan.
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

Sien `examples/mux_demo.rs` vir 'n volledige voorbeeld.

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

Dryf op die huidige kern een wagty en een virtuele netwerk. Eers verifieer dat `Vnet::spec` deur poelblokkies gedra kan word, dan word die netwerk gemonteer, TX/RX gemeng, en `on_detach` word na stop of fout uitgevoer. Lusfaling word voorkeur gegee, anders word ontmonteerfaling gerapporteer.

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

Lop met kerne vasgebind volgens `queue_cnt`, een virtuele netwerk per kern. `Placement` kies die CPU, standaard met fisiese prestatiekern eerste. Sonder 'n stopbronne kan dit slegs by toestelfout of verspreidingswerkkern-einde terugkeer.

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

Dieselfde as `run_pinned`, maar elke kern kry 'n stop-future; enige een wat voltooi versprei stop en eindig met `Ok(())`. Kern-aantal, topologie en geometrie word almal v

### `CtlServer::new`

Pak 'n reeds oopgemaakte sinkrone toestelbeheerhendel in. Elke toestelkern moet slegs een bedieninginstansie hê.

### `CtlServer::handle`

Skep 'n `CtlHandle` wat na die huidige beheergenasie wys. Na loop-einde gee die hendel `Closed` terug wanneer 'n bevel ingedien word; 'n hendel wat vóór loop-begin geskep word, wag vir die volgende loop.

### `CtlServer::ctl`

Leen die sinkrone toestelhandvatsel wat die bediening hou; kan gebruik word vir voorloop-konfiguratie of na-loop-teruglees.

### `CtlHandle`

Implementeer `CtlSink`, `'static + Send + Sync + Clone`. `submit` plaas `CtlCmd` in 'n sluitelose wagty en voltooi nadat die beheerkern dit toepas; adres-, roete- en MTU-snelmetodes word deur `CtlSink` verskaf.

### `stop::ctrl_c`

Wag vir die eerste Ctrl+C en wag op Unix gelyktyds vir `SIGTERM`. Gebruik as die fabriek vir `run_pinned_with_stop` of die stop-future vir `serve_local`. Hang permanent op as geen seintel-agterkant beskikbaar is nie.

### `open_plat`

Maak die toestel oop volgens die teikensplatform en gee `(PlatCtl, Vec<PlatQueue>)` terug. Linux trek die koppelvlak op; macOS maak eers wagtye oop en bou dan die beheervlak via sy naam; Windows maak of skep 'n Wintun-adapter en -sessie.

### `PlatCtl` / `PlatQueue`

Kompyleertyd-geslekte platformbeheerhendel- en wagty-tipes: Linux is `LinuxTunCtl` / `LinuxTunQueue`, macOS is `MacTunCtl` / `MacTunQueue`, Windows is `WinTunCtl` / `WinTunQueue`. Die twee implementeer respektiewelik `TunCtl` en `TunQueue<Batch = PktBatch>`.

### `Error`

Fasilade-laagfoute: `Tun(TunError)` keer kontrakfaling terug, `Io(std::io::Error)` keer loop-tyd- of toestel-betrieëstelselfout terug.

### `Result`

`Result<T>` is 'n alias vir `std::result::Result<T, Error>`; `serve_local`, `run_pinned` en `run_pinned_with_stop` gebruik dit.

## Opsionale eienskappe

- `mux` (standaard): Voer `itun_mux` uit as `itun::mux`, dra verskeie virtuele netwerke op 'n enkele netwerkkaart.
- `mock`: Voer `itun_mock` uit as `itun::mock`, verskaf 'n privilege-vrye toetstoestel. `MockTunPair` kan slegs hieruit ingevoer word.
- `hot`: Voer `elev` ongewysig uit; voer `hotup` uit as `itun::hot` en `hotup::abi` uit as `itun::abi`, vir hefboom, stelseldienste, en warm-opgradering van dinamiese biblioteke en uitvoerbare lêers.
- `full`: Aktiveer `mux`, `hot` en `mock` gelyktydig.

## Prestasie-evaluasiebeskrywings

${ ./bench/detail.md }

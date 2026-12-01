# itun

Ett plattformsoberoende IPv6-virtuellt nätverkskort-façadbibliotek baserat på [hio](https://atomgit.com/net3/hio).

Skyddar affärskoden för skillnader i kärnsgränssnitt mellan Linux, macOS och Windows. Tillhandahåller en kärnbinds sänd-/mottagningscykel, en enkärnspaketspool, adress- och ruttstyrning vid körtid samt möjlighet att bära flera virtuella nätverk på ett enda virtuellt nätverkskort.

Nätverk-, tunnel- och transportsprotollimplementeringar kräver endast beroende av det här crate:t. Plattformsspecifik backend behöver inte väljas direkt.

## Prestandämätning

${ ./bench.md }

## Modulstruktur

- [itun_trait](https://crates.io/crates/itun_trait): IPv6-enhetskontroll, dynamiska adress-/ruttändringar, `TunQueue` och `Vnet` async-kontrakt.
- [itun_pkt](https://crates.io/crates/itun_pkt): Nollinitierad enkärnspool `PktPool` (128 bytes huvudreservering och 32 bytes svansreservering som standard), IPv6-parsning och filtrering, RFC 1071 kontrollsumma samt GRO/GSO-motor.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` med oberoende köer per kärna, `IFF_VNET_HDR` TCP/UDP GSO/GRO-avlastning, `AF_NETLINK`-kontroll och `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` med `recvmsg_x` / `sendmsg_x` för vektoriserad sändning/mottagning i partier samt BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun med delat minnesring ansluten till IOCP för paketsamling, IP Helper-konfiguration `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Privilegiefri, deterministisk dubbriktad simulerad nätverkskort.
- [itun_mux](https://crates.io/crates/itun_mux): Prefixöverlappningsvalideringstabell, minimala kontrollinkrement och enkärnströfcacheläggd distributionsrouter (aktiverad som standard med `mux`-egenskapen).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Plattformsoberoende behörighetsupphöjning och systemtjänster, hot-upgraderingsövervakning av dynamiska bibliotek och körbara filer samt asynkron återhämtning av äldre versioner (aktiverad med `hot`-egenskapen).

Plattformsspecifika backends väljs via kompileringsstidsaliasen `PlatCtl`, `PlatQueue`, `open_plat`. Varken paketspar eller kontrollspår använder `dyn`-distribution.

## Relation till hio

Körning, kanaler och signalhantering är samordnade i [hio](https://atomgit.com/net3/hio), paketblocktilldelning i [hio_buf](https://crates.io/crates/hio_buf).

Det här crate:t aktiverar hios `chan`- och `signal`-egenskaper:

- `CtlHandle` använder `hio::chan` låslös MPMC-kanal med engångssvarsceller för att skicka kontrollkommandon från godtycklig kärna till enhetskärnan.
- `stop::ctrl_c` använder `hio::signal` engångsstoppbevakning och delar samma latch med processsignal-backenden.

Varje plattformsspecifik backend aktiverar `watch`-egenskapen och använder `hio::watch::wait_raw_fd` för att vänta på att TUN-beskrivaren, kontrollsocketten eller Wintun-händelsen ska vara redo, utan tomgångspolling.

Affärskoden beror endast på `itun` och behöver inte direkt välja eller konfigurera hios plattformsspecifika drivrutiner.

## Körningssätt

`run_pinned` tar emot `&TunCfg` och ett stänguttryck som "skapar virtuella nätverk per index". `serve_local` tar emot en redan öppnad kö, kontrollsnitt, paketspool och ett virtuellt nätverk.

### `serve_local`

Aktuella tråden har exklusiv tillgång till en kö. Sändning och mottagning växelverkar i samma runda. Lämpligt för enkärnsförmedling, test eller scenarier där anroparen själv hanterar trådar.

Kontrollkanalen drivs parallellt på samma kärna, varmed lokalt eller mellan-kärnor inlämnade kontrollkommandon kan vakna kontrollkärnan utan att bero av tidsbaserad polling.

### `run_pinned`

Köras kärnbinds enligt `queue_cnt`. Varje kärnas virtuella nätverk skapas av stänguttrycket per index. Stänguttrycket anropas två gånger: före enheten öppnas läses endast `Vnet::spec` för att avvisa geometri som inte ryms, och därefter skapas en verklig körinstans på kärnan. Konstruktorn får inte ta i exklusiva resurser eftersom sonderingsinstansen omedelbart skrapas.

Mappning mellan antalet köer och kärnor:

- När backenden returnerar lika många köer som kärnor, exkluderas varje kö till en kärna och enheten drivs direkt.
- När backenden bara exponerar en kö (`utun`, Wintun) innehar kärna 0 enheten och sprider paket via strömhash till övriga kärnor.
- När antalet köer varken är lika med kärnantalet eller 1 (0, eller fler än en men inte lika med kärnantalet) anses backenden icke-stödande. Ett fel rapporteras direkt, istället för att tvinga fördela återstående köer till flera kärnor.

Spridnyckeln för distribution är en unidirektional femtupelhash. Båda riktningar för samma anslutning hamnar på olika kärnor, varmed strömstaten måste skiljas per riktning.

När kanalen för spridningsledningen är full behandlas det som nätverkskortspaketförlust utan att blockera kontrollkärnan. Utriktade svar upptar högst cirka `64 - 64/(antal kärnor+1)` per parti, för att reservera utrymme för kärnans egen utgång.

Utgångarna för direktupplänkning, spridningsägare och arbetskarlar pollas parallellt med inkommande paket/nedström: även när `poll_tun_tx` är långvarigt `Pending` kan paket mottas och stopp svaras på. Det måste vara avbrottbart. Efter att ha returnerat `Ok(0)` väntas till nästa mottagning, svar eller nedströms händelse innan pollning återupptas.

### Geometrivalidering

Inkommande buffertens geometri bestäms av `TunCfg`, och `Vnet::spec` kan endast bea mindre. När huvudreservering, svansreservering eller MTU överstiger konfigurerat värde avvisar `run_pinned` nätverket innan enheten öppnas, och lämnar aldrig ut ett smalare block än det som lovat.

`serve_local` har inte tillgång till `TunCfg`. Ansvaret för denna jämförelse åligger anroparen.

### Stopp och fel

När vilken som helst kärna avslutas (fel eller stopp) sänds stoppet till övriga kärnor. Beteendet är likvärdigt för direktupplänkning och spridning.

När allt avslutats returneras felet för den misslyckade kärna med lägst index, snarare än den tidsmässigt tidigaste. `Closed` fungerar endast som sista utväg. När ett verkligt fel finns returneras det.

`run_pinned` i sig har ingen stopp-parameter. Stoppkällan är aldrig klar, så körningen kan bara avslutas med fel. För ett rent stopp används `run_pinned_with_stop`. Vid avslutning följer varje kärna normal `on_detach` och returnerar `Ok(())`.

## Mjuk avstängning

`run_pinned_with_stop` tar emot en stoppfabrik. Fabriken anropas en gång per kärna, men när **vilken som helst** future slutförs bär runner stopphändelsen till övriga kärnor. `Notify::notify_one` sparade tillstånd är tillräckligt för att täcka fönstret där "ännu inte poltat", medan `notify_waiters` förbrukar händelser om det inte finns väntande.

`itun::stop::ctrl_c` slutförs vid första Ctrl+C. På Unix svarar det också på `SIGTERM`. Det måste pollas första gången inom hios körtid för att armeras. Backends som inte kan armera signalen låter futuren hänga permanent, vilket håller enheten igång istället för att behandla avsaknad signalsystem som ett tyst stopp.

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
  // Fabriken anropas en gång per kärna. När någon future slutförs stoppas alla kärnor.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Kontrollsnittet finns endast på kärnan som innehar kontrollhandtaget. Denna kärna behandlar kommandon fram tills övriga kärnors `on_detach` är slutfört. Väntan på portstängning har en 5 sekunders gräns, varmed alla kärnor kan rensa adresser och rutter vid detach. Återkommet beror dock fortfarande på om respektive kärnas future slutförs. Ett nätverk som aldrig returnerar avbryts inte tvångsmässigt.

`serve_local` accepterar också en `stop`-future. Ett komplett exempel för lokalt simulerat stopp finns i `examples/ctrl_c.rs`.

När polling i renderingsloop utan att vänta på future krävs, använd [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)s `CtrlC`-latch:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Armera Ctrl+C och Unix SIGTERM inom hios körtid.
  if !sig.watch_shutdown() {
    // Aktuella tråden är inte i hios körtid. Signalen är inte armerad.
    return;
  }
  loop {
    // Rendera en bildruta. Endast en atomär läsning per bildruta. Inga futures skapas.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` och `hio_ctrl_c` delar samma signalbackend. Så länge `watch` / `watch_shutdown` inte anropas installerar latchedet i sig ingen processhanterare och orsakar inga globala biverkningar.

## Dynamisk kontroll

Varje ingångspunkt lämnar ett klonbar `CtlHandle` till det virtuella nätverket. Nedströmsuppgifter kan lägga till eller ta bort virtuella IPv6-adresser och rutter medan enheten är igång, eller justera MTU.

Handtaget inlämnar ett kommando och väntar tills kontrollkärnan tillämpat det. Låslöst genomgående. Kommandot flyttas i stället för att kopieras, och kön tilldelas endast vid expansion.

- Ett handtag som skapas för en avslutad körning returnerar omedelbart `Closed`.
- Ett handtag som skapas innan någon runner innehar kontrolltjänsten väntar på nästa körning, det är då kontrollkärnan finns och hanterar kommandon.
- Kontrolltjänsten stänger den aktuella generationen och öppnar en ny tom generation vid körningens slut. Även sena inlämningar i en race-kondition får därmed `Closed` istället för att vänta för evigt.

## Användningsexempel

### Anpassat virtuellt nätverk med dynamisk kontroll

Implementera `Vnet` för att hantera IPv6-paket från kärnan och via `CtlSink` lägg till, ta bort adresser, rutter eller justera MTU vid körtid:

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
    // Skriv de initiala virtuella IPv6-adresserna vid montering.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Lägg till kapslingsmarkörer i den reserverade svansen på plats, utan att flytta lastdata.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Vid första paketet läggs adress, rutt och MTU justering till på en gång. Därefter upprepas inte systemanropen för följande partier.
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

Ett komplett körbart exempel finns i `examples/echo_mock.rs`.

### Lokal körning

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

`MockTunPair` finns i `itun::mock` och exporteras inte om i crate-rötten. `CtlServer`, `serve_local`, `run_pinned_with_stop` importeras direkt från `itun`-rötten.

### Flera virtuella nätverk som delar ett nätverkskort – distribution

`mux`-modulen, som är aktiverad som standard, använder `ClaimTable` för att validera prefixöverlappningar och distribuera minimala kontrollinkrement. Genom `MuxRouter` skickas paket per ström-cache till respektive virtuella nätverk:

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
  // Tredje parametern är enhetens egen MTU. Det sista nätverket som deklarerade MTU använder den för återställning vid avslut.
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

Ett komplett exempel finns i `examples/mux_demo.rs`.

## Gränssnitt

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

Driva en kö och ett virtuellt nätverk på aktuell kärna. Validera först att `Vnet::spec` kan bäras av poolblock, montera därefter nätverket, växelverka sändning/mottagning och utför `on_detach` vid stopp eller fel. Loopfel rapporteras med högre prioritet, annars rapporteras avlastningsfel.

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

Kör kärnbinds enligt `queue_cnt` med ett virtuellt nätverk per kärna. `Placement` väljer CPU. Som standard prioriteras fysiska prestandakärnor. Utan stoppkälla kan körningen endast avslutas vid enhetsfel eller när en spridningsarbetskärna avslutas.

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

Samma som `run_pinned`, men varje kärna får en stopp-future. När någon slutförs bär stoppet till övriga kärnor och avslutas med `Ok(())`. Kärnantal, topologi och geometri valideras före enheten öppnas.

### `CtlServer::new`

Inslår ett redan öppnat synkront enhetskontrollhandtag. Varje enhetskärna ska ha endast en tjänstinstans.

### `CtlServer::handle`

Skapar en `CtlHandle` som pekar på den aktuella kontrollgenerationen. Efter körningens slut returnerar handtaget `Closed` vid kommandoinlämning. Ett handtag skapat före körningen väntar på nästa körning.

### `CtlServer::ctl`

Lånar det synkront enhetshandtag som tjänsten innehar. Kan användas för konfigurering före körning eller läsvärde efter körning.

### `CtlHandle`

Implementerar `CtlSink`, `'static + Send + Sync + Clone`. `submit` sänder in `CtlCmd` till låslös kö och slutförs när kontrollkärnan har tillämpat det. Snabbmetoder för adress, rutt och MTU tillhandahålls av `CtlSink`.

### `stop::ctrl_c`

Väntar på första Ctrl+C. På Unix väntar det också på `SIGTERM`. Används som fabrik för `run_pinned_with_stop` eller som stopp-future för `serve_local`. Hänger permanent om ingen signalbackend är tillgänglig.

### `open_plat`

Öppna enheten för måttplattformen och returnera `(PlatCtl, Vec<PlatQueue>)`. Linux reser gränssnittet. macOS öppnar först kön och bygger sedan kontrollsnittet från dess namn. Windows öppnar eller skapar Wintun-adapter och session.

### `PlatCtl` / `PlatQueue`

Plattformsspecifika kontrollhandtag och kötyper valda vid kompileringsstid: Linux använder `LinuxTunCtl` / `LinuxTunQueue`, macOS `MacTunCtl` / `MacTunQueue`, Windows `WinTunCtl` / `WinTunQueue`. De implementerar respektive `TunCtl` och `TunQueue<Batch = PktBatch>`.

### `Error`

Façalagsfel: `Tun(TunError)` vidarebefordrar kontraktmisslyckande, `Io(std::io::Error)` vidarebefordrar körtids- eller enhetens operativsystemsfel.

### `Result`

`Result<T>` är ett alias för `std::result::Result<T, Error>`, som används av `serve_local`, `run_pinned` och `run_pinned_with_stop`.

## Valfria egenskaper

- `mux` (standard): Exporterar om `itun_mux` som `itun::mux`. Bära flera virtuella nätverk på ett nätverkskort.
- `mock`: Exporterar om `itun_mock` som `itun::mock`. Tillhandahåller privilegiefria testenheter. `MockTunPair` kan endast importeras härifrån.
- `hot`: Exporterar om `elev` som den är. Exporterar om `hotup` som `itun::hot` och `hotup::abi` som `itun::abi`. Används för behörighetsupphöjning, systemtjänster, dynamiska bibliotek och hot-upgradering av körbara filer.
- `full`: Aktiverar `mux`, `hot` och `mock` samtidigt.

## Prestandämätning – detaljer

${ ./bench/detail.md }

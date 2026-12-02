# itun

Interplatforma fasaĵa biblioteko de vortua IPv6 retkarto, bazita sur [hio](https://atomgit.com/net3/hio).

Kaŝas de la afara kodo la kernajn interfaco-diferencojn de Linux, macOS kaj Windows; ofertas send-ricevan ciklon ligitan al kerno, unkernan paketo-pulton, funkciatempajn adres- kaj veturado-regojn, kaj la kapablon ke unu vortua retkarto portu plurajn vortuajn retarojn.

Por kovri retn, tunelajn kaj transsendajn protokol-implementojn, sufiĉas dependi de ĉi tiu crate; ne necesas rekte elekti platforman fonaĵon.

## Prestaĵa pruvo

${ ./bench.md }

## Modula strukturo

- [itun_trait](https://crates.io/crates/itun_trait): IPv6-ekipa regado, dinamika adres- kaj veturado-ŝanĝo, `TunQueue` kaj `Vnet` asinkrona kontrakto.
- [itun_pkt](https://crates.io/crates/itun_pkt): nul-klerigita unkerna `PktPool` (defaŭte 128 bajtoj kapa rizervo kaj 32 bajtoj vuala rizervo), IPv6-uzo filtrado, RFC 1071 kontrolsumo kaj GRO/GSO motoro.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` sendependaj vikoj per kerno, `IFF_VNET_HDR` TCP/UDP GSO/GRO forŝargado, `AF_NETLINK` regado kaj `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` kun `recvmsg_x` / `sendmsg_x` grupvektora sendo-ricevo kaj BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun kongita memora ringo konektita al IOCP por atendaj pakaĵoj; IP Helper konfiguras `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Senprivilegia, determinisma, duflanka simulacia retkarto.
- [itun_mux](https://crates.io/crates/itun_mux): Prefiksa superpoziĝ-kontrola tabelo, minimuma regula inkremento kaj unkerna flu-kaŝmemo diverterilo (defaŭte enŝaltita kun la `mux` trajto).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Interplatforma rajtaltigo kaj sistemservoj; dinamika biblioteko kaj exekebla dosiero varma promocio-subteno kaj asinkrona nuligo de malnovaj versioj (enŝaltita kun la `hot` trajto).

Platformaj fonaĵoj estas elektitaj per kompilatempe alinomoj `PlatCtl`, `PlatQueue`, `open_plat`; neniu paketo-vojo aŭ regvojo havas `dyn`-distribuiĝon.

## Rilato kun hio

Funkciatempo, kanaloj kaj signala procezado estas unuecigitaj en [hio](https://atomgit.com/net3/hio); paketo-bloka aloko unuecigita en [hio_buf](https://crates.io/crates/hio_buf).

Ĉi tiu crate malfermas la `chan` kaj `signal` trajtojn de hio:

- `CtlHandle` uzas senŝlosan MPMC-kanalon de `hio::chan` kaj unufojan responduelon por sendi regulajn instruktojn de iu ajn kerno al la ekipa kerno.
- `stop::ctrl_c` uzas unufojan halta-observon de `hio::signal` kaj komumas la saman ŝlosilon kun la proceza signala fonaĵo.

Platformaj fonaĵoj ĉiu malfermas la `watch` trajton, uzante `hio::watch::wait_raw_fd` por atendi TUN-priskribilon, regulan tuseton aŭ Wintun-eventon preta, sen sencela enketo.

La afara kodo dependas nur de `itun`, kaj ne bezonas rekte elekti aŭ agordi la platforman ŝoforon de hio.

## Rulmaniero

`run_pinned` ricevas `&TunCfg` kaj fermon kiu kreas vortuan reton laŭ indico; `serve_local` ricevas jam malfermitan vicon, regflankon, paketo-pulton kaj unu vortuan reton.

### `serve_local`

La nuna gredo ekskluzive tenas unu vicon; sendo kaj ricevo intermetiĝas en la sama rondo, taŭge por unkerna transsendo, testado aŭ scenoj kie la vokanto mem administras greddojn.

La regula kanalo estas konkurrece operata sur la sama kerno, do regulaj instruktoj submetitaj loka aŭ interkernaj vekiĝas la regulan keron, ne dependante de perioda enketo.

### `run_pinned`

Ruladi laŭ `queue_cnt` ligita al kerno. La vortua reto de ĉiu kerno estas kreita de la fermo laŭ indico; la fermo estas vokata dufoje: antaŭ malfermi la aparaton, nur legi `Vnet::spec` por refuzi neenmeteblan geometrion, poste krei vere ekzistantan instancon sur tiu kerno. La konstruilo ne povas okupi ekskluzivajn fontojn, ĉar la esplora instanco estas forĵetita tuj.

Korespondado inter viko-nombro kaj kerno-nombro:

- Kiam la nombro de vikoj revenitaj de la fonaĵo egalas la kerno-nombron, ĉiu kerno ekskluzive tenas unu vicon kaj rekte operas la aparaton.
- Kiam la fonaĵo ekspozicias nur unu vicon (`utun`, Wintun), la 0-a kerno tenas la aparaton kaj disvastigas pakaĵojn al la restaj kernoj laŭ la flu-haŝo.
- Viko-nombro kiu ne estas kerno-nombro kaj ne estas 1 (0, aŭ pli ol unu sed ne egala al kerno-nombro) konsideratas neapogita de la fonaĵo; eraro raportatas rekte, anstataŭ force dividi la restan vicon inter pluraj kernoj.

La disvastiga veturo-ŝlosilo estas unudirekta kvin-tupla haŝo; la du direktoj de la sama konekto falas al malsamaj kernoj, do la per-flu stato devas esti apartigita laŭ direkto.

Kiam la kanalo de la disvastiga vojo plenas, pakaĵoj perdas laŭ retkarto, ne blokante la regulan keron. Supiranta respondo per parto okupas maksimume ĉirkaŭ `64 - 64/(kerno-nombro+1)`, lasante spacon por la propra elirejo de tiu kerno.

Rekta konekto, disvastiga posedanto kaj la elirejoj de laboraj kernoj ĉiuj konkurrece enketas kun ricevo/malsupiranta: kiam `poll_tun_tx` longe restas `Pending`, ricevo kaj halta respondo daŭras; ĝi devas esti nuligebla. Post retno de `Ok(0)`, atendas la sekvan ricevon, respondon aŭ malsupiran eventon por reenkveti.

### Geometria kontrolo

La geometrio de la riceva bufero estas decida per `TunCfg`; `Vnet::spec` povas peti nur malpli. Kiam kapa rizervo, vuala rizervo aŭ MTU superas la agordan valoron, `run_pinned` refuzas tiun reton antaŭ malfermi la aparaton, ne donante pli mallargan blokon ol promesita.

`serve_local` ne ricevas `TunCfg`; tiu komparo estas la respondeco de la vokanto.

### Haltado kaj eraroj

Iu ajn kerno finante (eraro aŭ stop) dissendas haltadon al la restaj kernoj; rekta konekto kaj disvastigo havas kongruan konduton.

Post foriro de ĉiuj, raportas la eraron de la malsukcesa kerno kun la plej malgranda indico, ne la plej frue tempe; `Closed` funkcias nur kiel rezerva, kaj se reala eraro ekzistas, la reala eraro estas raporta.

`run_pinned` mem ne havas halta-argumenton; la stop-fonto neniam finiĝas, do ĝi povas finii nur per eraro. Por pura haltado uzu `run_pinned_with_stop`; post foriro ĉiu kerno sekvas normalan `on_detach` kaj retnas `Ok(())`.

## Eleganta haltado

`run_pinned_with_stop` ricevas halta fabrikon. La fabriko estas vokata unufoje per kerno, sed kiam **iu ajn** future finiĝas, la rulo dissendas la halta-eventon al la restaj kernoj; la stoka permesilo de `Notify::notify_one` sufiĉas por kovri la "ankoraŭ ne-politan" fenestron, dum `notify_waiters` perdiĝas la eventon kiam ne ekzistas atendantoj.

`itun::stop::ctrl_c` finiĝas ĉe la unua Ctrl+C; en Unix samtempe respondas `SIGTERM`. Ĝi devas esti arma dum la unua poli en la hio funkciatempo; fonaĵoj kiuj ne povas armii signalojn lasas la future-n permanente suspendiĝi, tiel la aparato daŭras funkcii, anstataŭ ke mankanta signal-infrastrukturo transformiĝu en silenta haltado.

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
  // La fabriko estas vokata unufoje per kerno; iu ajn future fininte haltas ĉiujn kernojn.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

La regflanko ekzistas nur sur la kerno kiu tenas la regulan manieron. Tiu kerno daŭras procesi komandojn ĝis la `on_detach` de la restaj kernoj finiĝas; la atendado de la tuseta forigo havas 5-sekundan limon, do ĉiu kerno povas purigi adresojn kaj veturujn en detach. Sed la reveno de la voko daŭras depende de ĉu la futures de ĉiu kerno finiĝas; se la reto mem neniam retnas, ĝi ne force nuligiĝas.

`serve_local` ankaŭ akceptas `stop` future-n. Kompleta loka simulada halt-ekzemplo videblas en `examples/ctrl_c.rs`.

Por enkveti en la render-ciklo sen atendi future-n, uzu la `CtrlC` ŝlosilon de [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Armi Ctrl+C kaj Unix SIGTERM en la hio funkciatempo.
  if !sig.watch_shutdown() {
    // La nuna gredo ne estas en hio funkciatempo; la signalo ne estas arma.
    return;
  }
  loop {
    // Renderi unu kadron; per kadro nur unu atoma legado, ne kreante future-n.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` kaj `hio_ctrl_c` komume uzas la saman signalan fonaĵon. Ĉiam kiam `watch` / `watch_shutdown` ne estas vokata, teni la ŝlosilon mem ne instali la procezan ĉasoron, kaj ne produktas globalajn flankenefojn.

## Dinama regado

Ĉiu enirejo donas kloneblan `CtlHandle`-n al la vortua reto. Malsupraj taskoj povas aldoni kaj forigi vortuajn IPv6-adresojn kaj veturujn dum la funkcio de la aparato, aŭ agordi MTU-n.

La maniero submetas instrukton kaj atendas ke la regula kerno ĝin apliku: tutvoje senŝlosa; la instrukto mem estas movata ne kopita; la vico estas alokitaj nur dum pligrandigo.

- Maniero kreita por jam finita rulado tuj retnas `Closed`.
- Maniero kreita kiam ankoraŭ neniu rulo tenas la regulan servon atendas la sekvantan rulaĵon, ĉar tio estas la momento kiam la regula kerno ekzistas kaj procesas instruktojn.
- La regula servo fermas la nunan generacion kaj malfermas malplenan novan generacion post la fino de la rulado, do malfrua submeto en konkurenco ankaŭ ricevas `Closed`, anstataŭ ol neniam respondi.

## Uzode mono

### Personigitaj vortuaj retaroj kaj dinamika regado

Implementi `Vnet` por procesi IPv6-pakaĵojn venantajn de la kerno, kaj per `CtlSink` aldoni/forigi adresojn, veturujn aŭ agordi MTU-n dum funkciatempo:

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
    // Skribi la inicial vortuan IPv6-adreson ĉe montado.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Aldoni enkapsul-markon en la vuala rizervo ĝis-loc, sen movi la ŝarĝodatumojn.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Ĉe la unua pakaĵo, aldoni adreson, veturujn kaj agordi MTU-n unufoje; poste partoj ne rekte faras sistemsivokojn.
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

Kompleta funkcianta ekzemplo videblas en `examples/echo_mock.rs`.

### Loka rulado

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

`MockTunPair` troviĝas en `itun::mock`, ne reeksportata ĉe la crate-radiko; `CtlServer`, `serve_local`, `run_pinned_with_stop` estas direktaj enportitaj el la `itun`-radiko.

### Disbranĉigo de pluraj vortuaj retaroj kongratulante unun retkarto

La defaŭte enŝaltita `mux` modulo uzas `ClaimTable` por kontroli prefiksan superpoziĝon kaj distribui minimuman regulan inkrementon, kaj per `MuxRouter` distribui per flu-kaŝmemo al la korespondanta vortua reto:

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
  // La tria parametero estas la propra MTU de la aparato: kiam la lasta reto kiu deklaris MTU foriras, ĝin uzi por restarigi.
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

Kompleta ekzemplo videblas en `examples/mux_demo.rs`.

## Interfacoj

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

Operi unu vicon kaj unu vortuan reton sur la nuna kerno. Unue kontroli ke `Vnet::spec` povas esti portata de la pulto-bloko, poste monti la reton, intermeti sendon kaj ricevon, kaj ekzecute `on_detach` post haltado aŭ eraro. Cikla malsukceso raportas prioratan, alie raportas demonta malsukceson.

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

Ruladi laŭ `queue_cnt` ligita al kerno, unu vortua reto per kerno. `Placement` elektas CPU-n, defaŭte preferante fizikan prestantan keron. Sen halta fonto, reveno eblas nur ĉe ekipa eraro aŭ disvastiga labora kerno forirado.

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

Sama ol `run_pinned`, sed ĉiu kerno ricevas halta future-n; kiam iu ajn finiĝas, haltado estas dissendata, kaj ĝi finiĝas per `Ok(())`. Kerno-nombro, topologio kaj geometrio ĉiuj kontrolatas antaŭ malfermi la aparaton.

### `CtlServer::new`

Enkapsuli jam malfermitan sinkronan ekipan regulan manieron. Ĉiu ekipa kerno devas havi nur unu servan instancon.

### `CtlServer::handle`

Krei `CtlHandle`-n kiu indikas la nunan regulan generacion. Post la fino de la rulado, tiu maniero submetanta instrukton retnas `Closed`; maniero kreita antaŭ la rulado atendas la sekvantan rulaĵon.

### `CtlServer::ctl`

Prunti la sinkronan ekipan manieron tenatan de la servo, uzebla por antaŭ-rula agordo aŭ post-rula relegendado.

### `CtlHandle`

Implementi `CtlSink`, `'static + Send + Sync + Clone`. `submit` metas `CtlCmd`-n en la senŝlosan vicon kaj finiĝas post apliko sur la regula kerno; mallongaj metodoj por adresoj, veturuj kaj MTU estas provataj de `CtlSink`.

### `stop::ctrl_c`

Atendi la unuan Ctrl+C; en Unix samtempe atendi `SIGTERM`. Uzi kiel fabrikon de `run_pinned_with_stop` aŭ kiel stop future de `serve_local`. Sen disponebla signala fonaĵo, permane suspendiĝas.

### `open_plat`

Malfermi la aparaton laŭ la celplatformo kaj retni `(PlatCtl, Vec<PlatQueue>)`. Linux levas la interfaco; macOS unue malfermas la vicon, poste per sia nomo starigas la regflankon; Windows malfermas aŭ kreas Wintun adaptilon kaj sesion.

### `PlatCtl` / `PlatQueue`

Kompilatempe elektitaj platformaj regula maniero kaj viko tipoj: Linux uzas `LinuxTunCtl` / `LinuxTunQueue`, macOS uzas `MacTunCtl` / `MacTunQueue`, Windows uzas `WinTunCtl` / `WinTunQueue`. Ili aparte implementas `TunCtl` kaj `TunQueue<Batch = PktBatch>`.

### `Error`

Fasaĵa-ŝata eraroj: `Tun(TunError)` transdonas kontrakta malsukcesojn; `Io(std::io::Error)` transdonas funkciatempa aŭ ekipa operacisistema malsukcesojn.

### `Result`

`Result<T>` estas alinomo de `std::result::Result<T, Error>`; `serve_local`, `run_pinned` kaj `run_pinned_with_stop` uzas ĝin.

## Elekteblaj trajtoj

- `mux` (defaŭta): reeksportas `itun_mux` kiel `itun::mux`, por uzi unu retkarton por porti plurajn vortuajn retarojn.
- `mock`: reeksportas `itun_mock` kiel `itun::mock`, provante senprivilegian testan aparaton. `MockTunPair` povas esti enportata nur tie.
- `hot`: senŝanĝe reeksportas `elev`; reeksportas `hotup` kiel `itun::hot`, kaj `hotup::abi` kiel `itun::abi`, por rajtaltigo, sistemservoj, dinamika biblioteko kaj exekebla dosiero varma promocio.
- `full`: samtempe enŝaltas `mux`, `hot` kaj `mock`.

## Prestaĵa pruvo detaloj

${ ./bench/detail.md }

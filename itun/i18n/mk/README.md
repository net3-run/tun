# itun

Фасадна библиотека за меѓуплатформска IPv6 виртуелна мрежна картица, базирана на [hio](https://atomgit.com/net3/hio).

Прикри ги разликите во кернелски интерфејси меѓу Linux, macOS и Windows од бизнес-кодот, обезбедувајќи циклуси за испраќање/примање врзани за јадро, пер-керен пакетен пул, контрола на адреси и роти во време на работа, и можноста една виртуелна мрежна картица да носи повеќе виртуелни мрежи.

Имплементациите на мрежни, тунелски и транспортни протоли треба да зависат само од овој crate, без директно избирање на платформи backend.

## Процена на перформанси

${ ./bench.md }

## Структура на модули

- [itun_trait](https://crates.io/crates/itun_trait): контрола на IPv6 уред, динамички промени на адреси/роти, асинхрон договори за `TunQueue` и `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): нула-чистење пер-керен `PktPool` (по подразбиња 128-бајт заглавна резерва и 32-бајт репна резерва), IPv6 парсирање/filtrирање, RFC 1071 контролна сума и GRO/GSO motor。
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` независни редови по јадро, `IFF_VNET_HDR` TCP/UDP GSO/GRO офлоад, `AF_NETLINK` контрола и `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` со `recvmsg_x` / `sendmsg_x` пакетно векторизирано испраќање/примање и BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun споделена меморија прстен поврзан со IOCP за чекање на пакети, IP Helper конфигурација `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): детерминистичка двонасочна симулирана мрежна картица без привилегии.
- [itun_mux](https://crates.io/crates/itun_mux): табела за валидација на преклоп на префикси, минимален контролен прирекс и пер-керен стрим-кеш дистрибутер (по подразбиња овозможено со `mux` карактеристикa).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): меѓуплатформско надградување на привилегии и системски сервиси, надзор за top upgrade на динамички библиотеки и изведливи фајлови и асинхронско отстранување на стари верзии (овозможено со `hot` карактеристикa).

Платформи backend се одредуваат со алијаси во време на компилација `PlatCtl`, `PlatQueue`, `open_plat`; ниту пакетниот ниту контролниот пат немаат `dyn` диспечење.

## Однос кон hio

Времената работа, канали и обработка на сигнали се унифицирани во [hio](https://atomgit.com/net3/hio); доделување на пакетни блокови е унифицирано во [hio_buf](https://crates.io/crates/hio_buf).

Овој crate ги вклучува `chan` и `signal` карактеристики на hio:

- `CtlHandle` користи безлок MPMC канал и еднократни потврдувачки единици од `hio::chan` за да испрати контролни наредби од било кое јадро до уредното јадро。
- `stop::ctrl_c` користи еднократна задршка-опазација од `hio::signal`, делечки го истиот лач со процесниот сигнал backend。

Секој платформи backend ја вклучува `watch` карактеристика, користејќи `hio::watch::wait_raw_fd` за да чека TUN дескриптор, контролен сокет или Wintun настан да биде готов, без празно вртење-полнење。

Бизнес-кодот зависи само од `itun`; не е потребно директно да се избере или конфигурира hio платформи draјвер。

## Начин на работење

`run_pinned` прифаќа `&TunCfg` и затворена функција за „креирање виртуелна мрежа според индекс"; `serve_local` прифаќа веќе отворени редови, контролна рамка, пакетен пул и една виртуелна мрежа。

### `serve_local`

Тековната нишка ексклузивно поседува еден ред; испраќање и примање се преплетуваат во иста рунда, соодветно за еднојадрено проследување, тестирање или сценарија каде повикотот сам управува со нишки。

Контролниот канал се поведува конкурентно на истото јадро, па контролни наредби поднесени локално или меѓу јадра можат да го разбудат контролното јадро, без да се потпираат на темпско полнење。

### `run_pinned`

Работи врзано според `queue_cnt`. Виртуелната мрежа за секое јадро се креира од затворената функција според индекс; затворената функција се повика два пати: пред отворање на уредот се чита само `Vnet::spec` за да се отфрат геометрии кои не се вклопуваат, потоа на тоа јадро се креира вистинскиот работен примерок. Конструкторот не смее да зазема ексклузивни ресурси, бидејќи истражувачкиот примерок се одфрла веднаш。

Однос меѓу бројот на редови и бројот на јадра:

- Кога backend-от вратува број на редови еднаков на бројот на јадра, секое јадро ексклузивно поседува еден ред и директно го поведува уредот。
- Кога backend-от изложува само еден ред (`utun`, Wintun), јадрото 0 го поседува уредот и ги расфрла пакетите на преостанатите јадра според хеш на стрим。
- Број на редови што не е ни број на јадра ни 1 (0, или повеќе од еден но не е еднаков на бројот на јадра) се смета за неподдржан од backend-от; директно се враќа грешка, наместо преостанатите редови грубо да се поделат на повеќе јадра。

Клучот за routing на расфрлање е еднасмерен пет-тупл хеш; двата правци на иста врска одат на различни јадра, па статусот по стрим мора да се одвои по правец。

Кога каналот на расфрлање е полн, се третира како губење на пакет на ниво на мрежна картица, без да се блокира контролното јадро. Идните одговори по батча заземаат најмногу ~`64 - 64/(број_јадра+1)`, оставајќи простор за сопствениот излез на ова јадро。

Излезите на директно поврзување, расфрлање owner и работни јадра се полнат конкурентно со примање/долна коница: дури кога `poll_tun_tx` е долго `Pending`, пакети сè уште се примаат и задршката се отсречува; таа мора да биде откажлива. По враќање на `Ok(0)`, чека се следниот примен, одговорен или долнен настан пред повторно полнење。

### Геометриска валидација

Геометријата на буферот за примање ја одредува `TunCfg`; `Vnet::spec` може само да побара помалку. Кога заглавна резерва, репна резерва или MTU надминуваат конфигурирани вредности, `run_pinned` ја отфрла мрежата пред отворање на уредот и не му предава блок потесен од оној што е обесан。

`serve_local` нема пристап до `TunCfg`; ова споредба е одговорност на повикотот。

### Задржување и грешки

Кога било кое јадро заврши (грешка или stop), се ширее задршка до преостанатите јадра; директно и расфрлање се однесуваат исто。

После завршување на сите, се враќа грешката на неуспешното јадро со најмал индекс, а не хронолошки првата; `Closed` служи само како поддршка, кога постои вистинска грешка се враќа таа вистинска грешка。

`run_pinned` самото нема параметар за задршка; изворот на stop никогаш не завршува, па може само да заврши со грешка. За чисто задржување користи `run_pinned_with_stop`; по завршувањето секое јадро извршува нормално `on_detach` и враќа `Ok(())`。

## Грациозно задржување

`run_pinned_with_stop` прифаќа фабрика за задршка. Фабrikата се повикава еднаш по јадро, но дури кога **било која** future заврши, runner-от го ширее настанот за задршка до преостанатите јадра; складираната дозвола на `Notify::notify_one` е доволна за да го покрие прозорецот „оште не poll-ирано", додека `notify_waiters` го губи настанот кога нема чекачки。

`itun::stop::ctrl_c` завршува при првиот Ctrl+C и на Unix истовремено реагира на `SIGTERM`. Мора да се полне првпат внатре во hio runtime за да се активира; backend-и што не можат да го активираат сигналот ќе ја остават future трајно во суспензија, со што уредот останува работен, наместо недостигот на сигнална опрема да се претвори во немо задржување。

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
  // Фабrikата се повикава еднаш по јадро; кога било која future заврши, сите јадра се задржуваат。
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Контролната рамка постои само на јадрото што го поседува контролниот рачек. Тоа јадро ги обработува наредбите додека `on_detach` на преостанатите јадра не заврши; чекањето за затворање на портот има ограничување од 5 секунди, па секое јадро може во detach да ги почисти адресите и ротите. Но враќањето на повикот сепак зависи дали future-ите на секое јадро завршиле; ако самата мрежа никогаш не се врати, нема да се поништи насила。

`serve_local` исто така прифаќа `stop` future. Целосен пример за локално симулирано задржување видете во `examples/ctrl_c.rs`。

Кога треба да се полне во циклус на рендерирање без да се чека future, користи го лачот `CtrlC` од [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Активирај Ctrl+C и Unix SIGTERM внатре во hio runtime。
  if !sig.watch_shutdown() {
    // Тековната нишка не е внатре во hio runtime; сигналот не е активиран。
    return;
  }
  loop {
    // Прорендирај еден кадар; по кардар се извршува само едно атомско читање, не се креира future。
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` и `hio_ctrl_c` го делат истиот сигнал backend. Довдека не се повикаат `watch` / `watch_shutdown`, поседувањето на лачот самото не инсталира процесни обработувачи и не создава глобални странични ефекти。

## Динамичка контрола

Секој влез му предава клонибилен `CtlHandle` на виртуелната мрежа. Подолните задачи можат да додаваат/избришат виртуелни IPv6 адреси и роти или да прилагодат MTU додека уредот работи。

Рачекот поднесува наредба и чека контролното јадро да ја примени: целосно без лока, наредбата се преместува наместо да се копира, а речот се доделува само при проширување。

- Рачекот креиран за веќе завршено работење веднаш враќа `Closed`。
- Рачекот креиран кога сè уште нема runner што го поседува контролниот сервис ќе чека следно работење, бидејќи тогаш е моментот кога контролното јадро постои и обработува наредби。
- Контролниот сервис при крај на работењето го затвора тековното генерација и отвора нова празна генерација, па подоцнежни поднесувања во трката исто така добиваат `Closed` наместо никогаш да не се потврдуваат。

## Демонстрација на употреба

### Сопствена виртуелна мрежа и динамичка контрола

Имплементирај `Vnet` за обработка на IPv6 пакети од кернелот, и преку `CtlSink` додавај/бриши адреси, роти или прилагодувај MTU во време на работа:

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
    // При монтирање, впиши почетна виртуелна IPv6 адреса。
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Во резервираната репка додај инкапсулациони marker in-place, без поместување на податоци од оптоварот。
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Со првиот пакет еднократни додај адреси, роти и прилагоди MTU; подоцашни батча не повторуваат системски повици。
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

Целосен извршен пример видете во `examples/echo_mock.rs`。

### Локално извршување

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

`MockTunPair` се наоѓа во `itun::mock`, не е преизведено на коренот на crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` се увезени директно од коренот на `itun`。

### Една мрежна картица за повеќе виртуелни мрежи

Модулот `mux` (овозможен по подразбиња) користи `ClaimTable` за валидација на преклоп на префикси и испорака на минимален контролен прирекс, распределувајќи преку `MuxRouter` стрим-кеш кон соодветната виртуелна мрежа:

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
  // Третиот параметар е сопствениот MTU на уредот: кога последната мрежа што го објавила MTU излегува, со него се реставрира。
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

Целосен пример видете во `examples/mux_demo.rs`。

## Интерфејси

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

Поведува еден ред и една виртуелна мрежа на тековното јадро. Прво се потврдува дека `Vnet::spec` може да се понесе со блок на пулот, потоа се монтира мрежата, се преплетува испраќање/примање, и по задршка или грешка се извршува `on_detach`. Грешки во циклусот се пријавуваат на прво место; инаку се пријавува неуспех на одмонтирање。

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

Работи врзано според `queue_cnt`, по една виртуелна мрежа по јадро. `Placement` го избира CPU, по подразбиња давајќи предност на физички перформанс јадра. Без извор на задршка, може да се врати само при грешка на уредот или крај на расфрлање работно јадро。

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

Истово како `run_pinned`, но секое јадро добива еден stop future; кога било која заврши се ширее задршка и завршува со `Ok(())`. Бројот на јадра, топологијата и геометријата се проверуваат пред отворање на уредот。

### `CtlServer::new`

Оматува веќе отворен синхрон контролен рачек на уредот. Секој уреден керен треба да има само една сервис инстанца。

### `CtlServer::handle`

Креира `CtlHandle` што указува на тековната контролна генерација. По завршување на работењето, поднесување наредби на тој рачек враќа `Closed`; рачек креиран пред почеток на работењето чека следно работење。

### `CtlServer::ctl`

Ја позајмува синхроната уредна рачек што ја држи сервисот; корисливо за конфигурација пред работа или читање по работа。

### `CtlHandle`

Имплементира `CtlSink`, `'static + Send + Sync + Clone`. `submit` ја праќа `CtlCmd` во безлок ред и завршува по прилагодување на контролното јадро; брзи методи за адреси, роти и MTU се обезбедуваат од `CtlSink`。

### `stop::ctrl_c`

Чека на првиот Ctrl+C и на Unix истовремено чека за `SIGTERM`. Се користи како фабрика за `run_pinned_with_stop` или stop future за `serve_local`. Кога нема достапен сигнал backend, трајно се суспендира。

### `open_plat`

Го отвора уредот за целната платформа и враќа `(PlatCtl, Vec<PlatQueue>)`. Linux го подига интерфејсот; macOS прво ги отвора редовите, потоа од нивното име ја гради контролната рамка; Windows го отвора или креира Wintun адаптер и сесија。

### `PlatCtl` / `PlatQueue`

Типови на платформи контролен рачек и ред избрани во време на компилација: Linux е `LinuxTunCtl` / `LinuxTunQueue`, macOS е `MacTunCtl` / `MacTunQueue`, Windows е `WinTunCtl` / `WinTunQueue`. Тие соодветно го имплементираат `TunCtl` и `TunQueue<Batch = PktBatch>`。

### `Error`

Грешки на фасадно ниво: `Tun(TunError)` проследува неуспех на договор, `Io(std::io::Error)` проследува грешка на оперативен систем на runtime или уредот。

### `Result`

`Result<T>` е алијас за `std::result::Result<T, Error>`, користен од `serve_local`, `run_pinned` и `run_pinned_with_stop`。

## Опционални карактеристики

- `mux` (по подразбиња): преизведува `itun_mux` како `itun::mux`, носејќи повеќе виртуелни мрежи на една мрежна картица。
- `mock`: преизведува `itun_mock` како `itun::mock`, обезбедувајќи тест уред без привилегии. `MockTunPair` може само да се увезе тука。
- `hot`: преизведува `elev` онаква; преизведува `hotup` како `itun::hot`, а `hotup::abi` како `itun::abi`, за надградување на привилегии, системски сервиси, top upgrade на динамички библиотеки и изведливи фајлови。
- `full`: истовремено ги вклучува `mux`, `hot` и `mock`。

## Детали за процената на перформанси

${ ./bench/detail.md }

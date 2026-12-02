# itun

Facade библиотека за крос-платформске IPv6 виртуелне мрежне контролере, изграђена на [hio](https://atomgit.com/net3/hio).

Заштићује апликацијски код од разлика у кернелским интерфејсима на Linux, macOS и Windows; пружа TX/RX петље везане за јадро, једнојадрно пуно пакета, контролу адреса и рута у runtime-у, као и способност да један виртуелни мрежни контролер подржава више виртуелних мрежа.

Имплементације које покривају мрежне, тунелске и транспортне протоколе потребно је само да зависе од овог crate; не треба директно одабирати платформску позадину.

## Евалуација перформанси

${ ./bench.md }

## Структура модула

- [itun_trait](https://crates.io/crates/itun_trait): контрола IPv6 уређаја, динамичка измена адреса/рута, асинхрон уговор за `TunQueue` и `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): једнојадрни `PktPool` са нулирањем (подразумевано 128 B резерве за заглавље и 32 B резерве за реп), IPv6 парсирање и филтрирање, RFC 1071 проверни збир и GRO/GSO мотор.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` независни редови по јеру, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, контрола преко `AF_NETLINK` и `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` са `recvmsg_x` / `sendmsg_x` за векторизовану пакетну TX/RX, и BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun прстен заједничке меморије повезан са IOCP за чекање пакета; IP Helper подешава `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): детерминистичка двосмерна симулацијска мрежна картица без привилегија.
- [itun_mux](https://crates.io/crates/itun_mux): табела за проверу преклапања префикса, минимални контролни инкременти и једнојадрни преломач са кешем токова (подразумевано укључен са `mux` карактеристиком).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): крос-платформско повећање привилегија и системске услуге, надзор топлог ажурирања динамичких библиотека и извршних датотека и асинхрона рекуперација старијих верзија (укључено са `hot` карактеристиком).

Платформска позадина се одабира алијасима у време компилације `PlatCtl`, `PlatQueue`, `open_plat`; ни пакетни ни контролни пут немају `dyn` диспачеј.

## Однос са hio

Runtime, канали и обработка сигнала уједињени су у [hio](https://atomgit.com/net3/hio); алокација пакетних блокова уједињена у [hio_buf](https://crates.io/crates/hio_buf).

Овај crate укључује hio карактеристике `chan` и `signal`:

- `CtlHandle` користи lock-free MPMC канал и једнократну јединицу одговора из `hio::chan`, слажући контролне команде са било ког јегра на уређајско јадро.
- `stop::ctrl_c` користи једнократно посматрање застоја из `hio::signal`, делећи исти latch са позадином сигнала процеса.

Сватка платформска позадина одвојено укључује `watch` карактеристику и користи `hio::watch::wait_raw_fd` за чекање да TUN депискатор, контролни socket или Wintun догађај буду спремни, без busy-polling.

Апликацијски код зависи само од `itun`, без потребе да директно одабира или конфигурише hio платформске драјвере.

## Начин извршавања

`run_pinned` прима `&TunCfg` и затворену функцију „по индексу креира виртуелну мрежу"; `serve_local` прима већ отворен ред, контролни план, пуно пакета и једну виртуелну мрежу.

### `serve_local`

Тренутни нит поседује један ред ексклузивно; TX/RX се преплићу у истом кругу, што одговара једнојадрном форвардингу, тестирању или сценарију где позивалац сам управља нитима.

Контролни канал се конкурентно покреће на истом јеру, па контролне команде прословене локално или са другог јегра буду контролно јадро, без ословања на периодично опсервирање.

### `run_pinned`

Ради везано за `queue_cnt` јегри. Виртуелна мрежа за свако јадро се креира затвореном функцијом по индексу; затворена функција се позива два пута: пре отварања уређаја се чита само `Vnet::spec` да се одбије геометрија која не улази, затим на том јеру се креира стварна инстанца за извршавање. Конструктор не сме да окупира ексклузивне ресурсе, јер пробна инстанца се одмах одбацује.

Однос броја редова и броја јегри:

- Када број редова које позадина врати буде једнак броју јегри, свако јадро поседује један ред ексклузивно и директно покреће уређај.
- Када позадина изложи само један ред (`utun`, Wintun), јадро 0 држи уређај и по хешу тока шаље пакете на остала јегри (fan-out).
- Ако број редова није ни број јегри ни 1 (0, или више од једног али не једнак броју јегри), то се сматра неподржаним од стране позадине и врати се директно грешка, уместо да се преостали редови насилно подели више јегри.

Кључ рутинга за fan-out је једносмерни хеш 5-торке; оба смера исте конекције падају на различита јегри, па стање по току мора бити одвојено по смеру.

Када је канал у fan-out ланцу пун, пакет се одбацује као на мрежној картици, без блокирања контролног јегра. Одговорни (uplink) пакети по партицији заузимају највише око `64 - 64/(број_јегри+1)`, остављајући простор за сопствени излаз овог јегра.

Излази директног повезивања, fan-out власника и радних јегри сви се паралелно опсервирају са примањем/дизлејком: чак и када `poll_tun_tx` дуго буде `Pending`, могу се примити пакети и одговорити на застој; он мора бити понишљив. Након повратка `Ok(0)`, ново опсервирање чека наредно примање, повратак или дизлејк догађај.

### Провера геометрије

Геометрија буфера за примање одређује `TunCfg`; `Vnet::spec` може да захтева само мање. Ако резерва заглавља, резерва репа или MTU пређу конфигурисане вредности, `run_pinned` одбацује ту мрежу пре отварања уређаја и не даје јој блокове уже од обетаних.

`serve_local` нема приступ `TunCfg`, па је ово поређење одговорност позивалаца.

### Застој и грешке

Завршетак било ког јегра (грешка или stop) шири застој према осталим јерима; понашање је исто за директно повезивање и fan-out.

Након што се све заврши, врати се грешка јегра са најмањим индексом, а не оног који је временски прво пал; `Closed` служи само као fallback, а када постоји стварна грешка, врати се она.

`run_pinned` сам по себи нема параметар за застој; извор stop-а се никад не завршава, па се може завршити само грешком. За чист застој користи се `run_pinned_with_stop`; на крају свако јадро иде кроз нормални `on_detach` и врати `Ok(())`.

## Грациозни застој

`run_pinned_with_stop` прима фабрику за застој. Фабрика се позива једном по јаду, али чим **било који** future заврши, runner шири догађај застоја на остала јегри; смештена дозвола `Notify::notify_one` довољна је да покрије прозор „још не poll"-ан", док `notify_waiters` губи догађај када нема чекача.

`itun::stop::ctrl_c` се завршава на првом Ctrl+C, на Unix-у истовремено одговара и на `SIGTERM`. Мораме га први пут опсервати у hio runtime-у да би се активирао; позадина која не може да активира сигнале остави future уперен, чиме се уређај наставља да ради, уместо да недостатак сигналске инфраструктуре буде тихи застој.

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
  // Фабрика се позива једном по јаду; завршетак било којег future-а зауставља сва јегри.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Контролни план постоји само на јеру који држи контролни handle. То јадро обрађује команде док `on_detach` осталих јегри не заврши; чекање затварања порта има лимит од 5 секунди, тако да свако јадро може у detach-у да очисти адресе и руте. Међутим, повратак позива и даље зависи од тога да ли се future сваког јегра завршио; ако мрежа сама никад не врати, неће бити принудно поништена.

`serve_local` истовремено прихвата и `stop` future. Комплетан пример локалног симулираног застоја у `examples/ctrl_c.rs`.

Када је потребно опсервирање у рендеринг петљи без чекања на future, користи се `CtrlC` latch из [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Армирање Ctrl+C и Unix SIGTERM унутар hio runtime-а.
  if !sig.watch_shutdown() {
    // Тренутни нит није у hio runtime-у; сигнал није армиран.
    return;
  }
  loop {
    // Рендерује један фрејм; по фрејму само једно атомско читање, без креирања future-а.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` и `hio_ctrl_c` деле исти сигнални backend. Док се не позове `watch` / `watch_shutdown`, држање latch-а не инсталира процесни handler и не ствара глобалне стране ефекте.

## Динамичка контрола

Сваки улаз предаје клонираби `CtlHandle` виртуелној мрежи. Доње-строк задацији могу да додају/уклању виртуелне IPv6 адресе и руте током рада уређаја, или да подесе MTU.

Handle слаже једну команду и чека да је контролно јадро примени: цео процес без lock-а, команда се премешта уместо да се копира, ред се алокира само при проширењу.

- Handle створен за већ завршено извршање одмах врати `Closed`.
- Handle створен када ниједан runner не држи контролну услугу чека наредно извршавање, јер то је тренутак када контролно јадро постоји и обрађује команде.
- Контролна услуга при крају извршавања затвара текућу генерацију и отвара празну нову генерацију, тако да каснија слања у race-у такође добију `Closed`, уместо чекања одговора који никад не стигне.

## Демо коришћења

### Прилагодљива виртуелна мрежа и динамичка контрола

Имплементирајте `Vnet` за обраду IPv6 пакета из кернела и кроз `CtlSink` додавајте/уклањајте адресе, руте или подешавајте MTU у време извршања:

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
    // При прикључењу упишите почетне виртуелне IPv6 адресе.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // У резервисаном репу додајте маркер енкапсулације на лицу, без премештања података очита.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // При првом пакету једнократно додајте адресе, руте и подесите MTU; наредне партиције не понављају системске позиве.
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

Комплетан изводљив пример у `examples/echo_mock.rs`.

### Локално извршавање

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

`MockTunPair` се налази у `itun::mock` и није ре-експортиран на корен crate-а; `CtlServer`, `serve_local`, `run_pinned_with_stop` се директно увозе из корена `itun`.

### Делимчење више виртуелних мрежа на једну мрежну картицу

`mux` модул, укључен по подражавању, користи `ClaimTable` за проверу преклапања префикса и испоруку минималних контролних инкримената, а кроз `MuxRouter` дистрибуира по кешу токова на одговарајућу виртуелну мрежу:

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
  // Трећи параметар је MTU самом уређају: када последња мрежа која је прогласила MTU напусти, користи се за реверз.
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

Комплетан пример у `examples/mux_demo.rs`.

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

На текућем јеру покреће један ред и једну виртуелну мрежу. Прво провери да ли `Vnet::spec` пуно може да понесе, затим прикачи мрежу, преплети TX/RX, на застој или грешку изврши `on_detach`. Неuspех петље извести се приоритетно, иначе се извести неuspех одликовања.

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

Ради везано за `queue_cnt`, по једна виртуелна мрежа по јаду. `Placement` бира CPU, по подражавању преферише физичка перформанс јегри. Без извора застоја, врати се само при грешци уређаја или крају fan-out радног јегра.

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

Исто као `run_pinned`, али свако јадро добија stop future; завршетак било којег шири застој и заврши са `Ok(())`. Број јегри, топологија и геометрија проверавају се пре отварања уређаја.

### `CtlServer::new`

Пакује већ отворени синхрони контролни handle уређаја. Свако уређајско јадро треба да има само једну сервисну инстанцу.

### `CtlServer::handle`

Креира `CtlHandle` који указује на текућу контролну генерацију. Након завршека извршавања, handle који слаже команде врати `Closed`; handle створен пре почетка извршавања чека наредно извршавање.

### `CtlServer::ctl`

Позичује синхрони handle уређаја који држи сервис; може се користити за конфигурацију пре извршавања или за читање после извршавања.

### `CtlHandle`

Имплементира `CtlSink`, `'static + Send + Sync + Clone`. `submit` убацује `CtlCmd` у lock-free ред и завршава након примене на контролном јеру; брзе методе за адресе, руте и MTU пружа `CtlSink`.

### `stop::ctrl_c`

Чека први Ctrl+C, на Unix-у истовремено и `SIGTERM`. Користи се као фабрика за `run_pinned_with_stop` или stop future за `serve_local`. Када нема доступне сигналске позадине, future остаје уперен.

### `open_plat`

Отвори уређај за циљну платформу и врати `(PlatCtl, Vec<PlatQueue>)`. Linux подиже интерфејс; macOS прво отвори редове, па из њихових имена гради контролни план; Windows отвара или креира Wintun адаптер и сесију.

### `PlatCtl` / `PlatQueue`

Платформски контролни handle и type редова одабрани у време компилације: Linux `LinuxTunCtl` / `LinuxTunQueue`, macOS `MacTunCtl` / `MacTunQueue`, Windows `WinTunCtl` / `WinTunQueue`. Поделено имплементирају `TunCtl` и `TunQueue<Batch = PktBatch>`.

### `Error`

Грешке facade слоја: `Tun(TunError)` форвард неuspеха уговора, `Io(std::io::Error)` форвард OS грешке runtime-а или уређаја.

### `Result`

`Result<T>` је алијас за `std::result::Result<T, Error>`; користе га `serve_local`, `run_pinned` и `run_pinned_with_stop`.

## Опционалне карактеристике

- `mux` (подразумевано): ре-експортира `itun_mux` као `itun::mux`, подржава више виртуелних мрежа на једној картици.
- `mock`: ре-експортира `itun_mock` као `itun::mock`, пружа тестни уређај без привилегија. `MockTunPair` се може уvoziti само отуда.
- `hot`: ре-експортира `elev` по подражавању; `hotup` се ре-експортира као `itun::hot`, `hotup::abi` као `itun::abi`, за повећање привилегија, системске услуге, топло ажурирање динамичких библиотека и извршних датотека.
- `full`: истовремено укључује `mux`, `hot` и `mock`.

## Деталји евалуације перформанси

${ ./bench/detail.md }

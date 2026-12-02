# itun

Междинствена фасадна библиотека за IPv6 виртуална мрежна карта, базирана на [hio](https://atomgit.com/net3/hio).

Скрива от бизнес код различията в ядрените интерфейси на Linux, macOS и Windows; предоставя свързан с ядро цикъл за изпращане/приемане, пакетен пул за едно ядро, контрол на адреси и маршрути по време на работа, както и възможност една виртуална мрежна карта да носи множество виртуални мрежи.

Покритието на мрежови, тунелни и транспортни протоколни реализации изисква само зависимост от този crate; не е нужно да се избира директно платформен бекенд.

## Оценка на производителността

${ ./bench.md }

## Структура на модулите

- [itun_trait](https://crates.io/crates/itun_trait): контрол на IPv6 устройство, динамични промени на адреси/маршрути, асинхронни договори за `TunQueue` и `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): нулиращ единичноядрен `PktPool` (по подразбиране 128 байта резервирана глава и 32 байта резервирана опашка), IPv6 парсване/филтриране, RFC 1071 контролна сума и GRO/GSO двигател.
- [itun_linux](https://crates.io/crates/itun_linux): независими по-ядрови опашки с `IFF_MULTI_QUEUE`, offload на TCP/UDP GSO/GRO с `IFF_VNET_HDR`, контрол чрез `AF_NETLINK` и `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` с `recvmsg_x` / `sendmsg_x` пакетно векторизирано I/O и BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): споделяна памет обков на Wintun, свързан към IOCP за очакване на пакети; IP Helper за конфигурация на `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): детерминирана двунасочна симулирана мрежна карта без привилегии.
- [itun_mux](https://crates.io/crates/itun_mux): таблица за валидиране на прекрипване на префикси, минимален контролен делта и едноядрен разпределител по потоков кеш (активирано по подразбиране с характеристиката `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): междинствено издигане на привилегии и системни услуги, надзор за горещо обновяване на динамични библиотеки и изпълними файлове и асинхронно освобождаване на стари версии (активирано с характеристиката `hot`).

Платформените бекендове се избират чрез компилационни алиаси `PlatCtl`, `PlatQueue`, `open_plat`; нито в пакетните, нито в контроlnите пътища няма `dyn` диспечинг.

## Връзка с hio

Времето за работа, каналите и обработването на сигнали вече са обединени в [hio](https://atomgit.com/net3/hio); блоковото разпределяне е обединено в [hio_buf](https://crates.io/crates/hio_buf).

Този crate активира характеристиките `chan` и `signal` на hio:

- `CtlHandle` използва безключовия MPMC канал и еднократния отговорен елемент на `hio::chan`, за да доставя контролни команди от произволно ядро към ядрото на устройството.
- `stop::ctrl_c` използва еднократното наблюдение на спиране на `hio::signal`, споделяйки същия лакс с процесния сигнален бекенд.

Платформените бекендове всеки активират характеристиката `watch` и използват `hio::watch::wait_raw_fd`, за да чакат готовност на TUN дескриптор, контролен сокет или Wintun събитие, без бързо опитване.

Бизнес кодът зависи само от `itun`; не е нужно директно да се избират или конфигурират платформените драйвери на hio.

## Начин на работа

`run_pinned` приема `&TunCfg` и затворен код, който „създава виртуална мрежа по индекс"; `serve_local` приема вече отворена опашка, контролна равнина, пакетен пул и една виртуална мрежа.

### `serve_local`

Текущата нишка изключително заетства една опашка; изпращане и приемане се редуват в същия кръг – подходящо за едноядрено пренасяне, тестване или сценарии, при които повикващият сам управлява нишките.

Контролният канал се управлява конкурентно на същото ядро, така че контролни команди, подадени локално или между ядра, могат да събудят контролното ядро, без да се разчита на периодично опитване.

### `run_pinned`

Работа, фиксирана по `queue_cnt` ядра. Виртуалната мрежа на всяко ядро се създава от затворения код по индекс; затвореният код се повиква два пъти: преди отваряне на устройството само чете `Vnet::spec`, за да отхвърли геометрия, която не се побира, след което на същото ядро създава реалния работещ екземпляр. Конструкторът не трябва да заетства ексклузивни ресурси, защото проучващият екземпляр се изхвърля веднага.

Съответствие между броя опашки и броя ядра:

- Когато бекендът върне брой опашки, равен на броя ядра, всяко ядро изключително притежава една опашка и директно управлява устройството.
- Когато бекендът излага само една опашка (`utun`, Wintun), ядро 0 държи устройството и разпръсква пакети към останалите ядра по хаш на потока.
- Брой опашки, различен от броя ядра и различен от 1 (0, или повече от една, но не равен на броя ядра), се счита за неподдържан от бекенда и директно генерира грешка, вместо да раздели останалите опашки между множество ядра.

Ключът за маршрутизация при разпръскване е еднопосочен хаш на петtuple; двете посоки на една и съща връзка попадат на различни ядра, затова състоянието на всеки поток трябва да се разделя по посока.

Пълнене на канала при разпръскване се третира като загуба на пакет от картата, без блокиране на контролното ядро. Горната отговорна партия заетства максимум ~`64 - 64/(ядра+1)`, оставяйки място за изходящия трафик на самото ядро.

Изходящият трафик на директно свързани, разпръскващи owner и работни ядра се опитва конкурентно с приемане/низходящ: `poll_tun_tx` продължава да приема пакети и отговаря на спиране, докато е дълго `Pending`; трябва да е отменяем. След връщане на `Ok(0)`, трябва да се изчака следващо приемане, отговор или низходящо събитие преди ново опитване.

### Валидиране на геометрията

Геометрията на буфера за приемане се определя от `TunCfg`; `Vnet::spec` може да поиска само по-малко. Когато резервация на глава, резервация на опашка или MTU надвишават зададените стойности, `run_pinned` отхвърля мрежата преди отваряне на устройството, без да ѝ предаде по-тесен блок от обещания.

`serve_local` няма достъп до `TunCfg`; това сравнение е отговорност на повикващия.

### Спиране и грешки

Завършването на всяко ядро (грешка или спиране) разпръсква спиране към останалите ядра; поведението при директно свързване и разпръскване е последователно.

След завършване на всички, връща грешката на ядрото с най-малък индекс, а не хронологично най-ранното; `Closed` служи само като последен избор – при наличие на реална грешка се връща тя.

`run_pinned` сам по себе си няма параметър за спиране; източникът на спиране никога не завършва, така че може да завърши само с грешка. За чисто спиране използвайте `run_pinned_with_stop`; след завършване всяко ядро преминава нормално `on_detach` и връща `Ok(())`.

## Гратно спиране

`run_pinned_with_stop` приема фабрика за спиране. Фабриката се повиква веднъж на ядро, но щом **всеки** future завърши, ранерът разпръсква събитие за спиране към останалите ядра; разрешението за съхранение на `Notify::notify_one` е достатъчно да покрие прозореца „още не е опитан", докато `notify_waiters` губи събитие, когато няма чакащи.

`itun::stop::ctrl_c` завършва при първия Ctrl+C; на Unix отговаря и на `SIGTERM`. Трябва да се опита за първи път вътре в hio времето за работа, за да се активира; бекендове, които не могат да активират сигнали, ще оставят future постоянно в очакване, поддържайки устройството в работа, вместо да превърнат липсващата сигнална инфраструктура в мълчаливо спиране.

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
  // Фабриката се повиква веднъж на ядро; завършването на всеки future спира всички ядра.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Контролната равнина съществува само на ядрото, държащо контролната дръжка. То продължава да обработва команди, докато `on_detach` на останалите ядра не завърши; изчакването на затваряне на порта има лимит 5 секунди, така че всяко ядро може да почисти адреси и маршрути в detach. Но връщането на повикването все още зависи от това дали future-ът на всяко ядро завърши; ако мрежата никога не върне, тя няма да бъде принудително отменена.

`serve_local` също приема `stop` future. Пълен пример за локално симулирано спиране в `examples/ctrl_c.rs`.

Когато е нужно опитване в рендеринг цикъл без изчакване на future, използвайте лакса `CtrlC` на [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Активирай Ctrl+C и Unix SIGTERM вътре в hio времето за работа.
  if !sig.watch_shutdown() {
    // Текущата нишка не е вътре в hio времето за работа; сигналът не е активиран.
    return;
  }
  loop {
    // Рендерирай кадър; на кадър само едно атомно четене, без създаване на future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` и `hio_ctrl_c` споделят същия сигнален бекенд. Докато не се повика `watch` / `watch_shutdown`, държането на лакса по самото си не инсталира процесен обработчик и не произвежда глобални странични ефекти.

## Динамичен контрол

Всяка входна точка предава клонируем `CtlHandle` на виртуалната мрежа. Нишни задачи на ниското ниво могат да добавят/премахват виртуални IPv6 адреси и маршрути по време на работа на устройството или да регулират MTU.

Дръжката подава команда и чака контролното ядро да я приложи: напълно безключово, самата команда се премества, а не се копира; опашката се разпределя само при разширяване.

- Дръжка, създадена за вече завършила работа, веднага връща `Closed`.
- Дръжка, създадена когато все още няма ранер, държащ контролната услуга, ще чака следващата работа, защото тогава контролното ядро съществува и обработва команди.
- Контролната услуга при край на работа затваря текущото поколение и отваря ново празно поколение, така че късно пристигнали подавания в надпревара също получават `Closed`, а не вечно без отговор.

## Демонстрация на използване

### Персонализирана виртуална мрежа и динамичен контрол

Реализирайте `Vnet` за обработване на IPv6 пакети от ядрото и използвайте `CtlSink`, за да добавяте/премахвате адреси, маршрути или да регулирате MTU по време на работа:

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
    // При монтиране запиши началните виртуални IPv6 адреси.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // В резервираната опашка добавяй инкапсулационен маркер на място, без преместване на полезния товар.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Първият пакет добавя адреси, маршрути и регулира MTU наведнъж; следващите партии не повторават системни повиквания.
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

Пълен работещ пример в `examples/echo_mock.rs`.

### Локално изпълнение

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

`MockTunPair` е в `itun::mock`, не се преизвaja в корена на crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` се внасят директно от корена на `itun`.

### Разпределение на множество виртуални мрежи през една мрежна карта

По подразбиране активиран модул `mux` използва `ClaimTable` за валидиране на прекрипване на префикси и подаване на минимален контролен делта, чрез `MuxRouter` разпределение по потоков кеш към съответната виртуална мрежа:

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
  // Третият параметър е собственият MTU на устройството: при напускане на последната мрежа, декларирала MTU, се използва за възстановяване.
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

Пълен пример в `examples/mux_demo.rs`.

## Интерфейс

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

Управлява една опашка и една виртуална мрежа на текущото ядро. Първо се валидира, че `Vnet::spec` може да се носи от пул блока, след което се монтира мрежата, редуват се изпращане/приемане, изпълнява се `on_detach` след спиране или грешка. Грешка в цикъла се докладва първо, в противен случай – грешка при демонтиране.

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

Работа, фиксирана по `queue_cnt` ядра, една виртуална мрежа на ядро. `Placement` избирa CPU, по подразбиране предпочита физически производителни ядра. Без източник за спиране може да върне само при грешка на устройството или край на разпръскващо работно ядро.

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

Същото като `run_pinned`, но всяко ядро получава stop future; завършването на всеки разпръсква спиране и завършва с `Ok(())`. Брой ядра, топология и геометрия се проверяват преди отваряне на устройството.

### `CtlServer::new`

Обвива вече отворена синхронна контролна дръжка на устройство. Всяко ядро на устройството трябва да има само един екземпляр на услугата.

### `CtlServer::handle`

Създава `CtlHandle`, сочещ към текущото контролно поколение. След край на работа, подаване на команда през тази дръжка връща `Closed`; дръжка, създадена преди началото на работа, чака следващата работа.

### `CtlServer::ctl`

Заимства синхронната дръжка на устройството, държана от услугата, може да се използва за конфигурация преди работа или четене обратно след работа.

### `CtlHandle`

Реализира `CtlSink`, `'static + Send + Sync + Clone`. `submit` изпраща `CtlCmd` в безключова опашка и завършва, след като контролното ядро го е приложило; методи за удобство за адреси, маршрути и MTU са предоставени от `CtlSink`.

### `stop::ctrl_c`

Чака първия Ctrl+C; на Unix също чака `SIGTERM`. Използва се като фабрика за `run_pinned_with_stop` или stop future за `serve_local`. Когато няма наличен сигнален бекенд, остава постоянно в очакване.

### `open_plat`

Отваря устройство за целевата платформа и връща `(PlatCtl, Vec<PlatQueue>)`. Linux повдига интерфейса; macOS първо отваря опашките, след което установява контролната равнина по име; Windows отваря или създава Wintun адаптер и сесия.

### `PlatCtl` / `PlatQueue`

Компилационно избрани платформени контролни дръжки и типове опашки: Linux – `LinuxTunCtl` / `LinuxTunQueue`, macOS – `MacTunCtl` / `MacTunQueue`, Windows – `WinTunCtl` / `WinTunQueue`. Всяко съответно реализира `TunCtl` и `TunQueue<Batch = PktBatch>`.

### `Error`

Грешки на фасадния слой: `Tun(TunError)` предава неуспех на договора, `Io(std::io::Error)` предава грешка на системата за операциите или устройството.

### `Result`

`Result<T>` е алиас за `std::result::Result<T, Error>`; `serve_local`, `run_pinned` и `run_pinned_with_stop` го използват.

## Факултативни характеристики

- `mux` (по подразбиране): преизвaja `itun_mux` като `itun::mux`, една мрежна карта носи множество виртуални мрежи.
- `mock`: преизвaja `itun_mock` като `itun::mock`, предоставя тестово устройство без привилегии. `MockTunPair` може да се внася само оттук.
- `hot`: преизвaja `elev` непроменено; преизвaja `hotup` като `itun::hot`, преизвaja `hotup::abi` като `itun::abi`, за издигане на привилегии, системни услуги, горещо обновяване на динамични библиотеки и изпълними файлове.
- `full`: едновременно активира `mux`, `hot` и `mock`.

## Детайли по оценката на производителността

${ ./bench/detail.md }

# itun

Кроссплатформенная библиотека-фасад виртуальных IPv6-сетевых адаптеров на основе [hio](https://atomgit.com/net3/hio).

Скрывает от бизнес-кода различия в интерфейсах ядра Linux, macOS и Windows; предоставляет цикл отправки и приёма, привязанный к ядру, одноядерный пул пакетов, управление адресами и маршрутизацией в рантайме, а также возможность обслуживать несколько виртуальных сетей через один виртуальный адаптер.

Для охвата реализаций протоколов сети, туннелей и транспорта достаточно зависимостей от данного crate — прямой выбор платформенного бэкенда не требуется.

## Оценка производительности

${ ./bench.md }

## Структура модулей

- [itun_trait](https://crates.io/crates/itun_trait): управление IPv6-устройством, динамическое изменение адресов/маршрутов, асинхронные контракты `TunQueue` и `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): одноядерный `PktPool` с нулевой очисткой (по умолчанию 128 байт резерва в заголовке и 32 байт в хвосте), разбор и фильтрация IPv6, контрольные суммы RFC 1071 и движки GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): независимые очереди на каждое ядро через `IFF_MULTI_QUEUE`, offload GSO/GRO для TCP/UDP через `IFF_VNET_HDR`, управление через `AF_NETLINK` и `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` с пакетной векторной отправкой/приёмом через `recvmsg_x` / `sendmsg_x` и BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): кольцевой буфер Wintun в общей памяти для ожидания пакетов через IOCP, настройка `DadTransmits = 0` через IP Helper.
- [itun_mock](https://crates.io/crates/itun_mock): детерминированная двусторонняя имитация сетевого адаптера без привилегий.
- [itun_mux](https://crates.io/crates/itun_mux): таблица проверки пересечения префиксов, минимальные контрольные инкременты и одноядерный маршрутизатор потоков с кэшем (включено по умолчанию с фичей `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): кроссплатформенное повышение привилегий и системные сервисы, наблюдение за горячим обновлением динамических библиотек и исполняемых файлов, асинхронное освобождение старых версий (включается с фичей `hot`).

Платформенный бэкенд выбирается псевдонимами времени компиляции `PlatCtl`, `PlatQueue`, `open_plat`; в пути пакетов и управления нет диспетчеризации через `dyn`.

## Связь с hio

Рантайм, каналы и обработка сигналов объединены в [hio](https://atomgit.com/net3/hio), выделение блоков пакетов — в [hio_buf](https://crates.io/crates/hio_buf).

Данный crate включает фичи `chan` и `signal` в hio:

- `CtlHandle` использует бесслужебный MPMC-канал `hio::chan` и одноразовую единицу подтверждения, чтобы передавать управляющие команды с любого ядра на ядро устройства.
- `stop::ctrl_c` использует одноразовый наблюдатель остановки `hio::signal`, общая латка с бэкендом сигналов процесса.

Каждый платформенный бэкенд включает фичу `watch` и использует `hio::watch::wait_raw_fd` для ожидания готовности дескриптора TUN, управляющего сокета или события Wintun — без пустого опроса.

Бизнес-код зависит только от `itun` — прямой выбор или конфигурация платформенных драйверов hio не требуется.

## Режимы запуска

`run_pinned` принимает `&TunCfg` и замыкание «создать виртуальную сеть по индексу»; `serve_local` принимает уже открытую очередь, управляющую сторону, пул пакетов и одну виртуальную сеть.

### `serve_local`

Текущий поток эксклюзивно владеет одной очередью, отправка и приём чередуются в одном цикле; подходит для одноядерного транзита, тестирования или сценариев, где вызывающая сторона сама управляет потоками.

Управляющий канал обслуживается конкурентно на том же ядре, поэтому управляющие команды, отправленные локально или с другого ядра, будят управляющее ядро без таймера опроса.

### `run_pinned`

Запуск с привязкой к ядрам по `queue_cnt`. Виртуальная сеть каждого ядра создаётся замыканием по индексу; замыкание вызывается дважды: перед открытием устройства читается только `Vnet::spec` для отклонения непомещающейся геометрии, затем на данном ядре создаётся рабочий экземпляр. Конструктор не должен захватывать эксклюзивные ресурсы, поскольку пробный экземпляр немедленно отбрасывается.

Соответствие числа очередей и ядер:

- Когда число очередей, возвращённых бэкендом, равно числу ядер, каждое ядро эксклюзивно владеет одной очередью и напрямую управляет устройством.
- Когда бэкенд предоставляет лишь одну очередь (`utun`, Wintun), ядро 0 владеет устройством и распределяет пакеты на остальные ядра по хэшу потока.
- Число очередей, не равное ни числу ядер, ни 1 (0 или больше одного, но не совпадающее с числом ядер), считается неподдерживаемым бэкендом — возвращается ошибка, а оставшиеся очереди не распределяются насильно по ядрам.

Ключ маршрутизации при распределении — однонаправленный хэш пятикортежа; два направления одного соединения попадают на разные ядра, поэтому состояние каждого потока хранится раздельно по направлениям.

При переполнении канала в распределённой ссылке пакеты отбрасываются как на сетевом адаптере, без блокировки управляющего ядра. Ответная очередь вверх в каждой партии занимает не более ~`64 - 64/(число_ядер+1)`, оставляя место для исходящего канала собственного ядра.

Исходящие каналы прямого подключения, владельца распределения и рабочих ядер опрашиваются конкурентно с приёмом/исходящими: при длительном `Pending` в `poll_tun_tx` приём и реакция на остановку продолжаются; опрос должен быть отменяемым. После возврата `Ok(0)` повторный опрос происходит при следующем приёме, ответе или исходящем событии.

### Проверка геометрии

Геометрия буфера приёма определяется `TunCfg`; `Vnet::spec` может запросить не больше. Если резерв заголовка, резерв хвоста или MTU превышают значения конфигурации, `run_pinned` отклоняет сеть до открытия устройства и не передаёт ей блок ужезвобещанного размера.

`serve_local` не имеет доступа к `TunCfg`; сравнение выполняется вызывающей стороной.

### Остановка и ошибки

Завершение любого ядра (ошибка или stop) рассылает сигнал остановки остальным ядрам; поведение одинаково для прямого подключения и распределения.

После завершения всех возвращается ошибка ядра с наименьшим индексом среди провалившихся, а не самой ранней по времени; `Closed` используется только как запасной вариант — при наличии реальной ошибки возвращается именно она.

`run_pinned` сам по себе не принимает параметр остановки; источник stop никогда не завершается, поэтому выход возможен только с ошибкой. Для чистого завершения используйте `run_pinned_with_stop` — после завершения каждое ядро выполняет нормальный `on_detach` и возвращается `Ok(())`.

## Гладкая остановка

`run_pinned_with_stop` принимает фабрику остановки. Фабрика вызывается для каждого ядра, но как только **любой** future завершается, runner рассылает событие остановки остальным ядрам; хранимый пропуск `Notify::notify_one` покрывает окно «ещё не опрошено», тогда как `notify_waiters` теряет событие при отсутствии ожидающих.

`itun::stop::ctrl_c` завершается по первому Ctrl+C, на Unix также реагирует на `SIGTERM`. Вооружение происходит при первом опросе внутри рантайма hio; бэкенд, не способный вооружить сигнал, приведёт к бесконечному ожиданию future, что сохранит работу устройства, а не превратит отсутствие сигнального механизма в молчаливую остановку.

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
  // Фабрика вызывается для каждого ядра; завершение любого future останавливает все ядра.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Управляющая сторона существует только на ядре, владеющем управляющим дескриптором. Это ядро продолжает обрабатывать команды, пока не завершится `on_detach` на остальных ядрах; ожидание закрытия порта ограничено 5 секундами, поэтому каждое ядро может разобрать адреса и маршруты в detach. Однако возврат вызова зависит от завершения future каждого ядра — если сеть никогда не завершается, принудительная отмена не выполняется.

`serve_local` также принимает future `stop`. Полный пример локальной имитации с остановкой — в `examples/ctrl_c.rs`.

Если в цикле отрисовки нужен опрос без ожидания future, используйте латку `CtrlC` из [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Вооружение Ctrl+C и SIGTERM (Unix) внутри рантайма hio.
  if !sig.watch_shutdown() {
    // Текущий поток вне рантайма hio — сигнал не вооружён.
    return;
  }
  loop {
    // Отрисовка кадра; один атомарный вызов чтения на кадр, без создания future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` и `hio_ctrl_c` разделяют один и тот же бэкенд сигналов. Пока не вызываются `watch` / `watch_shutdown`, владение латкой не устанавливает обработчик на уровне процесса и не порождает глобальных побочных эффектов.

## Динамическое управление

Каждый вход передаёт виртуальной сети клонируемый `CtlHandle`. Временные задачи могут добавлять/удалять виртуальные IPv6-адреса и маршруты или изменять MTU в ходе работы устройства.

Дескриптор отправляет команду и ждёт применения управляющим ядром: без блокировок, команда перемещается, а не копируется, очередь аллоцируется только при расширении.

- Дескриптор, созданный для уже завершённого запуска, немедленно возвращает `Closed`.
- Дескриптор, созданный до того, как runner возьмёт на себя управляющий сервис, ждёт следующего запуска, потому что именно тогда управляющее ядро существует и обрабатывает команды.
- Управляющий сервис при завершении запуска закрывает текущее поколение и открывает новое пустое; поэтому запоздалые отправки в гонке получают `Closed`, а не вечное молчание.

## Демонстрация использования

### Пользовательская виртуальная сеть и динамическое управление

Реализуйте `Vnet` для обработки IPv6-пакетов из ядра и управляйте адресами, маршрутами и MTU в рантайме через `CtlSink`:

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
    // Запись начального виртуального IPv6-адреса при подключении.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Добавление маркера инкапсуляции в зарезервированный хвост на месте, без перемещения данных полезной нагрузки.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // При первом пакете — однократное добавление адреса, маршрутов и настройка MTU; последующие партии не повторяют системные вызовы.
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

Полный пример — в `examples/echo_mock.rs`.

### Локальный запуск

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

`MockTunPair` находится в `itun::mock` и не рэкспортится из корня crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` импортируются непосредственно из корня `itun`.

### Маршрутизация нескольких виртуальных сетей через один адаптер

Фича `mux`, включённая по умолчанию, использует `ClaimTable` для проверки пересечения префиксов и отправки минимальных контрольных инкрементов, а `MuxRouter` распределяет потоки по кэшу на соответствующие виртуальные сети:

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
  // Третий аргумент — MTU самого устройства; используется для восстановления, когда последняя сеть с объявленным MTU покидает систему.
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

Полный пример — в `examples/mux_demo.rs`.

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

Управляет одной очередью и одной виртуальной сетью на текущем ядре. Сначала проверяется, что `Vnet::spec` помещается в блок пула, затем сеть подключается, отправка и приём чередуются, при остановке или ошибке выполняется `on_detach`. Ошибка цикла отчитывается в приоритете, иначе — ошибка отключения.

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

Запуск с привязкой по `queue_cnt`, одна виртуальная сеть на ядро. `Placement` выбирает CPU, по умолчанию приоритет у физических производительных ядер. Без источника остановки возврат возможен только при ошибке устройства или завершении ядра распределения.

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

Аналогично `run_pinned`, но каждое ядро получает future остановки; завершение любого рассылает сигнал остановки, итог — `Ok(())`. Число ядер, топология и геометрия проверяются до открытия устройства.

### `CtlServer::new`

Инкапсулирует уже открытый синхронный дескриптор управления устройством. На каждое ядро устройства должен приходиться ровно один экземпляр сервиса.

### `CtlServer::handle`

Создаёт `CtlHandle` на текущее поколение управления. После завершения запуска отправка через дескриптор возвращает `Closed`; дескриптор, созданный до запуска, ждёт следующего.

### `CtlServer::ctl`

Заимствованный у службы дескриптор устройства синхронизации можно использовать для настройки перед запуском или обратного считывания после выполнения.

### `CtlHandle`

Реализует `CtlSink`, `'static + Send + Sync + Clone`. `submit` отправляет `CtlCmd` в бесслужебную очередь и завершается после применения управляющим ядром; удобные методы для адресов, маршрутов и MTU предоставлены `CtlSink`.

### `stop::ctrl_c`

Ждёт первый Ctrl+C, на Unix также `SIGTERM`. Используется как фабрика для `run_pinned_with_stop` или future остановки для `serve_local`. При отсутствии сигнального бэкенда — бесконечное ожидание.

### `open_plat`

Открывает устройство для целевой платформы и возвращает `(PlatCtl, Vec<PlatQueue>)`. Linux поднимает интерфейс; macOS сначала открывает очереди, затем по имени строит управляющую сторону; Windows открывает или создаёт адаптер и сессию Wintun.

### `PlatCtl` / `PlatQueue`

Типы платформенного дескриптора управления и очереди, выбираемые на этапе компиляции: Linux — `LinuxTunCtl` / `LinuxTunQueue`, macOS — `MacTunCtl` / `MacTunQueue`, Windows — `WinTunCtl` / `WinTunQueue`. Они реализуют `TunCtl` и `TunQueue<Batch = PktBatch>` соответственно.

### `Error`

Ошибки фасадного слоя: `Tun(TunError)` — сбой контракта, `Io(std::io::Error)` — ошибка ОС рантайма или устройства.

### `Result`

`Result<T>` — псевдоним для `std::result::Result<T, Error>`, используется в `serve_local`, `run_pinned` и `run_pinned_with_stop`.

## Опциональные фичи

- `mux` (по умолчанию): рэкспорт `itun_mux` как `itun::mux` — обслуживание нескольких виртуальных сетей через один адаптер.
- `mock`: рэкспорт `itun_mock` как `itun::mock` — тестовое устройство без привилегий. `MockTunPair` импортируется только отсюда.
- `hot`: рэкспорт `elev` как есть; рэкспорт `hotup` как `itun::hot` и `hotup::abi` как `itun::abi` — для повышения привилегий, системных сервисов и горячего обновления динамических библиотек и исполняемых файлов.
- `full`: включает `mux`, `hot` и `mock` одновременно.

## Детали оценки производительности

${ ./bench/detail.md }

# itun

Місткоплатформна бібліотека-факада для віртуальної мережевої карти IPv6 на основі [hio](https://atomgit.com/net3/hio).

Маскує від бізнес-коду різниці в інтерфейсах ядра Linux, macOS та Windows; надає цикл передачі/отримання, прив'язаний до ядра, пул пакетів на одне ядро, керування адресами та маршрутами в рантаймі, а також можливість обслуговування кількох віртуальних мереж через одну віртуальну мережеву карту.

Для реалізації мережевих, тунельних та транспортних протоколів достатньо залежати від цього crate без безпосереднього вибору платформного бекенду.

## Оцінка продуктивності

${ ./bench.md }

## Структура модулів

- [itun_trait](https://crates.io/crates/itun_trait): керування пристроєм IPv6, динамічні зміни адрес і маршрутів, асинхронні контракти `TunQueue` та `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): пул пакетів `PktPool` на одне ядро без нулювання (за замовчуванням 128 байт зарезервovanого заголовка та 32 байт хвоста), розбір і фільтрація IPv6, контрольні суми за RFC 1071 та рушії GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): незалежні черги на кожне ядро `IFF_MULTI_QUEUE`, offload GSO/GRO TCP/UDP через `IFF_VNET_HDR`, керування `AF_NETLINK` та прапорець `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` у поєднанні з пакетною векторизованою передачею та отриманням `recvmsg_x` / `sendmsg_x` і BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): кільце спільної пам'яті Wintun із підключенням до IOCP для очікування пакетів, налаштування IP Helper `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): детермінована двонапрямкова симуляційна мережева карта без привілеїв.
- [itun_mux](https://crates.io/crates/itun_mux): таблиця перевірки перекриття префіксів, мінімальні керувальні інкременти та багатовідвідник із кешем потоків на одне ядро (за замовчуванням вмикається з характеристикою `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): місткоплатформне підвищення привілеїв та системні служби, моніторинг гарячого оновлення динамічних бібліотек і виконуваних файлів, а також асинхронне збирання старих версій (вмикається з характеристикою `hot`).

Платформний бекенд обирається через псевдоніми на етапі компіляції `PlatCtl`, `PlatQueue`, `open_plat`; у пакетному та керувальному шляхах немає розподілу через `dyn`.

## Зв'язок з hio

Рантайм, канали та обробка сигналів об'єднані в [hio](https://atomgit.com/net3/hio), розподіл блоків пакетів — в [hio_buf](https://crates.io/crates/hio_buf).

Цей crate вмикає характеристики `chan` та `signal` у hio:

- `CtlHandle` використовує безблоковий MPMC-канал із `hio::chan` та одноразові одиниці підтвердження, щоб передавати керувальні команди з будь-якого ядра на ядро пристрою.
- `stop::ctrl_c` використовує одноразове спостереження зупинки з `hio::signal` і спільний із бекендом сигналів процесу ластун.

Платформні бекенди окремо вмикають характеристику `watch` і використовують `hio::watch::wait_raw_fd` для очікування готовності TUN-дескриптора, керувального сокета або події Wintun, без холостого опитування.

Бізнес-код залежить лише від `itun`, без безпосереднього вибору чи налаштування платформних драйверів hio.

## Спосіб запуску

`run_pinned` отримує `&TunCfg` та закритий функціонал для створення віртуальної мережі за індексом; `serve_local` отримує відкриті черги, керувальну поверхню, пул пакетів та одну віртуальну мережу.

### `serve_local`

Поточний потік має виключну чергу; передача та отримання переплітаються в межах одного циклу, що підходить для передачі на одному ядрі, тестування або сценаріїв, де потоками керує сам викликаючий.

Керувальний канал одночасно обслуговується на тому самому ядрі, тому керувальні команди, подані локально або з іншого ядра, будять керувальне ядро незалежно від періодичного опитування.

### `run_pinned`

Робота прив'язується до ядер за `queue_cnt`. Віртуальна мережа кожного ядра створюється закритим функціоналом за індексом; закритий функцінал викликається двічі: перед відкриттям пристрою читається лише `Vnet::spec`, щоб відхилити геометрію, що не вміщується, після чого на тому ж ядрі створюється справжній робочий екземпляр. Конструктор не повинен займати виключні ресурси, оскільки тестовий екземпляр одразу відкидається.

Відповідність кількості черг і кількості ядер:

- Якщо кількість повернутих бекендом черг дорівнює кількості ядер, кожне ядро має виключну чергу і безпосередньо обслуговує пристрій.
- Якщо бекенд відкриває лише одну чергу (`utun`, Wintun), ядро №0 утримує пристрій і розсилає пакети на решту ядер за хешем потоку.
- Якщо кількість черг не дорівнює ні кількості ядер, ні 1 (або 0, або більше однієї, але не рівна кількості ядер), це вважається непідтримуванним бекендом, і видається помилка, а не примусове розподілення решти черг по кількох ядрах.

Ключ маршрутизації розсилки — хеш одностороннього п'ятитурового ключа; два напрями одного з'єднання потрапляють на різні ядра, тому стан кожного потоку слід розділяти за напрямком.

При заповненні каналу розсилки пакети скидаються аналогічно скиданню на мережевій карті, без блокування керувального ядра. Вихідні відповіді в кожній партії займають не більше ~`64 - 64/(кількість ядер+1)`, лишаючи місце для власного виходу цього ядра.

Виходи прямого з'єднання, owner розсилки та робочих ядер одночасно обробляються з отриманням пакетів і наданням вниз: коли `poll_tun_tx` довго повертає `Pending`, відбудується отримання пакетів і реакція на зупинку; він має бути відмінювальним. Після повернення `Ok(0)` повторне опитування відбувається лише при наступному отриманні, відповіді або події надання вниз.

### Перевірка геометрії

Геометрія буфера отримання визначається `TunCfg`, а `Vnet::spec` може вимагати лише менше. Якщо резерв заголовка, резерв хвоста або MTU перевищують значення конфігурації, `run_pinned` відхиляє мережу ще до відкриття пристрою, не передаючи їй блоків, вужчих за обіцяні.

`serve_local` не має доступу до `TunCfg`, тому порівняння залишається на відповідальності викликаючого.

### Зупинка та помилки

Завершення будь-якого ядра (помилка або зупинка) поширює команду зупинки на решту ядер; поведінка однакова для прямого з'єднання та розсилки.

Після завершення всіх повертається помилка ядра з найменшим індексом, а не тогочасно найраніша; `Closed` слугує лише запасним варіантом — якщо існує реальна помилка, повертається вона.

`run_pinned` не має параметра зупинки, джерело stop ніколи не завершується, тому завершення можливе лише помилкою. Для коректної зупинки використовуйте `run_pinned_with_stop`; після завершення кожне ядро проходить звичайний `on_detach` і повертає `Ok(())`.

## Коректне припинення

`run_pinned_with_stop` отримує фабрику зупинки. Фабрика викликається по разу на кожне ядро, але щойно **будь-який** future завершується, runner поширює подію зупинки на решту ядер; збережений дозвіл `Notify::notify_one` достатній для покриття вікна «ще не опитано», тоді як `notify_waiters` втрачає подію, коли очікувачів немає.

`itun::stop::ctrl_c` завершується при першому Ctrl+C, на Unix одночасно реагує на `SIGTERM`. Його слід вперше опитати в межах рантайму hio, щоб встановити обробник; бекенд, що не може встановити обробник сигналів, залишає future у підвішеному стані назавжди, зберігаючи пристрій у роботі, а не перетворюючи відсутній механізм сигналів на мовчазну зупинку.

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
  // Фабрика викликається по разу на кожне ядро; завершення будь-якого future зупиняє всі ядра.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Керувальна поверхня існує лише на ядрі, що утримує керувальний дескриптор. Це ядро продовжує обробляти команди, доки `on_detach` решти ядер не завершиться; на очікування закривання порту є обмеження 5 секунд, тому кожне ядро може прибрати адреси та маршрути під час detach. Але повернення виклику залежить від завершення futures кожного ядра; якщо мережа сама ніколи не повертає, її не скасовується примусово.

`serve_local` також приймає `stop` future. Повний приклад локальної симуляційної зупинки див. `examples/ctrl_c.rs`.

Якщо потрібно опитувати в циклі рендерингу без очікування на future, скористайтеся ластуном `CtrlC` з [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Встановлює обробник Ctrl+C та SIGTERM (Unix) в межах рантайму hio.
  if !sig.watch_shutdown() {
    // Поточний потік поза рантаймом hio, обробник сигналів не встановлено.
    return;
  }
  loop {
    // Рендерить один кадр; на кожний кадр лише одне атомне читання, без створення future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` та `hio_ctrl_c` спільно використовують один бекенд сигналів. Поки не викликані `watch` / `watch_shutdown`, саме утримання ластуна не встановлює процесний обробник і не спричиняє глобальних побічних ефектів.

## Динамічне керування

Кожен вхідний пункт передає клонувану `CtlHandle` віртуальній мережі. Нижчестоячі завдання можуть додавати та вилучати віртуальні адреси IPv6 і маршрути під час роботи пристрою, а також коригувати MTU.

Дескриптор подає одну команду і чекає, доки керувальне ядро її застосує: без блокувань на всьому шляху, сама команда переміщується, а не копіюється, черга розподіляється лише при розширенні.

- Дескриптор, створений для вже завершенного запущення, одразу повертає `Closed`.
- Дескриптор, створений до того, як runner утримує керувальну службу, очікує наступного запущення, оскільки саме тоді керувальне ядро існує та обробляє команди.
- Керувальна служба на завершенні запущення закриває поточне покоління і відкриває порожнє нове покоління, тому запізнена подача в умовах гонки також отримує `Closed`, а не вічне мовчання.

## Демонстрація використання

### Кастомна віртуальна мережа та динамічне керування

Реалізуйте `Vnet` для обробки IPv6-пакетів від ядра та додавання/вилучення адрес і маршрутів або коригування MTU через `CtlSink` під час роботи:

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
    // Записує початкову віртуальну адресу IPv6 під час підключення.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Додає маркер інкапсуляції в зарезервовану хвостову частину на місці, без переміщення даних навантаження.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Перший пакет: одноразово додає адреси та маршрути і налаштовує MTU; подальші партії не повторюють системні виклики.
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

Повний робочий приклад див. `examples/echo_mock.rs`.

### Локальний запуск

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

`MockTunPair` знаходиться в `itun::mock` і не експортується повторно з кореня crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` імпортовуються напряму з кореня `itun`.

### Розподіл кількох віртуальних мереж на одній мережевій карті

Модуль `mux` (увімкнено за замовчуванням) використовує `ClaimTable` для перевірки перекриття префіксів та передачі мінімальних керувальних інкрементів, розподіляючи за кешем потоків через `MuxRouter` на відповідну віртуальну мережу:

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
  // Третій параметр — MTU самого пристрою: коли остання мережа, що визначила MTU, від'єднується, ним відновлюється початкове значення.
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

Повний приклад див. `examples/mux_demo.rs`.

## Інтерфейси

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

Обслуговує одну чергу та одну віртуальну мережу на поточному ядрі. Спершу перевіряється, чи `Vnet::spec` вміщується в блоки пулу, потім підключається мережа, передача та отримання переплітаються; після зупинки або помилки виконується `on_detach`. Спершу звіт про помилку циклу, інакше — про зняття.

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

Робота прив'язується до ядер за `queue_cnt`, по одній віртуальній мережі на ядро. `Placement` обирає CPU, за замовчуванням пріоритет фізичних продуктивних ядер. Без джерела зупинки повернення можливе лише за помилкою пристрою або завершенням робочого ядра розсилки.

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

Аналогічно `run_pinned`, але кожне ядро отримує future зупинки; завершення будь-якого поширює зупинку, завершується `Ok(())`. Кількість ядер, топологія та геометрія перевіряються до відкриття пристрою.

### `CtlServer::new`

Інкапсулює відкритий синхронний керувальний дескриптор пристрою. На кожне ядро пристрою має бути лише одна служба.

### `CtlServer::handle`

Створює `CtlHandle`, що вказує на поточне покоління керування. Після завершення запущення подання команд через цей дескриптор повертає `Closed`; дескриптор, створений до початку запущення, очікує наступного.

### `CtlServer::ctl`

Позичає синхронний дескриптор пристрою, що утримує служба; придатний для налаштування перед запуском або читання після запуску.

### `CtlHandle`

Реалізує `CtlSink`, `'static + Send + Sync + Clone`. `submit` передає `CtlCmd` у безблокову чергу та завершується після застосування керувальним ядром; зручні методи для адрес, маршрутів та MTU надає `CtlSink`.

### `stop::ctrl_c`

Очікує перший Ctrl+C, на Unix одночасно очікує `SIGTERM`. Використовується як фабрика для `run_pinned_with_stop` або stop future для `serve_local`. Якщо бекенд сигналів недоступний, future залишається підвісним назавжди.

### `open_plat`

Відкриває пристрій для цільової платформи та повертає `(PlatCtl, Vec<PlatQueue>)`. Linux піднімає інтерфейс; macOS спочатку відкриває чергу, потім за її ім'ям будує керувальну поверхню; Windows відкриває або створює адаптер і сесію Wintun.

### `PlatCtl` / `PlatQueue`

Платформні типи керувального дескриптора та черги, вибрані на етапі компіляції: Linux — `LinuxTunCtl` / `LinuxTunQueue`, macOS — `MacTunCtl` / `MacTunQueue`, Windows — `WinTunCtl` / `WinTunQueue`. Вони відповідно реалізують `TunCtl` та `TunQueue<Batch = PktBatch>`.

### `Error`

Помилки шару-факади: `Tun(TunError)` — невиконання контракту, `Io(std::io::Error)` — помилка операційної системи рантайму або пристрою.

### `Result`

`Result<T>` — псевдонім для `std::result::Result<T, Error>`, використовується в `serve_local`, `run_pinned` та `run_pinned_with_stop`.

## Необов'язкові характеристики

- `mux` (за замовчуванням): повторний експорт `itun_mux` як `itun::mux`, можливість обслуговування кількох віртуальних мереж через одну мережеву карту.
- `mock`: повторний експорт `itun_mock` як `itun::mock`, надання тестового пристрою без привілеїв. `MockTunPair` імпортується лише звідси.
- `hot`: незмінний повторний експорт `elev`; `hotup` експортується як `itun::hot`, `hotup::abi` — як `itun::abi`, для підвищення привілеїв, системних служб та гарячого оновлення динамічних бібліотек і виконуваних файлів.
- `full`: вмикає одночасно `mux`, `hot` та `mock`.

## Деталі оцінки продуктивності

${ ./bench/detail.md }

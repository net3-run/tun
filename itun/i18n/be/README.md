# itun

Кросплатформеная бібліятэка фасаднага ўзроўню IPv6-віртуальных сеткавых адаптараў на аснове [hio](https://atomgit.com/net3/hio).

Аддзяляе дакладнікавы код ад розніц у ядровых інтэрфейсах Linux, macOS і Windows; праяўляе цыклі перадачы/прыёму, прывязаныя да ядра працэсара, пул пакетаў аднаго ядра, кіраванне адрасамі і маршрутамі ў часе руху, а таксама магчымасць аднаго віртуальнага адаптара несіць некалькі віртуальных сетак.

Рэалізацыі сеткавых, тунэльных і транспартных пратаколаў патрабуюць толькі гэтай crate; непасрэдна выбіраць платформавае бэкэнды не трэба.

## Ацэнка выконвання

${ ./bench.md }

## Структура модуляў

- [itun_trait](https://crates.io/crates/itun_trait): кіраванне IPv6-прыладамі, дынамічнае змяненне адрасоў/маршрутаў, асінхронныя кантракты `TunQueue` і `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): нульавы пул пакетаў аднаго ядра `PktPool` (па замачанні: 128 баіт рэзерву галавы і 32 баіт рэзерву хваста), разбор і фільтрацыя IPv6, сумаспраўджэнне RFC 1071 і рухавікі GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): незалежныя чаргі на ядро `IFF_MULTI_QUEUE`, разгрузка TCP/UDP GSO/GRO праз `IFF_VNET_HDR`, кіраванне `AF_NETLINK` і `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` з масавай вектарнай перадачай/прыёмам праз `recvmsg_x` / `sendmsg_x` і BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): абменная памяць Wintun у чарзе IOCP для чакання пакетаў, наладка `DadTransmits = 0` праз IP Helper.
- [itun_mock](https://crates.io/crates/itun_mock): дыяпазонны двустаронкі сімуляваны сеткавы адаптар без прывілеяў.
- [itun_mux](https://crates.io/crates/itun_mux): табліца праверкі перасячэння прэфіксаў, мінімальныя кіравальныя дэльты і аднастраенны кэш патокаў-розніц (па замачанні ўключаецца з рэжымам `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): кросплатформеная прамоцыя прав і сістэмныя службы, нагляд за гарачым абнаўленнем дынамічных бібліятэк і выканаўчых файлаў і асінхроннае выкарыстанне старых версій (ўключаецца з рэжымам `hot`).

Платформавае бэкенды выбіраюцца праз кампіляцыйныя псеўданомы `PlatCtl`, `PlatQueue`, `open_plat`; ні ў шляху пакетаў, ні ў шляху кіравання няма дыспачыру `dyn`.

## Звязь з hio

Паслугі, каналы і абпрацоўка сігналаў абяднаны ў [hio](https://atomgit.com/net3/hio); алкацыя блокоў пакетаў абяднана ў [hio_buf](https://crates.io/crates/hio_buf).

Гэта crate ўключае ў hio рэжымы `chan` і `signal`:

- `CtlHandle` выкарыстоўвае бязабаронны MPMC-канал і аднаразовыя адказныя адзінкі з `hio::chan`, каб даставіць кіравальныя каманды з любога ядра на ядро прылады.
- `stop::ctrl_c` выкарыстоўвае аднаразовае назіранне за скарачэннем з `hio::signal`, дзяліць адзіны счэп з бэкендам сігналаў працэсу.

Платформавае бэкенды ўключаюць рэжым `watch`, чакаюць гатовасці TUN-дэскрыптара, кіравальнага сокета або падзеі Wintun праз `hio::watch::wait_raw_fd`, без марнага палявання.

Дамаўленневы код залежыць толькі ад `itun`; непасрэдна выбіраць або наладжваць платформавае драйверы hio не трэба.

## Спосаб запуску

`run_pinned` прымае `&TunCfg` і замыканне «стварыць віртуальную сетку па індэксе»; `serve_local` прымае ўжо адкрытыя чаргі, кіравальны бок, пул пакетаў і адну віртуальную сетку.

### `serve_local`

Бягучы паток мае эксклюзіўны доступ да адной чаргі; перадача і прыём пераплятаюцца ў адным цыкле, што падыходзіць для аднастраеннай перадачы, тэстаў або сцэнарыяў, дзе дамаўленневы сам кіруе патокам.

Кіравальны канал прыводзіцца канкурэнтна на тым жа ядры, таму кіравальныя каманды, дастаўленыя мясцована або з іншага ядра, заўсёды будзяць кіравальнае ядро, без разліковага палявання。

### `run_pinned`

Запуск па ядрах згодна з `queue_cnt`. Віртуальная сетка кожнага ядра ствараецца замыканнем па індэксе; замыканне выклікаецца двучасова: да адкрыцця прылады чытаецца толькі `Vnet::spec`, каб адхіліць геаметрыю, якая не ўмяшчаецца, потым на гэтым ядры ствараецца рэальны інстанс. Канструктар не павінен захоплваць эксклюзіўныя рэсурсы, бо прабны інстанс адразу сарвечваецца.

Сувязь колькасці чарог з колькасцю ядраў:

- Калі бэкэнд вяртае колькасць чарог, роўную колькасці ядраў, кожнае ядро мае ўласную чаргу і непасрэдна прыводзіць прыладу.
- Калі бэкэнд выконвае толькі адну чаргу (`utun`, Wintun), ядро №0 трымае прыладу і разбірае пакеты па хэш-ключы патокаў на астатнія ядры.
- Калі колькасць чарог адрозніваецца ад колькасці ядраў і не роўная 1 (0, або больш за адну, але не роўная колькасці ядраў) — гэта лічыцца няздольнасцю бэкенду, і памылка выдаецца адразу, замест таго каб штучна дзяліць астатнія чаргі на некалькі ядраў.

Ключ разбіраў — аднабаковы хэш пяцікаркаса; два напрамкі аднаго падлучэння трапляюць на розныя ядры, таму стан кожнага патока трымаецца па напрамку.

Пры поўным канале разбіркаў канчатак лічыцца кіраваннем адаптара, не блакуе кіравальнае ядро. Адпраўка ўверх кожнай партыі займае не больш за прыблізна `64 - 64/(колькасць ядраў+1)`, пакідаючы месца для выхodu ўласнага ядра.

Выходныя канцы прамога злучэння, уласніка разбіркаў і рабочых ядраў паралельна збіраюцца з прыёмам/нізкім: `poll_tun_tx` можа доўга быць `Pending`, але прыём і рэакцыя на скарачэнне працягваюцца; ён павінен быць адменным. Пасля вяртання `Ok(0)` неабходна чакаць наступны прыём, адказ або ніжнюю падзею, каб зноў запалючаць.

### Праверка геаметрыі

Геаметрыя прыёмных буфераў вызначаецца `TunCfg`; `Vnet::spec` можа патрабаваць толькі меншае. Калі рэзерў галавы, рэзерў хваста або MTU перавышаюць значэнне канфігурацыі, `run_pinned` адхіляе сетку да адкрыцця прылады, не перадаючы яе блокі ўзьвужаней, чым абяцаны.

`serve_local` не мае `TunCfg`; гэта параўнанне ляжа на дамаўленневым.

### Скарачэнне і памылкі

Завяршэнне любога ядра (памылка або stop) распраўляе скарачэнне на астатнія ядры; паводзіны прамога злучэння і разбіркаў аднолькавыя.

Пасля завяршэння ўсіх вяртаецца памылка ядра з найменшым індэксам, а не храналагічна першай; `Closed` толькі як запасны, пры наяўнасці рэальнай памылкі вяртаецца рэальная памылка.

`run_pinned` сам не мае параметра скарачэння, крыніца stop ніколі не завершаецца, таму завяршэнне толькі памылкай. Для чыстага скарачэння выкарыстоўвайце `run_pinned_with_stop`; пасля завяршэння кожнае ядро ідзе нармальным `on_detach` і вяртае `Ok(())`.

## Мяккае скарачэнне

`run_pinned_with_stop` прымае завод скарачэння. Завод выклікаецца раз на ядро, але як толькі **хуткая** future завершана, runner распраўляе падзею скарачэння на астатнія ядры; захаваны дазвол `Notify::notify_one` дастатковы, каб пакрываць акно «яшчэ не poll», тады як `notify_waiters` страчвае падзею, калі няма чакальнікаў.

`itun::stop::ctrl_c` завершаецца пры першым Ctrl+C; на Unix адначасова рэагуе на `SIGTERM`. Ён павінен быць узброены пры першым poll у паслуге hio; бэкенды, якія не могуць узброіць сінал, будзе future завесу навекі, трымаючы прыладу ў працы, замест таго каб адсутнасць сігнальнай інфраструктуры рабіла ціхае скарачэнне.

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
  // Завод выклікаецца раз на ядро; завяршэнне любой future скарачае ўсе ядры.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Кіравальны бок існуе толькі на ядры, якое трымае кіравальны сэрвіс. Гэта ядро будзе абпрацоўваць каманды, пакуль `on_detach` астатніх ядраў не завершацца; чаканне закрыцця порта мае абмежаванне ў 5 секунд, таму кожнае ядро можа ачысціць адрасы і маршруты ў detach. Але вяртанне выкліку ўсё роўна залежыць ад таго, завершаны future кожнага ядра; калі сетка сама ніколі не вяртаецца, яе не скасуюць прымусова.

`serve_local` таксама прымае `stop` future. Поўны прыклад лакальнага сімуляванага скарачэння ў `examples/ctrl_c.rs`.

Калі патрэбна паляваць у цыкле афармлення, не чакаючы future, выкарыстоўвайце счэп `CtrlC` з [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Узбрайце Ctrl+C і Unix SIGTERM у паслуге hio.
  if !sig.watch_shutdown() {
    // Бягучы паток не ў паслуге hio; сігналы не ўзброены.
    return;
  }
  loop {
    // Афарміце кадр; кожны кадр — адно атрэнаваначытаванне, без стварэння future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` і `hio_ctrl_c` дзеляць адзін бэкэнд сігналаў. Пакуль не выклікаць `watch` / `watch_shutdown`, трыманне счэпа само па сабе не ўсталёўвае працэсары сігналаў і не стварае глабальных бакавых эфектаў.

## Дынамічнае кіраванне

Кожны ўваход аддае клонавальны `CtlHandle` віртуальнай сетцы。Нізкія задачы могуць дадаваць і вымаўляць віртуальныя IPv6-адрасы і маршруты або карэкцеяце MTU падчас працы прылады。

Сэрвіс пашае адну каманду і чакае, пакуль ядро кіравання яе прыменіць: без замкаў, сама каманда перадаецца (муджуецца), а не капіюецца, чарга адыруе толькі пры пашырэнні.

- Сэрвіс, створаны для ўжо завершанага запуску, адразу вяртае `Closed`.
- Сэрвіс, створаны, пакуль ніякі runner не трымае кіравальную паслугу, будзе чакаць наступны запуск, бо менавіта тады кіравальнае ядро існуе і абпрацоўвае каманды.
- Кіравальная паслуга пры заканчэнні запуску закрывае бягучае пакаленне і адчыняе пустое новае; таму пазніцелыя пашанні ў гонцы таксама атрымаюць `Closed`, а не вечнае чаканне.

## Дэманстрацыя выкарыстання

### Уласныя віртуальныя сеткі і дынамічнае кіраванне

Рэалізуйце `Vnet` для абпрацоўкі IPv6-пакетаў ад ядра і праз `CtlSink` дадавайце/вымаўляйце адрасы, маршруты або карэкцеяце MTU ў часе руху:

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
    // Пры маунце запішыце пачатковыя віртуальныя IPv6-адрасы.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // У рэзерваваным хвасце дадайте маркер капсуляцыі на месцы, без пераносу даных.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Пры першым пакце адначасова дадайте адрас, маршрут і карэкцеяце MTU; наступныя партыі не паўтараюць сістэмныя выклікі.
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

Поўны працуючы прыклад ў `examples/echo_mock.rs`.

### Лакальны запуск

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

`MockTunPair` знаходзіцца ў `itun::mock`, не пера-экспартуецца з кораня crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` імпартуюцца напрамую з кораня `itun`.

### Разбірка некалькіх віртуальных сетак па адным адаптары

Уключаны па замачанні модуль `mux` выкарыстоўвае `ClaimTable` для праверкі перасячэння прэфіксаў і распаўсюджвання мінімальных кіравальных дэльт, праз `MuxRouter` разбірае па кэшы патокаў на адпаведныя віртуальныя сеткі:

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
  // Трэці параметр — MTU самога прылады: апошняя сетка, якая абвясціла MTU, выкарыстоўвае яго для аднаўлення пры выхадзе.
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

Поўны прыклад ў `examples/mux_demo.rs`.

## Інтэрфейс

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

На бягучым ядры прыводзіць адну чаргу і адну віртуальную сетку. Спачатку праверае, ці ўмяшчаецца `Vnet::spec` у блокі пула, потым маунтуе сетку, пераплятае перадачу/прыём, пасля скарачэння або памылкі выконвае `on_detach`. Памылка цыкла паведамляецца першым, інакш — памылка адмаўлення.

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

Запуск па ядрах згодна з `queue_cnt`, адна віртуальная сетка на ядро. `Placement` выбірае CPU, па замачанні першымі ідуць фізічныя перформанс-ядры. Без крыніцы скарачэння вяртанне толькі пры памылцы прылады або завяршэнні рабочага ядра разбіраў.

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

Гэта `run_pinned` + future скарачэння на ядро; завяршэнне адной распраўляе скарачэнне і завяршаецца з `Ok(())`. Колькасць ядраў, топалогія і геаметрыя праверваюцца да адкрыцця прылады.

### `CtlServer::new`

Абгортвае ўжо адкрыты сінхронны сэрвіс кіравання прыладай. На кожным ядры прылады павінен быць толькі адзін інстанс паслугі.

### `CtlServer::handle`

Стварае `CtlHandle`, які паказвае на бягучае кіравальнае пакаленне. Пасля завяршэння запуску каманды сэрвісу вяртаюць `Closed`; сэрвіс, створаны да пачатку запуску, чакае наступны запуск.

### `CtlServer::ctl`

Забірае сэрвіс кіравання прыладай, які трымае паслуга; можа выкарыстоўвацца для наладкі да запуску або чытання пасля запуску.

### `CtlHandle`

Рэалізацыя `CtlSink`, `'static + Send + Sync + Clone`. `submit` пакладе `CtlCmd` у бязабаронную чаргу і завершыцца пасля прымянення на кіравальным ядры; хуткія метады адрасоў, маршрутаў і MTU дастаўляе `CtlSink`.

### `stop::ctrl_c`

Чакае першы Ctrl+C; на Unix таксама чакае `SIGTERM`. Выкарыстоўваецца як завод для `run_pinned_with_stop` або future скарачэння для `serve_local`. Без даступнага бэкенду сігналаў future завясаецца навекі.

### `open_plat`

Адчыняе прыладу для мэты платформы і вяртае `(PlatCtl, Vec<PlatQueue>)`. Linux узведзе інтэрфейс; macOS спачатку адчыняе чаргі, потым стварае кіравальны бок па імені; Windows адчыняе або стварае адаптар і сэсію Wintun.

### `PlatCtl` / `PlatQueue`

Кампіляцыйна абраныя тыпы кіравання і чарог платформы: Linux — `LinuxTunCtl` / `LinuxTunQueue`, macOS — `MacTunCtl` / `MacTunQueue`, Windows — `WinTunCtl` / `WinTunQueue`. Яны адпаведна рэалізуюць `TunCtl` і `TunQueue<Batch = PktBatch>`.

### `Error`

Памылкі фасаднага ўзроўню: `Tun(TunError)` перадае збой кантракту, `Io(std::io::Error)` перадае аператыўны збой паслугі або прылады.

### `Result`

`Result<T>` — псеўданым `std::result::Result<T, Error>`, які выкарыстоўваюць `serve_local`, `run_pinned` і `run_pinned_with_stop`.

## Абачныя рэжымы

- `mux` (па замачанні): пера-экспартуе `itun_mux` як `itun::mux`, каб адзін сеткавы адаптар несце некалькі віртуальных сетак.
- `mock`: пера-экспартуе `itun_mock` як `itun::mock`, дае прыладу для тэстаў без прывілеяў. `MockTunPair` можна імпартаваць толькі адсюд.
- `hot`: пера-экспартуе `elev` без змен; `hotup` як `itun::hot`, `hotup::abi` як `itun::abi` — для прамоцыі прав, сістэмных службаў, гарачага абнаўлення дынамічных бібліятэк і выканаўчых файлаў.
- `full`: адначасова ўключае `mux`, `hot` і `mock`.

## Падрабязнасці ацэнкі выконвання

${ ./bench/detail.md }

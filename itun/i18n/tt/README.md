# itun

[hio](https://atomgit.com/net3/hio) нигезендә төзелгән платформалар арасында эшли торган IPv6 виртуаль адаптер фасад кытлыгы.

Бизнес-кодтан Linux, macOS һәм Windows көрнел интерфейслары аермасын яшерә, төгәлгә бәйләнгән җибәрү-алучы циклларын, бер төгәл пакет пулын, runtime адреслар һәм маршрутларны идарә итүне, шулай ук бер виртуаль адаптер аша берничә виртуаль челпәрне йөртү мөмкинлеген бирә.

Челпәр, туннель һәм тапшыру протоколларын тормышка ашыру өчен бары тик шул crate-ка таяну җитә, платформаның backend-ын турыдан-туры сайлау кирәк түгел.

## Тизлек бәяләнеше

${ ./bench.md }

## Модуль төзелеше

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 җайланманы идарә итү, динамик адрес/маршрут үзгәртүләр, `TunQueue` һәм `Vnet` асинхрон контракты.
- [itun_pkt](https://crates.io/crates/itun_pkt): нуль-аллокацияле, нуль-копияле бер төгәл `PktPool` (башлангыч 128 байт баш бушартмасы һәм 32 байт ахыр бушартмасы), IPv6 таркату фильтрлары, RFC 1071 тикшерү суммасы һәм GRO/GSO движоклары.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` һәр төгәлгә аермада сыра, `IFF_VNET_HDR` TCP/UDP GSO/GRO оффлод, `AF_NETLINK` идарә һәм `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` белән `recvmsg_x` / `sendmsg_x` пакетлар белән векторлаштырылган җибәрү-алу һәм BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun уртак хәтер циклы IOCP аша пакетлар көтү, IP Helper аша `DadTransmits = 0` көйләү.
- [itun_mock](https://crates.io/crates/itun_mock): привилегиясыз, билгеле ике яклы симуляция адаптеры.
- [itun_mux](https://crates.io/crates/itun_mux): префикслар кабыну тикшерү табельләре, минималь контрол приросты һәм бер төгәл агым кэше дивертер (башлангыч `mux` үзенчәлеге белән актив).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): платформалар арасында өстәмә хокуклар бирү һәм системалар сервисы, динамик кытлыклар һәм үрелешчән файлларны җылы яңарту күзәтүе һәм иртәрак версияләрне асинхрон җыю (`hot` үзенчәлеге белән актив).

Платформаның backend-ы компиляция вакытындагы `PlatCtl`, `PlatQueue`, `open_plat` алиаслары белән сайлана, пакет юлларында һәм контрол юлларында `dyn` диспетчерлау юк.

## hio белән бәйләнеше

Runtime, каналлар һәм сигнал эшкәртү [hio](https://atomgit.com/net3/hio) бердөштә берләштерелгән, пакет блокларын бүлү [hio_buf](https://crates.io/crates/hio_buf) бердөштә берләштерелгән.

Бу crate hio-ның `chan` һәм `signal` үзенчәлекләрен ача:

- `CtlHandle` `hio::chan` калвысыз MPMC каналы һәм бер тапкырлы җавап берәмлеген кулланып, контрол тәртипләрен теләсә кайсы төгәлдән җайланма төгәленә җибәрә.
- `stop::ctrl_c` `hio::signal` бер тапкырлы тукталу күзәтүен куллана, процесс сигнал backend-ы белән бер үк шәләр өрешен уртак куллана.

Платформаларның backend-лары аермада `watch` үзенчәлеген ачатлар, `hio::watch::wait_raw_fd` ярдәмендә TUN дескрипторы, контрол сокет яки Wintun вакыйгасы әзерлеккә көтәләр, буш polling ясамаулар.

Бизнес-код бары тик `itun`-га таяна, hio платформалар драйверларын турыдан-туры сайлау яки көйләү кирәк түгел.

## Уңайту ысуллары

`run_pinned` `&TunCfg` һәм "индекс буенча виртуаль челпәр тудыру" closure-ын кабул итә; `serve_local` ачылган сыраны, контрол ягын, пакет пулын һәм бер виртуаль челпәрне кабул итә.

### `serve_local`

Бу тред бер сыраны аерып тотарга, җибәрү-алу бер цикл эчендә алышып барга, бер төгәл тапшыру, тестлар яки чакыручы тредларны үзе идарә иткән сценарийлар өчен уңай.

Контрол каналы бер үк төгәлдә параллель идарә ителә, шуңа күрә җирле яки төгәлнәр аша бирелгән контрол тәртипләре контрол төгәлен уята, таймер polling-га таянмый.

### `run_pinned`

`queue_cnt` буенча төгәлләргә бәйләп уңа. Һәр төгәлнең виртуаль челпәре closure тарафыннан индекс буенча тудырыла; closure ике тапкыр чакырыла: җайланманы ачудан башлап `Vnet::spec` кенә укыла, урмаса геометрияне кире кагу өчен, аннары бу төгәлдә чын уңучы инстанция тудырыла. Конструктор аермада ресурсларны тотырга мөмкин түгел, чөнки тикшерү инстанциясе шунда ук ташлана.

Сыралар саны һәм төгәлләр саны арасындагы бәйләнеш:

- Backend-кайтарылган сыралар саны төгәлләр санна тигез булса, һәр төгәл бер сыраны аерып тотарга, җайланманы турыдан-туры хәрәкәтләндерә.
- Backend бер генә сыраны күрсәтсә (`utun`, Wintun), 0-нче төгәл җайланманы тотарга, агым хәш буенча пакетларны калган төгәлләргә тарата.
- Сыралар саны җиренчә төгәлләр сан да, 1 дә түгел (0, яки бернәрсәдән күбрәк ләкин төгәлләр санна тигез түгел) булса, backend-ахматмый дип санала, турыдан-туры хата бирелә, калган сыраларны күп төгәлләргә катып бүлмәсә.

Фан-аут маршруты ачкычы - бер яклы 5-түбәш хәш, бер үк үрнәнешнең ике юнәлеше төрле төгәлләргә эләгә, шуңа күрә һәр агым халәте юнәлеш буенча аерым тотарга.

Фан-аут юлының каналы тулса, адаптер пакетларны төшеп калдыра, контрол төгәлен тоткарламаз. Югары юнәлеш җаваплары һәр тапканда иң күбе `64 - 64/(төгәлләр+1)` җыя, үз төгәлнең чыгарышы өчен урын калдыра.

Туры тоташу, фан-аут owner һәм эш төгәлләренең чыгарышлары алучы/үз-аркалы polling белән параллель эшли: `poll_tun_tx` озакка `Pending` булса да пакетлар кабул ителә һәм тукталуга җавап бирелә; ул cancel-лы булырга тиеш. `Ok(0)` кайткач, киләсе пакет кабулы, җавап яки үз-арка вакыйгасын көтәргә кирәк, аннары яңадан polling.

### Геометрия тикшерүе

Пакет кабул буферының геометриясе `TunCfg` белән билгеләнә, `Vnet::spec` кенә аңнан азрак таләп итә ала. Баш бушартмасы, ахыр бушартмасы яки MTU көйләгән кыйммәттән артып китсә, `run_pinned` җайланманы ачудан башлап шул челпәрне кире кага, вәгъядән таррак блокны бирми.

`serve_local` `TunCfg` алмый, бу чагыштыруны чакыручы җавап бирә.

### Тукталу һәм хаталар

Бер генә төгәл тәмамланса (хата яки stop), калган төгәлләргә тукталу тапшырыла, туры тоташу һәм фан-аут бер үк хәрәкәт итә.

Барлык тәмамлангач, иң кечкенә индекслы хата төгәленең хатасы кайтарыла, вакыт буенча иң беренче түгел; `Closed` фәкать fallback буларак, чын хата булса чын хата кайтарыла.

`run_pinned` үзе stop параметры юк, stop чыганагы тәмамланмый, шуңа күрә хата белән генә тәмамлана. Тазалы тукталу кирәк булса `run_pinned_with_stop` кулланыгыз, тәмамлангач һәр төгәл гадәти `on_detach` аша уза һәм `Ok(())` кайтарыла.

## Тазалы тукталу

`run_pinned_with_stop` тукталу фабрикасы кабул итә. Фабрика һәр төгәл өчен бер тапкыр чакырыла, ләкин **бер генә** future тәмамланса, runner тукталу вакыйгасын калган төгәлләргә тапшыра; `Notify::notify_one` саклау рөхсәте "тагын poll ителмәгән" тәрәзәсен капларга җитә, ә `notify_waiters` көтүчеләр булмаганда вакыйганы югалта.

`itun::stop::ctrl_c` беренче Ctrl+C вакытында тәмамлана, Unix-та шундый `SIGTERM`-ка җавап бирә. Ул hio runtime эчендә беренче poll ахырында гына җаела; сигнал җайлый алмый торган backend future-ны мәңге тотарга, шул сәбәптан җайланма эшләвен дәвам итәр, юк сигнал инфраструктурасын тын тукталуга әйләндермәс.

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
  // Фабрика һәр төгәл өчен бер тапкыр чакырыла; кайсыдыр future тәмамланса, бөтен төгәлләр туктатыла.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Контрол ягы фәкать контрол handle тоткан төгәлдә генә була. Бу төгәл буйлар төгәлләрнең `on_detach` беткәнче буйрыкларны эшкәртә; порт ябуны көтү 5 секунд чикле, шуңа күрә һәр төгәл detach-та адреслар һәм маршрутларны тазала ала. Ләкин чакыру кайтышы әлегә дә һәр төгәл future-сы тәмамланганына бәйле, челпәр үзе кайтмаса күрмә кыскарылмый.

`serve_local` шулай ук `stop` future кабул итә. Тулы җирле симуляция тукталу күрнәге `examples/ctrl_c.rs`-та.

Rendering циклында future көтмичә polling кирәк булса, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) `CtrlC` шәләр өрешен кулланыгыз:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio runtime эчендә Ctrl+C һәм Unix SIGTERM җайлау.
  if !sig.watch_shutdown() {
    // Берәнче тред hio runtime эчендә түгел, сигнал җаелмаган.
    return;
  }
  loop {
    // Бер кадр ташлама; һәр кадрда бер генә атом укыу, future тудырылмый.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` һәм `hio_ctrl_c` бер үк сигнал backend-ын уртак куллана. `watch` / `watch_shutdown` чакырмасаң, шәләр өрешен тоту үзенә процесс handler орнатмый һәм глобаль күп янә тәэсир итүләр тудырмаз.

## Динамик контрол

Бер генә вход та килеп-копиле `CtlHandle` бирер виртуаль челпәргә. Аскы алымнары җайланма эшләгәндә виртуаль IPv6 адреслар һәм маршрутлар өстәп/юклап яки MTU көйли ала.

Handle бер тәртип биреп контрол төгәле кулланырга көтә: бөтен юлда калвысыз, тәртип үзенә күчерелә, копияләштерелми, сыра кенә киңәюдә генә бүленә.

- Беткән уңай өчен тудырылган handle шунда ук `Closed` кайтарыла.
- Тагын runner контрол сервисын тотмаганда тудырылган handle киләсе уңайны көтә, чөнки шул вакытта гына контрол төгәле булып тора һәм тәртипләрне эшкәртә.
- Контрол сервисы уңай тәмамлангач элекке generation-ны яба һәм буш яңа generation ача, шуңа күрә race-та соң килгән submit да `Closed` ала, мәңге җавапсыз калмаска.

## Куллану күрсәтүе

### Аермада виртуаль челпәр һәм динамик контрол

`Vnet` реализациясе көрнелдән килгән IPv6 пакетларын эшкәртә, һәм `CtlSink` аша runtime-да адреслар, маршрутлар өстәп/юклап яки MTU көйли:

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
    // Орнатылганда башлангыч виртуаль IPv6 адрес язу.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Бушартылган ахырында җирендә тапкырландыру билгесен өсти, payload мәгълүматларын күчәр кирәк түгел.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Беренче пакетта бер тапкыр адрес, маршрут өстәп MTU көйли, киләсе тапканнарда система чакыруларын кабатламаз.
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

Тулы эшләүче күрнәк `examples/echo_mock.rs`-та.

### Җирле уңайту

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

`MockTunPair` `itun::mock`-та, crate тамырында реэкспорт ителми; `CtlServer`, `serve_local`, `run_pinned_with_stop` исә `itun` тамырыннан турыдан-туры импорт ителә.

### Берничә виртуаль челпәр бер адаптердә тарату

Башлангыч актив булган `mux` модуле `ClaimTable` аша префикслар кабынуын тикшерә һәм минималь контрол приростын бирә, `MuxRouter` аша агым кэше буенча карарга виртуаль челпәргә тарата:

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
  // Өченче параметр - җайланманың үз MTU-сы: соңгы MTU игълан иткән челпәр чыкканда аны кайтарырга кулланыла.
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

Тулы күрнәк `examples/mux_demo.rs`-та.

## Интерфейслар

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

Берәнче төгәлдә бер сыра һәм бер виртуаль челпәрне хәрәкәтләндерә. Башта `Vnet::spec` пул блоклары тарафыннан йөртелер икәнен тикшерә, аннары челпәрне орната, җибәрү-алу алышып бара, тукталган яки хата булгач `on_detach` үтә. Цикл хатасы беренче урында хәбәр ителә, югында аерма хатасы хәбәр ителә.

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

`queue_cnt` буенча төгәлләргә бәйләп уңа, һәр төгәлгә бер виртуаль челпәр. `Placement` CPU сайлый, башлангыч физик performance төгәлләрен өстенли. Тукталу чыганагы булмаса, җайланма хатасы яки фан-аут эш төгәле беткәндә генә кайта.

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

`run_pinned` белән охшаш, ләкин һәр төгәл бер тукталу future ала; бер генә тәмамланса тукталу тапшырыла һәм `Ok(())` белән тәмамлана. Төгәлләр саны, топология һәм геометрия җайланманы ачудан башлап тикшерелә.

### `CtlServer::new`

Ачылган синхрон җайланма контрол handle-ны буйлап алды. Һәр җайланма төгәлендә бер генә сервис инстанциясе булырга тиеш.

### `CtlServer::handle`

Элекке контрол generation-га күрсәткән `CtlHandle` тудыра. Уңай тәмамлангач handle тәртип биргәндә `Closed` кайтарыла; уңай башланганнан башлап тудырылган handle киләсе уңайны көтә.

### `CtlServer::ctl`

Сервис тоткан синхрон җайланма handle-ны алып, уңайдан башлап көйләү яки уңайдан соң укып алу өчен кулланыла.

### `CtlHandle`

`CtlSink` реализацияләнгән, `'static + Send + Sync + Clone`. `submit` `CtlCmd`-ны калвысыз сырага җибәрә һәм контрол төгәлдә кулланылгач тәмамлана; адреслар, маршрутлар һәм MTU кыскача ысуллары `CtlSink` тарафыннан тәкъдим ителә.

### `stop::ctrl_c`

Беренче Ctrl+C-ны көтә, Unix-та шундый `SIGTERM`-ны көтә. `run_pinned_with_stop` фабрикасы яки `serve_local` stop future буларак кулланыла. Кулланыла алмый торган сигнал backend булмаса мәңге тотыла.

### `open_plat`

Максат платформасы буенча җайланманы ача һәм `(PlatCtl, Vec<PlatQueue>)` кайтарырга. Linux интерфейсны тора; macOS башта сыраны ача, аннары аның исеме аша контрол ягын туплый; Windows Wintun адаптер һәм сессия ача яки тудыра.

### `PlatCtl` / `PlatQueue`

Компиляция вакытында сайланган платформалар контрол handle һәм сыра төрләре: Linux өчен `LinuxTunCtl` / `LinuxTunQueue`, macOS өчен `MacTunCtl` / `MacTunQueue`, Windows өчен `WinTunCtl` / `WinTunQueue`. Икесе дә аермада `TunCtl` һәм `TunQueue<Batch = PktBatch>` реализацияләнгән.

### `Error`

Фасад катлам хатасы: `Tun(TunError)` тапшыру контракты хатасы, `Io(std::io::Error)` runtime яки җайланма операцион системасы хатасы.

### `Result`

`Result<T>` - `std::result::Result<T, Error>` алиасы, `serve_local`, `run_pinned` һәм `run_pinned_with_stop` аны куллана.

## Интехле үзенчәлекләр

- `mux` (башлангыч): `itun_mux`-ны `itun::mux` ите реэкспорт, бер адаптер аша берничә виртуаль челпәр йөртү.
- `mock`: `itun_mock`-ны `itun::mock` ите реэкспорт, привилегиясыз тест җайланмасы тәкъдим итә. `MockTunPair` фәкать биредән импорт ителә ала.
- `hot`: `elev` үзгәртергә реэкспорт; `hotup`-ны `itun::hot` ите, `hotup::abi`-ны `itun::abi` ите реэкспорт, өстәмә хокуклар бирү, системалар сервисы, динамик кытлыклар һәм үрелешчән файлларны җылы яңарту өчен.
- `full`: `mux`, `hot` һәм `mock` бер үк вакытта актив.

## Тизлек бәяләнеше тафсиллары

${ ./bench/detail.md }

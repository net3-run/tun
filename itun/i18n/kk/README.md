# itun

[hio](https://atomgit.com/net3/hio) негізіндегі кросс-платформалық IPv6 виртуалды желілік қарташ фасад кітапханасы.

Бизнес кодынан Linux, macOS және Windows ядро интерфейстерінің айырмашылығын жасырып, ядроға бекітілген қабылдау/жолдау циклін, бір ядролық пакет пулын, жетектеу кезіндегі мекенжай мен маршрутты басқаруды және бір виртуалды желілік қарташ арқылы бірнеше виртуалды желіні қамту қабілетін ұсынады.

Желі, туннель және трансмиссия протоколдарының реализациясын қамту үшін тек бұл crate-ке тәуелді болу жеткілікті; платформалық backend-ті тікелей таңдау қажет емес.

## Өнімділік өлшеуі

${ ./bench.md }

## Модулдар құрылымы

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 құрылғысын басқару, динамикалық мекенжай/маршрут өзгерту, `TunQueue` және `Vnet` асинхрондық шарттары.
- [itun_pkt](https://crates.io/crates/itun_pkt): Нөлді инициализация жасайтын бір ядролық `PktPool` (әмиян 128 байт бастапқы резерв және 32 байт аяқталу резерві), IPv6 талдау сүзгісі, RFC 1071 тексеру қосындысы және GRO/GSO қоздырғышы.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` арқылы әр ядроға тәуелсіз қатарлар, `IFF_VNET_HDR` арқылы TCP/UDP GSO/GRO оффлоадтау, `AF_NETLINK` басқару және `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` қатарында `recvmsg_x` / `sendmsg_x` арқылы пакеттік векторлық қабылдау/жолдау және BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun үлестік жады сақтауы арқылы IOCP күту пакеттеріне қосылу, IP Helper арқылы `DadTransmits = 0` баптау.
- [itun_mock](https://crates.io/crates/itun_mock): Ретсіз, анық екі бағыттағы симуляциялық желілік қарташ.
- [itun_mux](https://crates.io/crates/itun_mux): Префикс қабаттасу тексеру кестесі, минималды басқару инкременті және бір ядролық ағын кэш бөлгіші (әмиян `mux` қасиетімен қосылады).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Кросс-платформалық рет көтеру және жүйелік қызметтер, динамикалық кітапхана мен орындалатын файлдарды ыстық жаңарту бақылауы және ескі нұсқаларды асинхрондық қайта өңдеу (`hot` қасиетімен қосылады).

Платформалық backend компиляция кезіндегі `PlatCtl`, `PlatQueue`, `open_plat` алиастары арқылы таңдалады; пакет жолында да, басқару жолында да `dyn` диспетчеризациясы жоқ.

## hio-мен байланысы

Рантайм, арналар мен сигнал өңдеу [hio](https://atomgit.com/net3/hio)-де біріктірілген; пакет блок бөлу [hio_buf](https://crates.io/crates/hio_buf)-де біріктірілген.

Бұл crate hio-дің `chan` және `signal` қасиеттерін қосады:

- `CtlHandle` `hio::chan` құлыпсыз MPMC арнасын және бір реттік жауап бірлігін қолданып, басқару бұйрығын кез келген ядродан құрылғы ядросына жеткізеді.
- `stop::ctrl_c` `hio::signal` бір реттік тоқтату бақылауын қолданады және процесс сигнал backend-імен бір ғана лұқты бөліседі.

Платформалық backend-тердің әрқайсысы `watch` қасиетін қосады және `hio::watch::wait_raw_fd` арқылы TUN дескрипторы, басқару сокеті немесе Wintun оқиғасы дайын болуын күтеді; бос polling жүргізбейді.

Бизнес коды тек `itun`-ге тәуелді; hio платформалық драйверін тікелей таңдау немесе баптау қажет емес.

## Іске қосу тәсілі

`run_pinned` `&TunCfg` және "индексі бойынша виртуалды желі жасау" замыкалын қабылдайды; `serve_local` ашылған қатарды, басқару жағын, пакет пулын және бір виртуалды желіні қабылдайды.

### `serve_local`

Ағымдағы тред бір қатарды бөлек пайдаланады; қабылдау/жолдау бір циклде кезектеседі. Бұл бір ядролық тасымалдау, тестілеу немесе шақырушы тредті өзі басқаратын сценарийлерге ыңғайлы.

Басқару арнасы бір ядрода параллель түрде икемді; сондықтан жергілікті немесе ядролар арасында жігерілген басқару бұйрықтары басқару ядросын ояната алады — уақытша polling-ге тәуелді емес.

### `run_pinned`

`queue_cnt` бойынша ядроға бекітілген түрде орындалады. Әр ядроның виртуалды желісі замыкаль индексі бойынша жасалады; замыкаль екі рет шақырылады: құрылғыны ашу алдында тек `Vnet::spec` оқылдырып сыялмаған геометрияны бас тарту үшін, содан кейін сол ядрода шынымен істейтін инстанс жасалады. Конструктор эксклюзивті ресурстарды иеві ала алмайды, себебі зерттеу инстансы бірден тасталады.

Қатар саны мен ядро санының сәйкестігі:

- Backend қайтарған қатар саны ядро санына тең болса, әр ядро бір қатарды бөлек пайдаланып құрылғыны тікелей қоздырады.
- Backend тек бір қатарды ашып тұрғанда (`utun`, Wintun), 0-ядро құрылғының иесі болып, ағын хеші бойынша пакеттерді қалған ядроларға таратады.
- Қатар саны ядро санына да, 1-ге де тең болмаса (0, немесе бірден көп, бірақ ядро санына тең емес) backend қолдамайды деп саналады; тікелей қате қайтарылады, қалған қатарларды бірнеше ядроға күш түрде бөлмейді.

Тарату маршрут аясы бір бағытты бес-алкашты хеші; бір байланыстың екі бағыты әртүрлі ядроларға түседі, сондықтан әр ағын жағдайы бағыт бойынша бөлінуі тиіс.

Тарату байланысы арнасы толқанда пакет қарташ жеткізбеу ретінде өңделеді, басқару ядросын тоқымайды. Жоғарғы жауап әр партияда ең көбі шамамен `64 - 64/(ядро саны+1)` орын алады — бұл ядроның өз шығысына орын қалдыру үшін.

Тікелей байланыстың, тарату иесінің және жұмыс ядросының шығыстары пакет қабылдау/төменгімен параллель polling жүргізеді: `poll_tun_tx` ұзақ уақыт `Pending` болғанда да пакет қабылдау және тоқтатуды жауап бере алады; ол cancelable болуы тиіс. `Ok(0)` қайтарылғаннан кейін келесі пакет қабылдау, жауап немесе төменгі оқиғаға дейін polling қайта басталмайды.

### Геометрия тексеруі

Пакет қабылдау буферінің геометриясы `TunCfg` арқылы анықталады; `Vnet::spec` одан аз ғана сұрай алады. Бастапқы резерв, аяқталу резерві немесе MTU баптау мәнін асып түскенде, `run_pinned` құрылғыны ашу алдында осы желіні бас тартатын; оған уәделенгеннен тарырақ блок бермейді.

`serve_local` `TunCfg`-ні алмайды; бұл салыстыруды шақырушы жауаптайды.

### Тоқтату және қателер

Кез келген ядро аяқталғанда (қате немесе stop) қалған ядроларды тоқтуды хабарлайды; тікелей және тарату мінез-құлқы бірдей.

Барлығы аяқталғаннан кейін ең кіші индексі бар сәтсіз ядроның қатесін қайтарады, уақыт жағынан ерте басталғанды еместі; `Closed` тек қосымша — нақты қате болса нақты қате қайтарады.

`run_pinned` өзі тоқтату параметрісіз; stop дереккөзі ешқашан аяқталмайды, сондықтан қатемен ғана бітеді. Таза тоқтату қажет болса `run_pinned_with_stop` қолданылады; аяқталғаннан кейін әр ядро қалыпты `on_detach` орындап `Ok(())` қайтарады.

## Қалыпты тоқтату

`run_pinned_with_stop` тоқтату фабрикасын қабылдайды. Фабрика әр ядро үшін бір рет шақырылады, бірақ **кез келген** future аяқталған сәтте runner тоқтату оқиғасын қалған ядроларға хабарлайды; `Notify::notify_one` сақтау лицензиясы "тағы polling жасалмаған" терезесін қамтамасыз етеді, ал `notify_waiters` күтушілер жоқ кезде оқиғаны жоғалтады.

`itun::stop::ctrl_c` алғашқы Ctrl+C кезінде аяқталады; Unix-те қосымша `SIGTERM`-ге де жауап береді. Ол hio рантайм ішінде алғашқы poll кезінде ғана дайындайды; сигналды дайындай алмайтын backend future-ді мәңгілік кідіріске апарып, құрылғыны іштей қалдырады — тапсырма сигнал инфрақұрылымын тыныш тоқтатуға айналдырмайды.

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
  // Фабрика әр ядро үшін бір рет шақырылады; кез келген future аяқталса барлық ядролар тоқтайды.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Басқару жағы тек басқару хэндлын иеві алатын ядрода ғана болды. Бұл ядро қалған ядролардың `on_detach` аяқталғанша бұйрықтарды өңдейтін; порт жабу күтуі 5 секунд шектен өтпейді, сондықтан әр ядро detach ішінде мекенжай мен маршрутты тазартуы мүмкін. Бірақ шақыру қайтару әр ядро future-і аяқталғанына тәуелді; желі өзі ешқашан қайтпамаған күнде мәжбүрлі cancel жасалмайды.

`serve_local` солай `stop` future-ді де қабылдайды. Толық жергілікті симуляциялық тоқтату мысалы `examples/ctrl_c.rs`-те көрсетілген.

Рендеринг циклінде future күтпей polling жасау керек болса, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) `CtrlC` лұғын қолданыңыз:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio рантайм ішінде Ctrl+C және Unix SIGTERM-ді дайындайды.
  if !sig.watch_shutdown() {
    // Ағымдағы тред hio рантайм ішінде емес; сигнал дайындалмаған.
    return;
  }
  loop {
    // Бір кадр рендерлейді; әр кадрда бір ғана атомды оқу жасалады, future құрылмайды.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` және `hio_ctrl_c` бір ғана сигнал backend-ін бөліседі. `watch` / `watch_shutdown` шақырылмаса, лұқты иеві алу өзі процесс қолданысжанын орнатып жатпайды және глобалды қосымша әсер тудірмейді.

## Динамикалық басқару

Әр кіру нүктесі клондалатын `CtlHandle`-ді виртуалды желіге береді. Төменгігі тапсырмалар құрылғы істеп жатқанда виртуалды IPv6 мекенжайлар мен маршруттарды қосу/жою немесе MTU-ді реттеу мүмкін.

Хэндл бір бұйырықты жігеріп басқару ядросы қолданғанша күтеді: бүкіл процесста құлыпсыз; бұйырық өзіндік қоздырылған, көшірілмеген; қатар тек кеңейткенде ғана бөлінеді.

- Аяқталған орындыған хэндл жасалған кезде бірден `Closed` қайтарады.
- Runner басқару қызметін иеві алмаған кезде жасалған хэндл келесі орындыған дейін күтеді, себебі сол сәтте ғана басқару ядросы бар болып бұйрықтарды өңдейді.
- Басқару қызметі орын аяқталғанда ағымдағы буынды жауып бос жаңа буынды ашады, сондықтан гонка кезінде кеш келген жігеру де `Closed` алады — мәңгі жауап бермеу емес.

## Қолдану үлгісі

### Жеке виртуалды желі және динамикалық басқару

Ядродан келетін IPv6 пакеттерін өңдеу үшін `Vnet`-ті реализациялап, жетектеу кезінде `CtlSink` арқылы мекенжай мен маршрутты қосу/жою немесе MTU-ді реттеу:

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
    // Тірнегенде алғашқы виртуалды IPv6 мекенжайын жазу.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Резервтелген аяқта инкапсуляция белгісін жерінде қосу; пайдалы жүкті көшіру қажет емес.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Алғашқы пакет кезінде мекенжай, маршрут қосып MTU-ді бір рет реттеу; келесі партияларда жүйелік шақыру қайталанбайды.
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

Толық орындалатын мысал `examples/echo_mock.rs`-те.

### Жергілікті орын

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

`MockTunPair` `itun::mock`-та орналасқан; crate түбінде қайта экспортталмаған. `CtlServer`, `serve_local`, `run_pinned_with_stop` тікелей `itun` түбінен импортталады.

### Бір желілік қарташты бірнеше виртуалды желі бөлісуде тарату

Әмиян қосылатын `mux` модулі `ClaimTable` арқылы префикс қабаттасуын тексеріп минималды басқару инкрементін жігереді; `MuxRouter` арқылы ағын кэші бойынша сәйкес виртуалды желіге таратады:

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
  // Үшінші параметр — құрылғының өз MTU-і: соңғы MTU жариялаған желі шыққанда оны қалпына келтіруге қолданылады.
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

Толық мысал `examples/mux_demo.rs`-те.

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

Ағымдағы ядрода бір қатар мен бір виртуалды желіні қоздырады. Алдымен `Vnet::spec` пул блогымен қамтамасыз етілетінін тексереді, содан кейін желіні тіркейді, қабылдау/жолдауды кезектеседі; тоқтаған немесе қате болғанда `on_detach` орындайды. Цикл сәтсіздігі бірінші ретте хабарланады; әйтпесе — ажырату сәтсіздігі хабарланады.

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

`queue_cnt` бойынша ядроға бекітілген түрде орындалады; әр ядроға бір виртуалды желі. `Placement` CPU-ны таңдайды; әмиян арнайы физикалық өнімді ядроларға артықшылық береді. Тоқтату дереккөзі болмаса тек құрылғы қатесінде немесе тарату жұмыс ядросы аяқталғанда ғана қайтарады.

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

`run_pinned`-мен бірдей, бірақ әр ядроға бір тоқтату future беріледі; кез келген аяқталса тоқтату хабарланады және `Ok(())`-мен бітеді. Ядро саны, топология және геометрия құрылғыны ашу алдында тексеріледі.

### `CtlServer::new`

Ашылған синхронды құрылғы басқару хэндлын қаптайды. Әр құрылғы ядросында бір ғана қызмет инстансы болуы тиіс.

### `CtlServer::handle`

Ағымдағы басқару буынына сілтеме жасайтын `CtlHandle` жасайды. Орын аяқталғаннан кейін хэндл бұйырықты жігергенде `Closed` қайтарады; орын басталмас бұрын жасалған хэндл келесі орындыған дейін күтеді.

### `CtlServer::ctl`

Қызмет иеві алатын синхронды құрылғы хэндлын пайдаланады; орын алдындағы баптау немесе орын кейінгі оқу үшін қолданылады.

### `CtlHandle`

`CtlSink`-ті реализациялайды; `'static + Send + Sync + Clone`. `submit` `CtlCmd`-ді құлыпсыз қатарға жігеріп басқару ядросы қолданған соң аяқтайды; мекенжай, маршрут және MTU қысқа жолдары `CtlSink` арқылы беріледі.

### `stop::ctrl_c`

Алғашқы Ctrl+C-ді, Unix-те қосымша `SIGTERM`-ді күтеді. `run_pinned_with_stop` фабрикасы немесе `serve_local` stop future ретінде қолданылады. Сигнал backend-і қолжетімсіз болса мәңгілік кідіріске алады.

### `open_plat`

Мақсатты платформаны бойынша құрылғыны ашып `(PlatCtl, Vec<PlatQueue>)` қайтарады. Linux интерфейсті қосады; macOS алдымен қатарды ашып, содан кейін оның аты арқылы басқару жағын құрайды; Windows Wintun адаптерін және сессияны ашады немесе жасайды.

### `PlatCtl` / `PlatQueue`

Компилляция кезінде таңдалған платформалық басқару хэндлы мен қатар типі: Linux үшін `LinuxTunCtl` / `LinuxTunQueue`, macOS үшін `MacTunCtl` / `MacTunQueue`, Windows үшін `WinTunCtl` / `WinTunQueue`. Екеуі сәйкесінше `TunCtl` және `TunQueue<Batch = PktBatch>`-ті реализациялайды.

### `Error`

Фасад деңгейі қатесі: `Tun(TunError)` — транзит шарты сәтсіздігі; `Io(std::io::Error)` — рантайм немесе құрылғының операциондық жүйе сәтсіздігі.

### `Result`

`Result<T>` — `std::result::Result<T, Error>`-дің алиасы; `serve_local`, `run_pinned` және `run_pinned_with_stop` оны қолданады.

## Қажетті емес қасиеттер

- `mux` (әмиян): `itun_mux`-ті `itun::mux` ретінде қайта экспортау — бір желілік қарташ арқылы бірнеше виртуалды желіні қамту.
- `mock`: `itun_mock`-ті `itun::mock` ретінде қайта экспортау — ретсіз тестілеу құрылғысын ұсыну. `MockTunPair` тек осы жерден импортталады.
- `hot`: `elev`-ді қайта экспортау; `hotup`-ті `itun::hot` ретінде, `hotup::abi`-ні `itun::abi` ретінде қайта экспортау — рет көтеру, жүйелік қызметтер, динамикалық кітапхана мен орындалатын файлдарды ыстық жаңарту үшін.
- `full`: `mux`, `hot` және `mock`-ті бір мезетте қосу.

## Өнімділік өлшеуі толық мәліметі

${ ./bench/detail.md }

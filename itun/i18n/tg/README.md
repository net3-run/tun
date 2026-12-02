# itun

Китобхонаи фасадии NIC-и маҷозии IPv6-и бисёрплатформа, асосёфта бар [hio](https://atomgit.com/net3/hio).

Кодҳои тиҷоратӣ аз фарқиятҳои интерфейси ядро дар Linux, macOS ва Windows дур карда мешаванд; ҳалқаи инҳом ва қабули ба ядрӯ пайвастшуда, ҳавзи пакетҳои ядрӯ-якка, идоракунии суратҳо ва маршрутҳо ҳангоми иҷро, ва қобилияти як NIC-и маҷозӣ бардоштани бисёр шабакаҳои маҷозӣ фароҳам оварда мешавад.

Иҷрои протоколҳои шабакавӣ, туннелӣ ва интиқолӣ танҳо ба ин crate такя мекунад, бе интихоби мустақими поёни платформа.

## Арзёбии самаранокӣ

${ ./bench.md }

## Сохтори модулҳо

- [itun_trait](https://crates.io/crates/itun_trait): идоракунии асбоби IPv6, тағйироти динамикии сурат/маршрут, шартномаҳои асинхронии `TunQueue` ва `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool`-и бе таҳирӣ, ядрӯ-якка (стандарти 128 байт захираи сар ва 32 байт захираи дум), таҳлил ва филтри IPv6, муҳаррики санҷиши дурустии RFC 1071 ва GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): қатори мустақили `IFF_MULTI_QUEUE` барои ҳар ядро, офлоди GSO/GRO-и TCP/UDP бо `IFF_VNET_HDR`, идоракунии `AF_NETLINK` ва `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` бо `recvmsg_x` / `sendmsg_x` барои инҳом-қабули ҷамъбандии векторӣ ва `ioctl` / `PF_ROUTE`-и BSD.
- [itun_win](https://crates.io/crates/itun_win): ҳалқаи хотираи муштараки Wintun пайваст ба IOCP барои интизори пакетҳо, содироти IP Helper бо `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): NIC-и маҷозии детерминистикӣ, дусамтӣ, бемақоми махсус.
- [itun_mux](https://crates.io/crates/itun_mux): ҷадвали санҷиши такрори пешвоб, афзайши ҳадди ақалли идоракунӣ ва тақсимкунандаи кэши омади ядрӯ-якка (стандартан бо хусусияти `mux` фаъол).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): баланд бардоштани мақом ва хизматрасониҳои системавӣ дар бисёрплатформагӣ, назорати навсозии гарми китобхонаҳои динамикии ва файлҳои иҷрошаванда ва барқарорсозии асинхронии нусхаҳои кӯҳна (бо хусусияти `hot` фаъол).

Поёни платформа бо алиасҳои компилитсияи `PlatCtl`, `PlatQueue`, `open_plat` интихоб мешавад; дар роҳи пакет ва роҳи идоракунӣ тақсимоти `dyn` нест.

## Робита бо hio

Иҷро, каналҳо ва коркарди сигналҳо ба [hio](https://atomgit.com/net3/hio) воҳид шудаанд, тақсимоти блокҳои пакет ба [hio_buf](https://crates.io/crates/hio_buf).

Ин crate хусусиятҳои `chan` ва `signal`-и hio-ро мекушояд:

- `CtlHandle` аз канали MPMC-и бе локии `hio::chan` ва яхтҳои ҷавоби якмаротиба истифода мебарад, то фармонҳои идоракунӣ-ро аз ядрои ихтиёрӣ ба ядрои асбоб расонад.
- `stop::ctrl_c` аз мушоҳидаи якмаротибаи бақароркунии `hio::signal` истифода мебарад, бо поёни сигнали раванд ҳамон лак-ро мутакя мебарад.

Ҳар поёни платформа хусусияти `watch`-ро мекушояд, бо `hio::watch::wait_raw_fd` барои интизори омодагии тавсифгари TUN, сокетҳои идоракунӣ ё рӯйдодҳои Wintun, бидуни чархзанидани холӣ.

Кодҳои тиҷоратӣ танҳо ба `itun` такя мекунад, бе интихоби ё созмондиҳии мустақими раҳбарони платформаи hio.

## Роҳи иҷро

`run_pinned` `&TunCfg` ва бастаи "сохтани шабакаи маҷозӣ бо индекс"-ро мегирад; `serve_local` қаторҳои кушодашуда, ҳамвори идоракунӣ, ҳавзи пакетҳо ва як шабакаи маҷозиро мегирад.

### `serve_local`

Нахи ҷорӣ мустақилона як қаторро дорад, инҳом ва қабул дар як давр навбатӣ мешаванд, барои интиқоли ядрӯ-якка, санҷиш ё ҳолатҳое ки даъокуни нахҳоро худаш идора мекунад, мувофиқ аст.

Қанали идоракунӣ дар ҳамон ядро ҳамзамон ҳаракат мекунад, бинобар ин фармонҳои идоракунӣ-и дар маҳал ё байни ядро фиристодашуда ядрои идоракунӣ-ро эҳёт мекунанд, бидуни вобастагӣ ба опроси муайян-вақтӣ.

### `run_pinned`

Бо `queue_cnt` ба ядро пайваст иҷро мешавад. Шабакаи маҷозии ҳар ядро бо баста бо индекс сохта мешавад; баста ду маротиба даъо мешавад: пеш аз кушодани асбоб танҳо `Vnet::spec`-ро мехонад то геометрияҳои ғайриҷойгиршавандаро рад кунад, сипас дар ҳамон ядро намунаи ҳақиқии иҷрӣро месозад. Сохтанакунанда наметавонад захираҳои ихтиёрӣ-ро ишғол кунад, зеро намунаи санҷишӣ фавран партофта мешавад.

Муносибати шумораи қаторҳо ва шумораи ядроҳо:

- Агар шумораи қаторҳои баргашташуда аз поён ба шумораи ядроҳо баробар бошад, ҳар ядро мустақилона як қаторро дорад, асбобро мустақиман ҳаракат медиҳад.
- Агар поён танҳо як қаторро нишон диҳад (`utun`, Wintun), ядрои 0 асбобро дорад ва бо хэши омад пакетҳоро ба ядроҳои дигар паҳн мекунад.
- Агар шумораи қаторҳо на шумораи ядроҳо бошад ва на 1 (0, ё зиёда аз яке ва баробар ба шумораи ядроҳо набошад), ҳамчун нодастидашуда аз тарафи поён қабул мешавад, хато мекунад, на ин ки қаторҳои боқимондаро ба ядроҳои бисёр тақсим кунад.

Калити роҳнамоии паҳншавӣ хэши яксамтии панҷгона аст; ду самти як пайваст ба ядроҳои мухталиф мераванд, бинобар ин ҳолати ҳар омад бояд бо мусоиди самт ҷудо шавад.

Ҳангоми пуршудани қанали роҳи паҳншавӣ, ҳамчун партофтани пакети NIC кор карда мешавад, ядрои идоракунӣ боздошта намешавад. Ҷавобҳои болоии ҳар баста ҳадди аксар тақрибан `64 - 64/(шумораи ядроҳо+1)`-ро ишғол мекунанд, барои баромади худии ин ядро ҷойгоҳ гузошта мешавад.

Баромадҳои пайвасти мустақим, паҳншавии owner ва ядроҳои корӣ ҳама бо қабул/поёнӣ опроси ҳамзамон доранд: ҳатто агар `poll_tun_tx` барои муддати тӯлонӣ `Pending` бошад, қабул ва ҷавоб ба бақароркунӣ давом мекунад; он бояд бекоркунадани бошад. Пас аз баргашти `Ok(0)`, опроси дубора то қабули навбат, ҷавоб ё рӯйдоди поёнӣ интизор мешавад.

### Санҷиши геометрия

Геометрияи буфери қабули пакетҳо бо `TunCfg` муайян карда мешавад, `Vnet::spec` танҳо камтар талаб кардан мумкин аст. Агар захираи сар, захираи дум ё MTU аз қиммати таъиншуда зиёд бошад, `run_pinned` пеш аз кушодани асбоб он шабакаро рад мекунад, на ин ки блокҳои тангтар аз ваъдаро ба он диҳад.

`serve_local` `TunCfg`-ро дастрас намерасонад, ин муқоисаро даъокуни баъд мекунад.

### Бақароркунӣ ва хатоҳо

Анҷоми ягон ядро (хато ё stop) боздоштро ба ядроҳои боқимонда паҳн мекунад, рафтори пайвасти мустақим ва паҳншавӣ якхела аст.

Пас аз анҷоми ҳама, хатои ядрои нокомшуда бо индекси хурдтарин баргашта мешавад, на аввалтарин аз ҷиҳати вақт; `Closed` танҳо ҳамчун ҷойгузин, ҳангоми вуҷуди хатои воқеӣ хатои воқеӣ баргашта мешавад.

`run_pinned` худ сармояи бақароркунӣ надорад, сарчашмаи stop ҳаргарда анҷом намехурад, бинобар ин танҳо бо хато анҷом меёбад. Барои бақароркунии тоза `run_pinned_with_stop` истифода шавед, пас анҷом ҳар ядро аз `on_detach`-и муқаррарӣ гузашта `Ok(())` бармегардонад.

## Бақароркунии неъматнок

`run_pinned_with_stop` фабрикаи бақароркунӣ-ро мегирад. Фабрика ҳар ядро як маротиба даъо мешавад, вале то даме ки **ягон** future анҷом ёбад, runner рӯйдоди боздоштро ба ядроҳои боқимонда паҳн мекунад; иҷозати захиташудаи `Notify::notify_one` барои фарогирии оинаи "ҳоло ба опрос нарасида" кофист, дар ҳоле `notify_waiters` ҳангоми набудани интизоранда рӯйдодҳоро партофта мекунад.

`itun::stop::ctrl_c` дар маротибаи аввали Ctrl+C анҷом меёбад, дар Unix Ҳамзамон ба `SIGTERM` ҷавоб медиҳад. Он бояд дар дохили runtime-и hio аввалин маротиба опрос шавад то озод карда шавад; поёнҳое ки сигналҳоро озод карда наметавонанд future-ро барои ҳамеша мутаваққиф мегузоранд, бинобар ин асбоб фаъол мемонад, на ин ки таъминоти сигнали нодорударо ба бақароркунии хомӯш табдил диҳад.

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
  // Фабрика ҳар ядро як маротиба даъо мешавад; ягон future анҷом ёфтан ҳама ядроҳоро менагардонад.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Ҳамвори идоракунӣ танҳо дар ядрои соҳиби дастгири идоракунӣ вуҷуд дорад. Ин ядро фармонҳоро кор мекунад, то охири `on_detach`-и ядроҳои боқимонда; интизори пӯшидани порт ҳадди 5 сония дорад, бинобар ин ҳар ядро метавонад дар detach суратҳо ва маршрутҳоро тоза кунад. Вале баргашти даъо ҳанӯз ҳам ба анҷоми future-и ҳар ядро вобаста аст, шабакае ки ҳаргарда барнамегардад қатъ карда намешавад.

`serve_local` Ҳамчунин future-и `stop`-ро мепазирад. Намунаи пурраи бақароркунии маҷозии маҳалӣ дар `examples/ctrl_c.rs` аст.

Ҳангоми лозими опрос дар сикли таҷсис бидуни интизори future, аз лак-и `CtrlC`-и [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) истифода баред:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Ctrl+C ва Unix SIGTERM-ро дар дохили runtime-и hio озод кардан.
  if !sig.watch_shutdown() {
    // Нахи ҷорӣ дар дохили runtime-и hio нест, сигнал озод нашудааст.
    return;
  }
  loop {
    // Як рамз таҷсис кардан; ҳар рамз танҳо як хондани атомӣ, future сохта намешавад.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ва `hio_ctrl_c` ҳамон поёни сигналро мутакя мекунанд. То даме ки `watch` / `watch_shutdown` даъо нашуда бошад, соҳиб будани лак худ коркардандаи равандро на насб мекунад ва оқибатҳои ҷаҳонии иловагиро ба вуҷуд намеорад.

## Идоракунии динамикии

Ҳар роҳи воридот `CtlHandle`-и нусхабардорӣ-ро ба шабакаи маҷозӣ медиҳад. Вазифаҳои поёнӣ метавонанд ҳангоми фаъолияти асбоб суратҳои IPv6-и маҷозӣ ва маршрутҳоро илова ва нест кунанд, ё MTU-ро танзим кунанд.

Дастгир як фармонро мефиристад ва интизори татбиқи ядрои идоракунӣ аст: тамоми раванд бе локи, фармон худ ҳаракат мекунад на нушта, қаторҳо танҳо ҳангоми васеъшавӣ ҷудо мешаванд.

- Дастгири барои иҷрои ҳаргарда анҷомёфта фавран `Closed` бармегардонад.
- Дастгири пеш аз доир будани runner барои хизматрасонии идоракунӣ сохташуда интизори иҷрои навбат аст, зеро он лаҳза астуки ядрои идоракунӣ вуҷуд дорад ва фармонҳоро кор мекунад.
- Хизматрасонии идоракунӣ дар охири иҷро насли ҷориро пӯшида насли нави холӣ-ро кушояд, бинобар ин фиристодани деррасида дар рақобат Ҳам `Closed` мегирад, на ин ки ҳаргарда ҷавоб надиҳад.

## Намунаи истифода

### Шабакаи маҷозии таъиншуда ва идоракунии динамикии

`Vnet`-ро барои кор кардани пакетҳои IPv6-и аз ядро омада иҷро кунед, ва бо `CtlSink` ҳангоми иҷро суратҳо, маршрутҳоро илова/нест кунед ё MTU-ро танзим кунед:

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
    // Ҳангоми бастан сурати ибтидоии IPv6-и маҷозӣ-ро нависед.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Нишонаи инкапселро дар захираи дум дар ҷой илова кунед, бидуни ҳаракати додаҳо.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Дар пакети аввал якмаротиба суратҳо, маршрутҳоро илова ва MTU-ро танзим кунед, бастаҳои оянда дубора даъои системавӣ нахоҳанд кард.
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

Намунаи пурраи иҷрошаванда дар `examples/echo_mock.rs` аст.

### Иҷро дар маҳал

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

`MockTunPair` дар `itun::mock` ҷойгир аст, аз решаи crate боизород намешавад; `CtlServer`, `serve_local`, `run_pinned_with_stop` мустақиман аз решаи `itun` ворид мешаванд.

### Шабакаҳои маҷозии бисёр NIC-и якро мутакя

Модули `mux`-и стандартан фаъол `ClaimTable`-ро барои санҷиши такрори пешвоб ва пардохти афзайши ҳадди ақалли идоракунӣ истифода мебарад, бо `MuxRouter` бо кэши омад ба шабакаи маҷозии мувофиқ тақсим мекунад:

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
  // Сурати сеюм MTU-и худии асбоб аст: ҳангоми хориҷ шудани охирин шабакае ки MTU-ро эълон кардааст, бо он барқарор карда мешавад.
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

Намунаи пурра дар `examples/mux_demo.rs` аст.

## API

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

Дар ядрои ҷорӣ як қатор ва як шабакаи маҷозиро ҳаракат медиҳад. Аввал санҷиши `Vnet::spec`-ро барои он ки блокҳои ҳавз пӯшад, сипас шабакаро мебандад, инҳом-қабулро навбатӣ мекунад, пас аз бақароркунӣ ё хато `on_detach`-ро иҷро мекунад. Нокомии сикл аввал рапортида мешавад, агар не, нокомии хориҷ.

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

Бо `queue_cnt` ба ядро пайваст иҷро мешавад, ҳар ядро як шабакаи маҷозӣ. `Placement` CPU-ро интихоб мекунад, стандартан ядроҳои физикии баландбадоштиро афзун мекунӣ. Бидуни сарчашмаи бақароркунӣ танҳо дар нокомии асбоб ё анҷоми ядрои кории паҳншавӣ бармегардад.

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

Бо `run_pinned` якхела, вале ҳар ядро як future-и бақароркунӣ мегирад; ягон анҷом ёфтани боздоштро паҳн мекунад, бо `Ok(())` анҷом меёбад. Шумораи ядроҳо, топология ва геометрия ҳама пеш аз кушодани асбоб санҷида мешаванд.

### `CtlServer::new`

Дастгири синхрони идоракунии асбоби кушодашударо пӯшонӣ. Ҳар ядрои асбоб бояд танҳо як намунаи хизматрасонӣ дошта бошад.

### `CtlServer::handle`

`CtlHandle`-ро барои насли ҷории идоракунӣ месозад. Пас аз анҷоми иҷро ин дастгир фармон фиристодан `Closed` бармегардонад; дастгири пеш аз оғози иҷро сохташуда интизори иҷрои навбат аст.

### `CtlServer::ctl`

Дастгири синхрони асбоберо ки хизматрасонӣ дорад, истифода мебарад, барои созмондиҳии пеш аз иҷро ё хондани пас аз иҷро мумкин аст.

### `CtlHandle`

`CtlSink`-ро иҷро мекунад, `'static + Send + Sync + Clone`. `submit` `CtlCmd`-ро ба қатори бе локи мегиризад ва пас аз татбиқи ядрои идоракунӣ анҷом меёбад; усулҳои суръат барои суратҳо, маршрутҳо ва MTU аз `CtlSink` пешниҳод мешаванд.

### `stop::ctrl_c`

Интизори аввалин Ctrl+C, дар Unix Ҳамзамон `SIGTERM`. Ҳамчун фабрикаи `run_pinned_with_stop` ё future-и stop барои `serve_local` истифода мешавад. Бидуни поёни сигнали дастрас барои ҳамеша мутаваққиф.

### `open_plat`

Асбобро барои платформаи мақсад кушода `(PlatCtl, Vec<PlatQueue>)` бармегардонад. Linux интерфейсро баланд мебардорад; macOS аввал қаторро мекушояд сипас бо номи он ҳамвори идоракунӣ месозад; Windows адаптер ва сессияи Wintun-ро мекушояд ё месозад.

### `PlatCtl` / `PlatQueue`

Навъҳои дастгири идоракунӣ ва қатори платформаи ҳангоми компилитсия таъиншуда: Linux `LinuxTunCtl` / `LinuxTunQueue`, macOS `MacTunCtl` / `MacTunQueue`, Windows `WinTunCtl` / `WinTunQueue`. Дувумҳо мутаносибан `TunCtl` ва `TunQueue<Batch = PktBatch>`-ро иҷро мекунанд.

### `Error`

Хатоҳои қабати фасад: `Tun(TunError)` нокомии шартномаро пеш мебарад, `Io(std::io::Error)` нокомии runtime ё асбобро аз OS пеш мебарад.

### `Result`

`Result<T>` алиаси `std::result::Result<T, Error>` аст, `serve_local`, `run_pinned` ва `run_pinned_with_stop` аз он истифода мебаранд.

## Хусусиятҳои ихтиёрӣ

- `mux` (стандартан): `itun_mux`-ро ҳамчун `itun::mux` боизород, як NIC барои бисёр шабакаҳои маҷозӣ.
- `mock`: `itun_mock`-ро ҳамчун `itun::mock` боизород, асбоби санҷиши бемақоми махсус. `MockTunPair` танҳо аз ин ҷо ворид мешавад.
- `hot`: `elev`-ро бетағйирот боизород; `hotup`-ро ҳамчун `itun::hot`, `hotup::abi`-ро ҳамчун `itun::abi` боизород, барои баланд бардоштани мақом, хизматрасониҳои системавӣ, китобхонаҳои динамикии ва файлҳои иҷрошаванда навсозии гарм.
- `full`: ҳамзамон `mux`, `hot` ва `mock`-ро мекушояд.

## Тафсилоти арзёбии самаранокӣ

${ ./bench/detail.md }

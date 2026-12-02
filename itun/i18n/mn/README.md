# itun

[hio](https://atomgit.com/net3/hio) дээр суурилсан кросс-платформ IPv6 виртуал сүлжээний картны фасаад сан.

Бизнес кодны хувьд Linux, macOS болон Windows-ийн kernel интерфейс ялгааг нууцалж, core-д бондлагдсан илгээх-авах циклийг, нэг core багийн пулыг, runtime дээрх хаяг болон зам удирдлага, мөн нэг виртуал сүлжээний карт дээр олон виртуал сүлжээ дутуулах чадварыг санал болгодог.

Сүлжээ, туннель болон шилжүүлэн протоколын гүйцэтгэлд зөвхөн энэ crate-д хамаарна, платформын backend-ийг шууд сонгох шаардлагагүй.

## Үр ашгийн үнэлгээ

${ ./bench.md }

## Модулийн бүтэц

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 төхөөрөмжийн удирдлага, динамик хаяг/зам өөрчлөлт, `TunQueue` ба `Vnet` async гэрээ.
- [itun_pkt](https://crates.io/crates/itun_pkt): Тэгтэй цэвэрлэсэн нэг core `PktPool` (дефолтоор 128 бийтний толгой цэвэрлэлт ба 32 бийтний сүүлийн цэвэрлэлт), IPv6 задалбалт хураан авалт, RFC 1071 шалгалтын нийлбэр ба GRO/GSO хөдөлгүүр.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` core бүрт тусдаа queue, `IFF_VNET_HDR` TCP/UDP GSO/GRO оффлоад, `AF_NETLINK` удирдлага ба `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun`-ийг `recvmsg_x` / `sendmsg_x` batched векторлосон илгээх-авах болон BSD `ioctl` / `PF_ROUTE`-той хослуулсан.
- [itun_win](https://crates.io/crates/itun_win): Wintun shared memory ring-ийг IOCP хүлээлтэй холбож багийг хүлээх, IP Helper-ээр `DadTransmits = 0` тохиргох.
- [itun_mock](https://crates.io/crates/itun_mock): Привилегитэй биш тодорхой чиглэлтэй хоёр чиглэлт mock NIC.
- [itun_mux](https://crates.io/crates/itun_mux): Prefix давхцлын шалгалтын хүснэгт, хамгийн бага удирдлагын хувьсаг болон нэг core урсгалын cache dispatcher (дефолтоор `mux` feature-тэй нээгдэнэ).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Кросс-платформ привилеги өргөх болон системийн ажиллагаа, динамик library ба хэрэглэгдэх файлын дуслэх ажиллагааны хяналт, хуучин хувилбарын async цэвэрлэлт (`hot` feature-тэй нээгдэнэ).

Платформын backend нь compile-time alias-ээр `PlatCtl`, `PlatQueue`, `open_plat`-ээр сонгогддог; багийн зам болон удирдлагын зам хоёу нь `dyn` dispatch-тэй биш.

## hio-той холбоо

Runtime, channel болон signal боловсруулалт [hio](https://atomgit.com/net3/hio)-д нэгтгэгдсэн, багийн блок хуваарилалт [hio_buf](https://crates.io/crates/hio_buf)-д нэгтгэгдсэн.

Энэ crate hio-ны `chan` болон `signal` feature-ийг нээдэг:

- `CtlHandle` нь `hio::chan`-ийн гүүрлэгчгүй MPMC channel болон нэг удаагийн хариултын нэгжийг ашиглаж, удирдлагын тушаалыг ямар ч core-оос төхөөрөмжийн core-д шилжүүлдэг.
- `stop::ctrl_c` нь `hio::signal`-ийн нэг удаагийн зогсолтын ажиглалтыг ашиглаж, процессын signal backend-тэй нэг л latch-ийг хуваасан.

Платформын backend нар тус бүр `watch` feature-ийг нээж, `hio::watch::wait_raw_fd`-ээр TUN descriptor, удирдлагын socket эсвэл Wintun event-ын бэлэн байдлыг хүлээж, хоосон poll хийхгүй.

Бизнес код нь зөвхөн `itun`-д хамаарна, hio-ны платформын драйв-ийг шууд сонгох эсвэл тохиргох шаардлагагүй.

## Гүйлгэх арга

`run_pinned` нь `&TunCfg` болон "индексээр виртуал сүлжээ бүтээх" closure-г хүлээн зэргээдэг; `serve_local` нь нээсэн queue, удирдлагын хэсэг, багийн пул болон нэг виртуал сүлжээг хүлээн зэргээдэг.

### `serve_local`

Одоогийн thread нь нэг queue-г тусгай болгож, илгээх-авах нэг cycle-д дараалан хийгдэхээр, нэг core forwarding, тест эсвэл дуудагч өөрөө thread удирдах тохиолдолд тохиромжтой.

Удирдлагын channel нь нэг core дээр параллель драйвлагддаг тул локал эсвэл core хооронд илгээсэн удирдлагын тушаал удирдлагын core-ийг идэвхжүүлж, тогтмол poll-д үл хамаарна.

### `run_pinned`

`queue_cnt`-ээр core-д бондлалттай гүйцэтгэнэ. Core бүрийн виртуал сүлжээг closure-оор индексээр бүтээх; closure хоёр удаа дуудагдана: төхөөрөмжийг нээхээс өмнө зөвхөн `Vnet::spec`-ийг уншиж дутуулах геометр үл тохирогчийг хариулах, дараа нь тухайн core дээр ажиллуулах бодит instances бүтээх. Constructor өөрөө resource-ийг эзлэхгүй, учир нь probe instances нь шууд хаягдана.

Queue тоо болон core тооны харьцаа:

- Backend-ийн буцааж өгсөн queue тоо core тоотой тэнцвэл, core бүр нэг queue-г тусгай болгож төхөөрөмжийг шууд драйвлана.
- Backend зөвхөн нэг queue-ийг илүүдэлдэг үед (`utun`, Wintun), 0-р core төхөөрөмжийг барьж, stream-ийн hash-ээр багуудыг бусад core-үүд рүү хуваана.
- Queue тоо core тоо мөн 1 биш (0, эсвэл нэгээс их боловч core тоотой тэнцэхгүй) байвал backend дутуулахгүй гэж үзээд шууд алдаа буцаана, үлдсэн queue-ийг олон core-д хүчээр хуваахгүй.

Хуваагуурын router key нь нэг чиглэлийн 5-tuple hash байхаар, нэг чиглэлийн хоёр урсгал өөр өөр core-д орох тул урсгалын төлөвийг чиглэлээр салгаж байх ёстой.

Хуваагуурын channel дүүртэй үед картны баг хаях гэж үзэн, удирдлагын core-ийг хаажгүй. Шугам хариу нэг batch-д ихдээ ойролцоогоор `64 - 64/(core тоо+1)` хэтрэн эзэлж, өөрийн core-ийн гаргахаар зай зарцуулна.

Шууд холболт, хуваагуурын owner болон ажиллагааны core-ийн гаргаагч илгээх/авах/доод урсгалтай параллель poll хийнэ: `poll_tun_tx` удахгүй `Pending` болсон ч баг авч зогсолтод хариулна; энэ cancelable байх ёстой. `Ok(0)` буцаж өгөөд дараагийн баг авах, хариу эсвэл доод урсгалын үйл явдалд дараа нь poll хийнэ.

### Геометрийн шалгалт

Баг авах buffer-ийн геометр нь `TunCfg`-ээр тодорхойлогдож, `Vnet::spec` нь зөвхөн илүү багасгана. Толгой цэвэрлэлт, сүүлийн цэвэрлэлт эсвэл MTU тохиргоогоор илүү хэтэрсэн үед `run_pinned` төхөөрөмжийг нээхээс өмнө тухайн сүлжээг хариулна, илүү нарийн блок өгөхгүй.

`serve_local` нь `TunCfg`-ийг авах боломжгүй, энэ харьцуулалт дуудагчийн хариуцлага.

### Зогсолт ба алдаа

Ямар ч core дууссан (алдаа эсвэл stop) үед бусад core-үүдэд зогсолтыг зарлана, шууд холболт болон хуваагуурын явц ижил.

Бүгд дуусахад индекс хамгийн бага алдаатай core-ийн алдааг буцаана, хугацаагаар анхны биш; `Closed` зөвхөн дутуулаа болгон, бодит алдаа байвал бодит алдааг буцаана.

`run_pinned` өөрөө зогсолтын параметр барьдаггүй, stop source бүр дуусалгүй тул зөвхөн алдаагаар дуусна. Цэвэр зогсолт хэрэгтэй үед `run_pinned_with_stop`-ийг ашигла, дуусахад бүх core нар ерөнхий `on_detach`-ийг гүйцэтгэж `Ok(())` буцаана.

## Инчлэх зогсолт

`run_pinned_with_stop` нь зогсолтын factory-г хүлээн зэргээдэг. Factory нь core бүр нэг удаа дуудагдана, гэхдээ **ямар ч** future дууссан үед runner зогсолтын зарлигийг бусад core-үүдэд таргана; `Notify::notify_one`-ийн хадгалах зөвшөөрөл "poll хийгээгүй" цонхыг бүрэн бүтээж, `notify_waiters`-ийн хүлээгчгүй үед зарлигийг алдана.

`itun::stop::ctrl_c` нь эхний Ctrl+C-д дуусаж, Unix дээр `SIGTERM`-ийг мөн хариулна. Энэ нь hio runtime дотор эхний poll хийхэд чандалгдана; signal-ийг чандалгаж чаддаггүй backend future-ийг тогтмол зангалаж, төхөөрөмжийг ажиллуулахээр, алдаагүй signal асуудлыг нухацтай зогсолт болгохгүй.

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
  // Factory нь core бүр нэг удаа дуудагдана; ямар ч future дуусвал бүх core-үүд зогсоно.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Удирдлагын хэсэг нь зөвхөн удирдлагын handle барьж буй core-д оршино. Тухайн core бусад core-үүдийн `on_detach` дуусах хүртлэх тушаалыг боловсруулна; хүлээх портын хаялт 5 секунд хязгаартай тул бүх core-үүд detach-д хаяг болон замыг цэвэрлэх боломжтой. Гэхдээ дуудлага буцаах нь бүх core-ийн future дуусахаас хамаарна, сүлжээ өөрөө бүр буцаж утга өгөөгүйгээр хүчээр таслахгүй.

`serve_local` мөн `stop` future хүлээн зэрэгцэнэ. Бүрэн локал mock зогсолтын жишээ `examples/ctrl_c.rs`-д байна.

Рендер цикл дотор poll хийж future-ийг хүлээхгүйгээр хэрэгтэй үед [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)-ийн `CtrlC` latch-ийг ашигла:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio runtime дотор Ctrl+C ба Unix SIGTERM-ийг чандална.
  if !sig.watch_shutdown() {
    // Одоогийн thread hio runtime дотор биш, signal чандалгаагүй.
    return;
  }
  loop {
    // Нэг frame render; frame бүр зөвхөн нэг удаа атом унших, future бүтээхгүй.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ба `hio_ctrl_c` нь нэг л signal backend-ийг хуваасан. `watch` / `watch_shutdown` дуудлага хийхгүйгээр latch барьсан нь процессын хөрөнгө өргөхгүй, глобал өөрчлөлт үүсгэхгүй.

## Динамик удирдлага

Бүх орлох цэг дор зүүгдэж болгох `CtlHandle`-ийг виртуал сүлжээд өгнө. Доод урсгалын ажлууд төхөөрөмж ажиллаж байх үед виртуал IPv6 хаяг болон замыг нэмэх/устгах эсвэл MTU засварлах чадвартай.

Handle нэг тушаал илгээж удирдлагын core-д хэрэгжихийг хүлээнэ: бүрэн гүүрлэгчгүй, тушаал өөрөө хамт шилжих бус өгч, queue зөвхөн өргөтгөл үед хуваагдана.

- Дууссан ажиллагааны хувьд бүтээсэн handle шууд `Closed` буцаана.
- Runner удирдлагын ажиллагаа барьсан үеийн өмнө бүтээсэн handle дараагийн ажиллагаа хүлээнэ, учир нь тухайн үед удирдлагын core оршиж тушаал боловсруулна.
- Удирдлагын ажиллагаа ажиллагаа дууссан үед одоогийн үеийг хаяж хоосон шинэ үе нээнэ, тул race-д удах хөрөнгө мөн `Closed` буцаана, мөнх хүлээхгүй.

## Ашиглалтын тайлбар

### Тусгай виртуал сүлжээ ба динамик удирдлага

`Vnet`-ийг гүйцэтгэн kernel-оос ирж буй IPv6 багуудыг боловсруулж, `CtlSink`-ээр runtime дээр хаяг, замыг нэмэх/устгах эсвэл MTU засах:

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
    // Хавсаргах үед эхний виртуал IPv6 хаяг бичнэ.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Цэвэрлэсэн сүүлд ин-плейс капсулчлалын тэмдэг нэмж, ачаа болон дата зөөх шаардлагагүй.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Эхний баг үед нэг удаа хаяг, замыг нэмж MTU засах, дараагийн batch-үүд системийн дуудлага дахин хийхгүй.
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

Бүрэн ажиллах жишээ `examples/echo_mock.rs`-д байна.

### Локал гүйлгэлт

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

`MockTunPair` нь `itun::mock` дотор байдаг, crate-ийн үндсэнд хайрцлагдаагүй; `CtlServer`, `serve_local`, `run_pinned_with_stop` нь `itun`-ийн үндснээс шууд импортогдана.

### Олон виртуал сүлжээ нэг картны хуваагуур

Дефолтоор нээсэн `mux` модуль нь `ClaimTable`-ээр prefix давхцлыг шалгаж хамгийн бага удирдлагын хувьсагыг илгээж, `MuxRouter`-ээр stream cache-ээр харгалзах виртуал сүлжээнд хуваана:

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
  // Гурав дахь параметр нь төхөөрөмжийн өөрийн MTU: сүүлийн MTU мэдэгдсэн сүлжээ явахад түүгээр сэргээх.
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

Бүрэн жишээ `examples/mux_demo.rs`-д байна.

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

Одоогийн core-оор нэг queue болон нэг виртуал сүлжээ драйвлах. Эхлээд `Vnet::spec` пулны блок ч дутуулахыг шалгаж, дараа нь сүлжээг хавсран, илгээх-авах дараалан, зогсолт эсвэл алдаа дараа `on_detach` гүйцэтгэнэ. Цикл алдааг анхны хэрэгжүүлнэ, эсвэл хайрцлалтын алдааг тайлбарлана.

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

`queue_cnt`-ээр core-д бондлалттай гүйцэтгэнэ, core бүрт нэг виртуал сүлжээ. `Placement` нь CPU-г сонгох, дефолтоор физик performance core-ийг ухаж явуулна. Зогсолтын source байхгүй үед зөвхөн төхөөрөмжийн алдаа эсвэл хуваагуурын ажиллагааны core дуусахад буцаана.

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

`run_pinned`-тэй ижил, гэхдээ core бүр нэг зогсолтын future авна; аль нэг дуусвал зогсолтыг таргана, `Ok(())`-ээр дуусна. Core тоо, топологи болон геометр нь төхөөрөмжийг нээхээс өмнө шалгагдана.

### `CtlServer::new`

Нээсэн синхрон төхөөрөмжийн удирдлагын handle-ийг хайрцална. Төхөөрөмжийн core бүрт зөвхөн нэг ажиллагааны instances байх ёстой.

### `CtlServer::handle`

Одоогийн удирдлагын үе рүү заадаг `CtlHandle` бүтээх. Ажиллагаа дууссан дараа тухайн handle илгээсэн тушаал `Closed` буцаана; ажиллагаа эхлэхээс өмнө бүтээсэн handle дараагийн ажиллагаа хүлээнэ.

### `CtlServer::ctl`

Ажиллагаа барьдаг синхрон төхөөрөмжийн handle-ийг зээлж, ажиллагаа өмнө тохиргох эсвэл дараа хаях уншихад ашиглах боломжтой.

### `CtlHandle`

`CtlSink`-ийг гүйцэтгэх, `'static + Send + Sync + Clone`. `submit` нь `CtlCmd`-ийг гүүрлэгчгүй queue-д оруулж удирдлагын core дээр хэрэгжихэд дуусна; хаяг, зам болон MTU-ны дутуулах аргыг `CtlSink`-ээр өгнө.

### `stop::ctrl_c`

Эхний Ctrl+C-ийг хүлээнэ, Unix дээр `SIGTERM`-ийг мөн хүлээнэ. `run_pinned_with_stop`-ийн factory эсвэл `serve_local`-ийн stop future болгон ашиглах. Хэрэглэх боломжгүй signal backend байвал тогтмол зангалах.

### `open_plat`

Зорилтот платформ дээр төхөөрөмжийг нээж `(PlatCtl, Vec<PlatQueue>)` буцаана. Linux нь интерфейсийг сэргээнэ; macOS нь эхлээд queue нээж түүний нэрээр удирдлагын хэсгийг байгуулна; Windows нь Wintun adapter болон session-ийг нээж/бүтээх.

### `PlatCtl` / `PlatQueue`

Compile-time дээр сонгогдсон платформын удирдлагын handle ба queue төрөл: Linux нь `LinuxTunCtl` / `LinuxTunQueue`, macOS нь `MacTunCtl` / `MacTunQueue`, Windows нь `WinTunCtl` / `WinTunQueue`. Хоёр нь тус тус `TunCtl` ба `TunQueue<Batch = PktBatch>`-ийг гүйцэтгэнэ.

### `Error`

Фасаад шатай алдаа: `Tun(TunError)` нь гэрээний алдааг хулгайлна, `Io(std::io::Error)` нь runtime эсвэл төхөөрөмжийн OS алдааг хулгайлна.

### `Result`

`Result<T>` нь `std::result::Result<T, Error>`-ийн alias, `serve_local`, `run_pinned` болон `run_pinned_with_stop`-д хэрэглэгдэнэ.

## Сонголтын feature

- `mux` (дефолт): `itun_mux`-ийг `itun::mux`-д хайрцлаж, нэг карт дээр олон виртуал сүлжээ дутуулах.
- `mock`: `itun_mock`-ийг `itun::mock`-д хайрцлаж, привилегитэй биш тестийн төхөөрөмж санал болгоно. `MockTunPair`-ийг зөвхөн эндээс импортогдоно.
- `hot`: `elev`-ийг ямар ч өөрчлөлтгүй хайрцлаж; `hotup`-ийг `itun::hot`-д, `hotup::abi`-ийг `itun::abi`-д хайрцлаж, привилеги өргөх, системийн ажиллагаа, динамик library ба хэрэглэгдэх файлын дуслэх ажиллагаа.
- `full`: `mux`, `hot` болон `mock`-ийг зэрэг нээнэ.

## Үр ашгийн үнэлгээний дэлгэрэнгүй

${ ./bench/detail.md }

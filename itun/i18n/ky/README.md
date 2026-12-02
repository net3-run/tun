# itun

[hio](https://atomgit.com/net3/hio) негизиндеги платформалар аралык IPv6 виртуалдуу сеттик карта фасад китепканасы.

Иштөө кодунан Linux, macOS жана Windows ядролук интерфейс айырмаларын жашырып, ядрого башталган жөнөтүү/алып келүү циклин, бир ядролук пакет пулун, иштөө убактысындагы дарек жана маршрут башкаруусун, ошондой эле бир виртуалдуу сеттик карта бир нече виртуалдуу тармакты иштетүү мүмкүнчүлүгүн сунуштайт.

Тармак, туннель жана трансмиссия протоколдорун иштетүү үчүн болгону ушул crate'ка көз каранды болсо жетиштүү, платформа арткысын түздөн-түз тандоо талап кылынбайт.

## Иш берилүүнү баалоо

${ ./bench.md }

## Модулдук түзүлүш

- [itun_trait](https://crates.io/crates/itun_trait)：IPv6 түзгүч башкаруусу, динамикалык дарек/маршрут өзгөртүүлөрү, `TunQueue` жана `Vnet` асинхрондук шарттары.
- [itun_pkt](https://crates.io/crates/itun_pkt)：Нолго тегиздөөчү бир ядролук `PktPool` (болжол менен 128 байт баш резерви жана 32 байт мурун резерви), IPv6 чечмелөө/чыйгалоо, RFC 1071 контролдук сумма жана GRO/GSO чирчиргичи.
- [itun_linux](https://crates.io/crates/itun_linux)：`IFF_MULTI_QUEUE` ар бир ядрого өзүнчө кезек, `IFF_VNET_HDR` TCP/UDP GSO/GRO алатуусу, `AF_NETLINK` башкаруусу жана `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` менен `recvmsg_x` / `sendmsg_x` топтук вектордук жөнөтүү/алып келүү жана BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win)：Wintun жалпы эс тутум жамгыры аркылуу IOCP күтүү пакеттерине кошулуу, IP Helper менен `DadTransmits = 0` ажыратуусу.
- [itun_mock](https://crates.io/crates/itun_mock)：Ырааттуулуксуз аныкталган эки багыттуу симуляциялык сеттик карта.
- [itun_mux](https://crates.io/crates/itun_mux)：Префикс кабылышын текшерүү таблицасы, минималдуу башкаруу өсүүсү жана бир ядролук агым кэш бөлүштүргүч (болжол менен `mux` өзгөчөлүгү менен иштетилет).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：Платформалар аралык ырааттуулукту жогорулатуу жана системалык кызматтар, динамикалык китепканалар жана иштетилүүчү файлдарды ысык жаңыртуу көзөмөлү жана эски версияларды асинхрондуу жыйноо (`hot` өзгөчөлүгү менен иштетилет).

Платформа арткысы компиляция убактысындагы алиастар `PlatCtl`, `PlatQueue`, `open_plat` менен тандалат; пакет жолунда да башкаруу жолунда да `dyn` дистрибуциясы жок.

## hio менен байланышы

Иштөө убактысы, каналдар жана сигнал иштетүү [hio](https://atomgit.com/net3/hio) менен бириктирилген, пакет блок бөлүштүрүү [hio_buf](https://crates.io/crates/hio_buf) менен бириктирилген.

Ушул crate hio'нун `chan` жана `signal` өзгөчөлүктөрүн ачат:

- `CtlHandle` `hio::chan` кулксуз MPMC каналын жана бир жолку жооп бирдигин колдонуп, башкаруу буйруктарын каалаган ядродон түзгүч ядросуна жеткизет.
- `stop::ctrl_c` `hio::signal` бир жолку токтотуу байкагын колдонуп, процесс сигнал арткысы менен бир эле локту бөлүштүрөт.

Платформа арты ар бир өзүнүн `watch` өзгөчөлүгүн ачып, TUN дескриптору, башкаруу сокеттери же Wintun окуялары даяр болгонго чейин `hio::watch::wait_raw_fd` менен күтөт, бошoopу poll иштетпейт.

Иштөө коду болгону `itun`'га көз каранды, hio'нун платформа драйверлерин түздөн-түз тандоо же ажыратуу талап кылынбайт.

## Иштөө ыкмалары

`run_pinned` `&TunCfg` жана "индекс боюнча виртуалдуу тармак түзүү" замыкайын кабыл алат; `serve_local` ачылган кезекти, башкаруу бетин, пакет пулун жана бир виртуалдуу тармакты кабыл алат.

### `serve_local`

Азыркы поток бир кезекти эксклюзивдүү карманып, жөнөтүү жана алып келүү бир ишмердүүлүктө алмашат; бир ядролук өткөрүү, тест же чакыруучу тараптан өзүнчө башкарууга ылайык.

Башкаруу каналы бир эле ядродо параллель иштетилет, демек жергиликтүү же ар ядролук жөнөтүлгөн башкаруу буйруктары башкаруу ядросун ойготот; убакыт боюнча poll'гө көз каранды эмес.

### `run_pinned`

`queue_cnt` боюнча ядрого баштоо менен иштөө. Ар бир ядронун виртуалдуу тармагы замыкание менен индекс боюнча түзүлөт; замыкание эки жолу чакырылат: түзгүчтү ачуудан мурун болгону `Vnet::spec`'ти окуу аркылуу сыйбаган геометрияны четке кагуу, андан кийин ошол ядродо чындыгында иштөөчү инстансты түзүү. Конструктор эксклюзивдүү ресурстарды камтый албайт, анткени текшерүү инстансы дароо жок кылынат.

Кезек саны менен ядро санынын ылайыктуулугу:

- Арткы тарап ядро санына барабар кезек санын кайтарганда, ар бир ядро өзүнчө кезекти эксклюзивдүү иштетип, түзгүчтү түздөн-түз козгойт.
- Арткы тарап бир гана кезекти ачып бергенде (`utun`, Wintun), 0-ядро түзгүчтү карманып, агымдын хэши боюнча пакети калган ядролорго жайырат.
- Кезек саны ядро санына да, 1ге да (0 же бирден көп бирок ядро санына барабар эмес) барабар болбогондо арткы тарап колдоого албай экенин эсептеп, түздөн-түз ката кайтарат, калган кезектерди бир нече ядрого күч менен бөлүштүрбөйт.

Жайылуу жолунун маршрут ачкычы — бир багыттуу беш түркүн хэши; бир эле туташуунун эки багыты ар түрлүү ядролорго түшөт, ошондуктан агым абалы багыт боюнча бөлүнүп сакталышы керек.

Жайылуу каналы толгондо сеттик карта аркылуу пакет жоготуу катары иштетилип, башкаруу ядросу блоктобойт. Жогору багыттагы жооп ар бир партияда болжол менен `64 - 64/(ядро саны+1)` гана жетет, өз ядросунун чыгуусуна орун калтырат.

Түз туташуу, жайылуу owner жана иштөө ядросунун чыгуулары кабыл алуу/ылдый багыт менен параллель poll'донот: `poll_tun_tx` узак мезгил `Pending` болсо да пакет кабыл алуу жана токтотууга жооп берүү уланат; ал cancellation'ге ылайык болушу керек. `Ok(0)` кайтарылгандан кийин кийинки пакет кабыл алуу, жооп же ылдый окуя болгонго чейин кайра poll иштелбейт.

### Геометрия текшерүү

Пакет кабыл алуу буферинин геометриясы `TunCfg` менен аныкталат, `Vnet::spec` аз гана сурай алат. Баш резерви, мурун резерви же MTU конфигурациядан ашып кеткенде `run_pinned` түзгүчтү ачуудан мурун ошол тармакты четке кагат; өткөрүлгөндөн тарыраак блоктурну ага бере бербейт.

`serve_local` `TunCfg`'ты алга албагандыктан, бул салыштырууну чакыруучу жоопкерчиликке алат.

### Токтотуу жана каталар

Ар бир ядронун аянышы (ката же stop) калган ядролорду токтотуу окуясын жайылат; түз туташуу жана жайылуу жүрүм-туруму бирдей.

Баары аяктагандан кийин убакыт боюнча эң мурунку эмес, индекси эң кичинекей каталы ядронун катасын кайтарат; `Closed` болгону резервдик, чыныгы ката бар болсо чыныгы катаны кайтарат。

`run_pinned` өзү токтотуу параметрлери жок; stop булагы эч качан аяктабайт, ошондуктан болгону ката менен аяктайт. Таза токтотуу керек болсо `run_pinned_with_stop` колдонуңуз; аяктагандан кийин ар бир ядро кадимки `on_detach`'ти аткарып `Ok(())` кайтарат.

## Жумшак токтотуу

`run_pinned_with_stop` бир токтотуу фабрикасын кабыл алат. Фабрика ар бир ядро үчүн бир жолу чакырылат, бирок **бири** future аяктаганда эле runner токтотуу окуясын калган ядролорго жайырат; `Notify::notify_one` сактоо уруксаты "дагы poll эмес" терезесин камсыздай алат, ал эми `notify_waiters` күтүүчүлөр жок болсо окуяны жоготот。

`itun::stop::ctrl_c` биринчи Ctrl+C'де аяктап, Unix'tе `SIGTERM`'ге да жооп берет。 Ал hio иштөө убактысында биринчи poll'до гана куралдат; сигналды куралдатуу мүмкүн эмес арткылар future'ду түбөлүк күттүрөт, ошондуктан түзгүч иштөөдө калып, жок болгон сигнал имаратын тынчсыз токтотууга айландырбайт。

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
  // Фабрика ар бир ядро үчүн бир жолу чакырылат; кайсы бир future аяктаганда баары токтотулат.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Башкаруу beti болгону башкаруу колун кармоочу ядродо бар. Ошол ядро буйруктарды иштетип турат, калган ядролордун `on_detach`'и аяктаганга чейин; порт жабууну күтүү 5 секунд чекке ээ, ошондуктан ар бир ядро detach'те даректерди жана маршруттуктарды тазалай алат. Бирок чакыруунун кайтаруусу ар бир ядронун future аякташына жараша; тармак өзү эч качан кайтарбаганда күч менен жок кылынбайт.

`serve_local` ошондой эле `stop` future'ну кабыл алат. Толук жергиликтүү симуляция токтотуу мисалы `examples/ctrl_c.rs`'та.

Рендер циклинде future күтүүдөн кайтат poll керек болсо, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) менен `CtrlC` локту колдонуңуз:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio иштөө убактысы ичинде Ctrl+C жана Unix SIGTERM куралдатуу.
  if !sig.watch_shutdown() {
    // Азыркы поток hio иштөө убактысы ичинде эмес, сигнал куралдашпаган.
    return;
  }
  loop {
    // Бир кадр рендерлөө; ар бир кадрда бир гана атомдук окуу, future түзүлбөйт.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` жана `hio_ctrl_c` бир эле сигнал арткысын бөлүштүрөт. `watch` / `watch_shutdown` чакырылбаганда, локту кармоо өзү процесс колдуунчуларды орнотпойт жана глобалдуу жөнөкөй таасир пайда кылбайт.

## Динамикалык башкаруу

Ар бир кирүү чекити клондолучу `CtlHandle`'ди виртуалдуу тармакка берет. Төмөнкү тармак түзгүч иштеп жатканда виртуалдуу IPv6 даректерди жана маршруттуктарды кошуу/алип салууга же MTU'ну жөнгө салууга жөндөмдүү.

Кол бир буйрук жөнөтүп башкаруу ядросу колдонгонго чейин күтөт: бүт процесс кулксуз, буйрук өзү жылдырылат да, кепилденбейт, кезек болгону кеңейтүүдө бөлүнөт.

- Аяктаган иштөө үчүн түзүлгөн кол дароо `Closed` кайтарат.
- Дагы runner башкаруу кызматын карбаганда түзүлгөн кол кийинки иштөөнү күтөт, анткени ал башкаруу ядросу бар жана буйруктарды иштеткен учур.
- Башкаруу кызматы иштөө аяктаганда азыркы муунду жаап бош жаңы муунду ачат; ошондуктан жарышта кечирген жөнөтүүлөр да `Closed` алышат, түбөлүк жоопсуз калбайт。

## Колдонуу көрсөтмөсү

### Өзүнчө виртуалдуу тармак жана динамикалык башкаруу

`Vnet`'ти иштетүү аркылуу ядродон келген IPv6 пакеттерин иштетип, `CtlSink` аркылуу иштөө убактысында даректерди, маршруттуктарды кошуу/алип салуу же MTU жөнгө салуу:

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
    // Асылууда баштапкы виртуалдуу IPv6 даректи жазуу.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Резервделген мурунда капташ белгисин жеринде кошуу, жүктү көчүрүү талап кылынбайт.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Биринчи пакетте дарек, маршрут кошуу жана MTU жөнгө салуу бир жолу; кийинки партияларда системалык чакыруу кайталанбайт.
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

Толук иштөөчү мисал `examples/echo_mock.rs`'та.

### Жергиликтүү иштөө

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

`MockTunPair` `itun::mock`'то жайгашып, crate тамында кайра экспорттоолбойт; `CtlServer`, `serve_local`, `run_pinned_with_stop` болсо `itun` тамынан түздөн-түз импорттолот.

### Бир нече виртуалдуу тармак бир сеттик картаны бөлүштүрүү

Болжол менен иштетилген `mux` модулу `ClaimTable` менен префикс кабылышын текшерип минималдуу башкаруу өсүүсүн жөнөтөт, `MuxRouter` аркылуу агым кэши боюнча тиешелүү виртуалдуу тармактарга бөлүштүрөт:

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
  // Үчүнчү параметр — өз түзгүчүнүн MTU: акыркы MTU жарыялаган тармак алып чыкканда аны менен калыбына келтирүү.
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

Толук мисал `examples/mux_demo.rs`'та.

## Интерфейстер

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

Азыркы ядродо бир кезек жана бир виртуалдуу тармак иштетүү. Адегенде `Vnet::spec` пул блоктору менен сыйышын текшерүү, андан кийин тармакты асылуу, жөнөтүү/алып келүүнү алмаштыруу, токтошу же катасынан кийин `on_detach` аткалуу. Цикл катасы мурун кабарланат, болбосо алып салуу катасы кабарланат.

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

`queue_cnt` боюнча ядрого баштоо менен иштөө, ар бир ядро үчүн бир виртуалдуу тармак. `Placement` CPU'ну тандайт; болжол менен физикалык производительность ядролорун жогору коёт. Токтотуу булагы жок болсо болгону түзгүч катасында же жайылуу иштөө ядросунун аякташында кайтарат.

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

`run_pinned` менен окшош, бирок ар бир ядро бир токтотуу future алат; бири аяктаганда токтотуу жайылып, `Ok(())` менен аяктайт. Ядро саны, топология жана геометрия түзгүчтү ачуудан мурун текшерилет.

### `CtlServer::new`

Ачылган синхрондуу түзгүч башкаруу колун капсуладоо. Ар бир түзгүч ядросунда бир гана кызмат инстансы болушу керек.

### `CtlServer::handle`

Азыркы башкаруу муунуна багытталган `CtlHandle` түзүү. Иштөө аяктагандан кийин ушул кол буйрук жөнөткөндө `Closed` кайтарат; иштөө баштала электен түзүлгөн кол кийинки иштөөнү күтөт.

### `CtlServer::ctl`

Кызмат кармоочу синхрондуу түзгүч колун жанама алуу; иштөө мурда ажыратуу же иштөө кийин кайра окуу үчүн колдонулат.

### `CtlHandle`

`CtlSink`'ти иштетүү, `'static + Send + Sync + Clone`. `submit` `CtlCmd`'ты кулксуз кезекке жөнөтүп башкаруу ядросу колдонгондо аяктайт; дарек, маршрут жана MTU жөнөкөй ыкмалары `CtlSink` тарабынан берилет.

### `stop::ctrl_c`

Биринчи Ctrl+C'ти күтүү, Unix'tе `SIGTERM`'ни да бир убакта күтүү. `run_pinned_with_stop` фабрикасы же `serve_local` stop future катары колдонулат. Кошумча сигнал арткысы жок болсо түбөлүк күттүрөт.

### `open_plat`

Максаттуу платформа боюнча түзгүч ачып `(PlatCtl, Vec<PlatQueue>)` кайтаруу. Linux интерфейсти оятат; macOS адегенде кезекти ачып андан аты аркылуу башкаруу бетин түзөт; Windows Wintun адаптерин жана сессиясын ачат же түзөт.

### `PlatCtl` / `PlatQueue`

Компиляция убактысында тандалган платформа башкаруу колу жана кезек типтери: Linux үчүн `LinuxTunCtl` / `LinuxTunQueue`, macOS үчүн `MacTunCtl` / `MacTunQueue`, Windows үчүн `WinTunCtl` / `WinTunQueue`. Экиси тиешелүү түрдө `TunCtl` жана `TunQueue<Batch = PktBatch>`'ти иштетет.

### `Error`

Фасад катасы: `Tun(TunError)` шарт каталарын алдырат, `Io(std::io::Error)` иштөө убактысы же түзгүчтүн OS каталарын алдырат.

### `Result`

`Result<T>` — `std::result::Result<T, Error>`'нүн алиасы; `serve_local`, `run_pinned` жана `run_pinned_with_stop` аны колдонот.

## Опциялык өзгөчөлүктөр

- `mux` (болжол менен): `itun_mux`'ту `itun::mux` катары кайра экспорттоп, бир сеттик карта менен бир нече виртуалдуу тармак иштетүү.
- `mock`: `itun_mock`'ту `itun::mock` катары кайра экспорттоп, ырааттуулуксуз тест түзгүчү берүү. `MockTunPair` болгону мунан импорттолот.
- `hot`: `elev`'ди болуп калгандай кайра экспорттоо; `hotup`'ту `itun::hot` катары, `hotup::abi`'ни `itun::abi` катары кайра экспорттоо — ырааттуулукту жогорулатуу, системалык кызматтар, динамикалык китепканалар жана иштетилүүчү файлдарды ысык жаңыртуу үчүн.
- `full`: `mux`, `hot` жана `mock`'ту бир убакта иштетүү.

## Иш берилүүнү баалоо тегиздеме

${ ./bench/detail.md }

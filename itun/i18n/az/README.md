# itun

[hio](https://atomgit.com/net3/hio) əsasında platformalararası IPv6 virtual şəbəkə kartı fasad kitabxanası.

Linux, macOS və Windows əməliyyat sistemlərinin nüvə interfeysləri arasındakı fərqləri biznes kodundan gizlədir; nüvələrə bərkidilmiş qəbul-göndərmə dövrələri, tək nüvəli paket hovuzu, iş vaxtı ünvan və marşrut idarəetməsi, həmçinin bir virtual şəbəkə kartı ilə bir neçə virtual şəbəkəni daşımaq imkanı təqdim edir.

Şəbəkə, tunel və nəqliyyat protokollarını reallaşdırmaq üçün yalnız bu crate-dən asılı olmaq kifayətdir, platforma arxa ucunu birbaşa seçmək lazım deyil.

## Məhsuldarlıq qiymətləndirilməsi

${ ./bench.md }

## Modul strukturu

- [itun_trait](https://crates.io/crates/itun_trait)：IPv6 cihaz idarəetməsi, dinamik ünvan/marşrut dəyişiklikləri, `TunQueue` və `Vnet` asinxron müqavilələri.
- [itun_pkt](https://crates.io/crates/itun_pkt)：Sıfırlama tələb etməyən tək nüvəli `PktPool`（standart olaraq 128 bayt başlıq və 32 bayt son ehtiyatı）、IPv6 təhlili və filtrasiyası, RFC 1071 nəzarət cəmi və GRO/GSO mühərriki.
- [itun_linux](https://crates.io/crates/itun_linux)：`IFF_MULTI_QUEUE` ilə hər nüvə üçün müstəqil növbələr, `IFF_VNET_HDR` ilə TCP/UDP GSO/GRO yüklərinin boşaldılması, `AF_NETLINK` idarəetməsi və `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` ilə `recvmsg_x` / `sendmsg_x` vasitəsilə paketlərin toplu vektorlaşdırılmış qəbulu-göndərilməsi və BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win)：Wintun paylaşılan yaddaş halqasının paketləri gözləmək üçün IOCP-yə qoşulması, IP Helper ilə `DadTransmits = 0` konfiqurasiyası.
- [itun_mock](https://crates.io/crates/itun_mock)：İmtiyaz tələb etməyən deterministik ikiistiqamətli simulyasiya şəbəkə kartı.
- [itun_mux](https://crates.io/crates/itun_mux)：Prefikslərin üst-üstə düşməsini yoxlayan cədvəl, minimal idarəetmə artımı və tək nüvəli axın keşinə malik paylayıcı（standart olaraq `mux` xüsusiyyəti ilə aktivdir）.
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：Platformalararası imtiyaz yüksəltmə və sistem xidmətləri, dinamik kitabxanalar və icra olunan faylların isti yenilənməsinə nəzarət, həmçinin köhnə versiyaların asinxron azad edilməsi（`hot` xüsusiyyəti ilə aktivdir）.

Platforma arxa ucları kompilyasiya zamanı `PlatCtl`, `PlatQueue`, `open_plat` ləqəbləri ilə seçilir; nə paket yolunda, nə də idarəetmə yolunda `dyn` dispetçerləşdirməsi yoxdur.

## hio ilə əlaqə

İcra mühiti, kanallar və siqnal emalı artıq [hio](https://atomgit.com/net3/hio)-da vahidləşdirilib, paket bloklarının ayrılması isə [hio_buf](https://crates.io/crates/hio_buf)-da.

Bu crate hio-nun `chan` və `signal` xüsusiyyətlərini aktivləşdirir:

- `CtlHandle` `hio::chan`-ın kilidsiz MPMC kanalından və birdəfəlik cavab vahidindən istifadə edərək idarəetmə əmrlərini istənilən nüvədən cihaz nüvəsinə çatdırır.
- `stop::ctrl_c` `hio::signal`-ın birdəfəlik dayanma müşahidəsindən istifadə edir və proses siqnalı arxa ucu ilə eyni mandalı paylaşır.

Platforma arxa uclarının hər biri `watch` xüsusiyyətini aktivləşdirir və `hio::watch::wait_raw_fd` ilə TUN deskriptorunun, idarəetmə soketinin və ya Wintun hadisəsinin hazır olmasını gözləyir, boş dövr ilə sorğulama aparmır.

Biznes kodu yalnız `itun`-dan asılıdır, hio-nun platforma drayverini birbaşa seçmək və ya konfiqurasiya etmək lazım deyil.

## İşə salma üsulları

`run_pinned` `&TunCfg` və “indeksə görə virtual şəbəkə yaradan” closure qəbul edir; `serve_local` isə artıq açılmış növbələri, idarəetmə müstəvisini, paket hovuzunu və bir virtual şəbəkə qəbul edir.

### `serve_local`

Cari axın bir növbəni müstəsna olaraq idarə edir, qəbul və göndərmə eyni raundda növbəli aparılır; bu, tək nüvəli yönləndirmə, sınaq və ya axınların çağıran tərəfin özü tərəfindən idarə olunduğu ssenarilər üçün uyğundur.

İdarəetmə kanalı eyni nüvədə paralel olaraq idarə olunur, buna görə yerli və ya nüvələrarası təqdim edilən idarəetmə əmrləri idarəetmə nüvəsini oyandırır və vaxtaşırı sorğulamadan asılı deyil.

### `run_pinned`

`queue_cnt` üzrə nüvələrə bərkidilərək işləyir. Hər nüvənin virtual şəbəkəsi closure tərəfindən indeksə görə yaradılır; closure iki dəfə çağırılır: cihaz açılmazdan əvvəl tutumuna sığmayan geometriyanı rədd etmək üçün yalnız `Vnet::spec` oxunur, sonra həmin nüvədə faktiki işləyəcək instansiya yaradılır. Konstruktor müstəsna resurs tutmamalıdır, çünki yoxlama instansiyası dərhal atılır.

Növbə sayı ilə nüvə sayı arasındakı uyğunluq:

- Arxa ucun qaytardığı növbə sayı nüvə sayına bərabər olduqda, hər nüvə bir növbəni müstəsna olaraq idarə edir və cihazı birbaşa sürür.
- Arxa uc yalnız bir növbə açdıqda（`utun`, Wintun）, 0 nömrəli nüvə cihazı saxlayır və paketləri axının heşinə görə qalan nüvələrə paylayır.
- Növbə sayı nə nüvə sayına, nə də 1-ə bərabər olduqda（0 olduqda və ya birdən çox olub nüvə sayına bərabər olmadıqda）bu, arxa uc tərəfindən dəstəklənməyən hal sayılır və birbaşa xəta qaytarılır; qalan növbələr məcburen bir neçə nüvə arasında bölünmür.

Paylama marşrutunun açarı birtərəfli beşlik heşidir; eyni bağlantının iki istiqaməti fərqli nüvələrə düşəcək, ona görə hər axının vəziyyəti istiqamət üzrə ayrıca saxlanmalıdır.

Paylama keçidinin kanalı dolu olduqda paket şəbəkə kartı tərəfindən atılmış kimi emal olunur, idarəetmə nüvəsi bloklanmır. Yuxarı istiqamətli cavabların hər partiyası kanal tutumunun təxminən ən çox `64 - 64/(nüvə_sayı+1)` hissəsini tutur ki, həmin nüvənin öz çıxışı üçün yer qalsın.

Birbaşa qoşulmanın, paylama sahibinin və işçi nüvələrin çıxışları paket qəbulu/aşağı axın ilə paralel sorğulanır: `poll_tun_tx` uzun müddət `Pending` qalsa belə paket qəbul etmək və dayanmaya cavab vermək mümkündür; o, ləğv edilə bilən olmalıdır. `Ok(0)` qaytardıqdan sonra növbəti paket qəbuluna, cavab paketinə və ya aşağı axın hadisəsinə qədər yenidən sorğulanmır.

### Geometriya yoxlanışı

Qəbul buferinin geometriyasını `TunCfg` müəyyən edir, `Vnet::spec` yalnız daha az tələb edə bilər. Başlıq ehtiyatı, son ehtiyatı və ya MTU konfiqurasiya dəyərini aşdıqda `run_pinned` cihazı açmamışdan əvvəl həmin şəbəkəni rədd edir və ona vəd ediləndən daha dar blok vermir.

`serve_local` `TunCfg`-ni əldə edə bilmir, bu müqayisə çağıran tərəfin məsuliyyətindədir.

### Dayanma və xətalar

İstənilən nüvənin başa çatması（xəta və ya stop）qalan nüvələrə dayanmanı yayır; birbaşa qoşulma və paylama davranışı eynidir.

Hamısı bitdikdən sonra zaman baxımından ən erkən yox, ən kiçik indeksə malik uğursuz nüvənin xətası qaytarılır; `Closed` yalnız ehtiyat variantdır, real xəta olduqda real xəta qaytarılır.

`run_pinned`-in özündə dayanma parametri yoxdur, stop mənbəyi heç vaxt tamamlanmır, buna görə o, yalnız xəta ilə bitə bilər. Təmiz dayanma lazım olduqda `run_pinned_with_stop` istifadə edin; bitdikdən sonra hər nüvə normal `on_detach` mərhələsindən keçir və `Ok(())` qaytarılır.

## Nəzarətli dayanma

`run_pinned_with_stop` dayanma fabriki qəbul edir. Fabrik hər nüvə üçün bir dəfə çağırılır, lakin future-lərdən **hər hansı biri** tamamlanarsa, runner dayanma hadisəsini qalan nüvələrə yayır; `Notify::notify_one`-ın saxlanılan icazəsi “hələ poll edilməmiş” pəncərəni əhatə etməyə yetər, `notify_waiters` isə gözləyən olmadıqda hadisəni itirir.

`itun::stop::ctrl_c` ilk Ctrl+C-də tamamlanır, Unix-də eyni zamanda `SIGTERM`-ə cavab verir. Aktivləşdirilməsi üçün ilk dəfə hio icra mühiti daxilində poll edilməlidir; siqnalı aktivləşdirə bilməyən arxa uc future-ni həmişəlik gözləmədə saxlayacaq, beləliklə cihazın işləməsini davam etdirəcək və olmayan siqnal imkanlarını səssiz dayanmaya çevirməyəcək.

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
  // Fabrik hər nüvə üçün bir dəfə çağırılır; istənilən future tamamlandıqda bütün nüvələr dayanır.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

İdarəetmə müstəvisi yalnız idarəetmə handle-ni saxlayan nüvədə mövcuddur. Bu nüvə digər nüvələrin `on_detach` mərhələsi bitənə qədər əmrləri emal etməyə davam edir; portun bağlanmasını gözləmə 5 saniyə ilə məhduddur, buna görə hər nüvə detach daxilində ünvanları və marşrutları təmizləyə bilər. Lakin çağırışın qayıtması yenə də hər nüvənin future-nin bitməsindən asılıdır; şəbəkənin özü heç vaxt qaytmadıqda o, məcburi ləğv edilmir.

`serve_local` da `stop` future qəbul edir. Tam yerli simulyasiya dayanma nümunəsi üçün `examples/ctrl_c.rs` faylına baxın.

Renderləmə dövrəsində future-ni gözləmədən sorğulamaq lazım olduqda [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)-nin `CtrlC` mandalından istifadə edin:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Ctrl+C və Unix SIGTERM-i hio icra mühiti daxilində aktivləşdirin.
  if !sig.watch_shutdown() {
    // Cari axın hio icra mühiti daxilində deyil, siqnallar aktivləşdirilməyib.
    return;
  }
  loop {
    // Bir kadr renderləyin; hər kadrda yalnız bir atomik oxu aparın, future yaratmayın.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` və `hio_ctrl_c` eyni siqnal arxa ucunu paylaşır. `watch` / `watch_shutdown` çağırılmadığı müddətdə mandalın özünün saxlanılması proses emalçısını qurmur və qlobal yan təsir yaratmır.

## Dinamik idarəetmə

Hər giriş nöqtəsi klonlana bilən `CtlHandle`-i virtual şəbəkəyə verir. Aşağı axın tapşırıqları cihaz işləyərkən virtual IPv6 ünvanları və marşrutları əlavə edib silə və ya MTU-nu dəyişə bilər.

Handle bir əmr təqdim edir və idarəetmə nüvəsinin onu tətbiq etməsini gözləyir: bütün proses kilidsizdir, əmrin özü kopyalanmır, köçürülür, növbə isə yalnız genişləndikdə yaddaş ayırır.

- Artıq bitmiş işəsalma üçün yaradılmış handle dərhal `Closed` qaytarır.
- Hələ heç bir runner-in idarəetmə xidmətini saxlamadığı vaxt yaradılan handle növbəti işəsalmanı gözləyir, çünki idarəetmə nüvəsi məhz o zaman mövcud olub əmrləri emal edir.
- İdarəetmə xidməti işəsalma bitdikdə cari nəsli bağlayır və boş yeni nəsil açır, buna görə yarış şəraitində gec gələn təqdimatlar da `Closed` alır, cavabsız qalmır.

## İstifadə nümayişi

### Fərdi virtual şəbəkə və dinamik idarəetmə

Nüvədən gələn IPv6 paketlərini emal etmək üçün `Vnet`-i reallaşdırın və iş vaxtında ünvan, marşrut əlavə edib silmək və ya MTU-nu dəyişmək üçün `CtlSink`-dən istifadə edin:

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
    // Qoşulma zamanı ilkin virtual IPv6 ünvanını yazın.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Faydalı yükü köçürmədən ehtiyat saxlanılan sona inkapsulyasiya işarəsini yerində əlavə edin.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // İlk paketdə ünvanı və marşrutu birdəfəlik əlavə edib MTU-nu dəyişin; sonrakı partiyalarda sistem çağırışlarını təkrarlamayın.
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

Tam işlək nümunə üçün `examples/echo_mock.rs` faylına baxın.

### Yerli işə salma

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

`MockTunPair` `itun::mock`-da yerləşir və crate kökündə yenidən ixrac edilmir; `CtlServer`, `serve_local`, `run_pinned_with_stop` isə birbaşa `itun` kökündən idxal edilir.

### Tək şəbəkə kartının bir neçə virtual şəbəkə tərəfindən paylaşılması və trafikin paylanması

Standart olaraq aktiv olan `mux` modulu prefikslərin üst-üstə düşməsini yoxlamaq və minimal idarəetmə artımını tətbiq etmək üçün `ClaimTable`-dan, axın keşi vasitəsilə paketləri müvafiq virtual şəbəkələrə paylamaq üçün `MuxRouter`-dən istifadə edir:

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
  // Üçüncü parametr cihazın öz MTU-sudur: MTU elan edən son şəbəkə ayrıldıqda onunla bərpa edilir.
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

Tam nümunə üçün `examples/mux_demo.rs` faylına baxın.

## İnterfeyslər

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

Cari nüvədə bir növbəni və bir virtual şəbəkəni idarə edir. Əvvəlcə `Vnet::spec`-in hovuz blokları tərəfindən daşına biləcəyini yoxlayır, sonra şəbəkəni qoşur, qəbul-göndərməni növbəli aparır, dayanmadan və ya xətadan sonra `on_detach` icra edir. Dövrə xətası üstün hesab olunur, əks halda ayırma xətası bildirilir.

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

`queue_cnt` üzrə nüvələrə bərkidilərək işləyir, hər nüvədə bir virtual şəbəkə olur. `Placement` CPU-nu seçir, standart olaraq fiziki performans nüvələrinə üstünlük verilir. Dayanma mənbəyi olmadıqda yalnız cihaz xətası və ya paylama üzrə işçi nüvənin bitməsi ilə qayıda bilər.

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

`run_pinned` ilə eynidir, lakin hər nüvə dayanma future-i alır; hər hansı biri tamamlananda dayanma yayılır və `Ok(())` ilə bitir. Nüvə sayı, topologiya və geometriya cihaz açılmazdan əvvəl yoxlanılır.

### `CtlServer::new`

Artıq açılmış sinxron cihaz idarəetmə handle-ni bükür. Hər cihaz nüvəsində yalnız bir xidmət instansiyası olmalıdır.

### `CtlServer::handle`

Cari idarəetmə nəslinə işarə edən `CtlHandle` yaradır. İşəsalma bitdikdən sonra bu handle ilə əmr təqdim edildikdə `Closed` qaytarılır; işəsalma başlamazdan əvvəl yaradılan handle növbəti işəsalmanı gözləyir.

### `CtlServer::ctl`

Xidmətin saxladığı sinxron cihaz handle-ni istifadə üçün götürür; işəsalma öncəsi konfiqurasiya və ya sonrasında geri oxu üçün istifadə oluna bilər.

### `CtlHandle`

`CtlSink`-i reallaşdırır, `'static + Send + Sync + Clone`. `submit` `CtlCmd`-ni kilidsiz növbəyə göndərir və idarəetmə nüvəsində tətbiq edildikdən sonra tamamlanır; ünvan, marşrut və MTU üçün qısayol metodları `CtlSink` tərəfindən təmin olunur.

### `stop::ctrl_c`

İlk Ctrl+C-ni, Unix-də həmçinin `SIGTERM`-i gözləyir. `run_pinned_with_stop` üçün fabrik və ya `serve_local` üçün stop future kimi istifadə olunur. Əlçatan siqnal arxa ucu olmadıqda həmişəlik gözləmədə qalır.

### `open_plat`

Hədəf platforma üçün cihazı açır və `(PlatCtl, Vec<PlatQueue>)` qaytarır. Linux interfeysi qaldırır; macOS əvvəlcə növbəni açır, sonra onun adı ilə idarəetmə müstəvisini yaradır; Windows Wintun adapterini və sessiyasını açır və ya yaradır.

### `PlatCtl` / `PlatQueue`

Kompilyasiya zamanı seçilmiş platforma idarəetmə handle və növbə tipləri: Linux üçün `LinuxTunCtl` / `LinuxTunQueue`, macOS üçün `MacTunCtl` / `MacTunQueue`, Windows üçün `WinTunCtl` / `WinTunQueue`. Hər ikisi müvafiq olaraq `TunCtl` və `TunQueue<Batch = PktBatch>` interfeyslərini reallaşdırır.

### `Error`

Fasad qatı xətaları: `Tun(TunError)` müqavilə uğursuzluqlarını, `Io(std::io::Error)` icra mühiti və ya cihazın əməliyyat sistemi uğursuzluqlarını ötürür.

### `Result`

`Result<T>` `std::result::Result<T, Error>` üçün ləqəbdir və `serve_local`, `run_pinned` və `run_pinned_with_stop` tərəfindən istifadə olunur.

## İstəyə bağlı xüsusiyyətlər

- `mux`（standart）：`itun_mux`-u `itun::mux` kimi yenidən ixrac edir və bir şəbəkə kartı ilə bir neçə virtual şəbəkə daşıyır.
- `mock`：`itun_mock`-u `itun::mock` kimi yenidən ixrac edir və imtiyaz tələb etməyən sınaq cihazı təqdim edir. `MockTunPair` yalnız buradan idxal edilə bilər.
- `hot`：`elev`-i olduğu kimi yenidən ixrac edir; `hotup`-u `itun::hot`, `hotup::abi`-ni isə `itun::abi` kimi yenidən ixrac edir; imtiyaz yüksəltmə, sistem xidmətləri, dinamik kitabxanalar və icra olunan faylların isti yenilənməsi üçün istifadə olunur.
- `full`：`mux`, `hot` və `mock`-u eyni vaxtda aktivləşdirir.

## Məhsuldarlıq qiymətləndirilməsinin təfərrüatları

${ ./bench/detail.md }

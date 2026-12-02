# itun

[hio](https://atomgit.com/net3/hio) temeline dayanan çok platformlu IPv6 sanal ağ arabirimi cephane kütüphanesi.

İş kodunu Linux, macOS ve Windows çekirdek arayüz farklılıklarından yalar; çekirdeğe bağlı gönderim/alma döngüleri, çekirdek başına paket havuzu, çalışma zamanı adres ve yönlendirme kontrolü ile tek sanal ağ arabiriminin birden çok sanal ağ barındırabilme yeteneği sunar.

Ağ, tünel ve iletim protokolü uygulamaları yalnızca bu crate'e bağımlıdır; platform arka ucunu doğrudan seçmeye gerek yoktur.

## Performans Değerlendirmesi

${ ./bench.md }

## Modül Yapısı

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 cihaz kontrolü, dinamik adres/yönlendirme değişikliği, `TunQueue` ve `Vnet` asenkron sözleşmeleri.
- [itun_pkt](https://crates.io/crates/itun_pkt): Sıfırlamasız tek çekirdekli `PktPool` (varsayılan 128 bayt başlık ayrımı ve 32 bayt son ayrımı), IPv6 ayrıştırma/filtreleme, RFC 1071 toplam kontrolü ve GRO/GSO motoru.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` çekirdek başına bağımsız kuyruk, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, `AF_NETLINK` kontrol ve `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` ile `recvmsg_x` / `sendmsg_x` toplu vektörleştirmeli gönderim/alma ve BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun ortak bellek halkası IOCP paket bekleme, IP Helper `DadTransmits = 0` yapılandırması.
- [itun_mock](https://crates.io/crates/itun_mock): İmtiyazsız deterministik çift yönlü sanal ağ arabirimi.
- [itun_mux](https://crates.io/crates/itun_mux): Önek çakışma doğrulama tablosu, asgari kontrol farkı ve tek çekirdekli akış önbellekli yönlendirici (`mux` özelliğiyle varsayılan olarak etkinleştirilir).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Çok platformlu yetki yükseltme ve sistem hizmeti, dinamik kitaplık ve çalıştırılabilir dosya canlı yükseltme gözetimi ile eski sürüm asenkron geri toplama (`hot` özelliğiyle etkinleştirilir).

Platform arka uçları derleme zamanı takma adları `PlatCtl`, `PlatQueue`, `open_plat` ile seçilir; paket yolu ve kontrol yolunda `dyn` dağıtımı yoktur.

## hio ile İlişkisi

Çalışma zamanı, kanal ve sinyal işleme [hio](https://atomgit.com/net3/hio) altında birleştirilmiştir; paket blok ataması [hio_buf](https://crates.io/crates/hio_buf) altında birleştirilmiştir.

Bu crate, hio'nun `chan` ve `signal` özelliklerini etkinleştirir:

- `CtlHandle`, `hio::chan` kilitseri MPMC kanalı ve tek seferlik yanıt birimi kullanarak kontrol komutlarını herhangi bir çekirdekten cihaz çekirdeğine iletir.
- `stop::ctrl_c`, `hio::signal` tek seferlik durdurma gözlemcisini kullanır ve süreç sinyal arka ucuyla aynı kelepçeyi paylaşır.

Platform arka uçları kendi `watch` özelliklerini etkinleştirir; `hio::watch::wait_raw_fd` ile TUN tanımlayıcısı, kontrol soketi veya Wintun olayı hazır olana kadar bekler, boşta döngü yapmaz.

İş kodu yalnızca `itun`'a bağımlıdır; hio platform sürücüsünü doğrudan seçme veya yapılandırma gerektirmez.

## Çalışma Biçimi

`run_pinned`, `&TunCfg` ve "indekse göre sanal ağ oluştur" kapanışını kabul eder; `serve_local`, açılmış kuyruk, kontrol düzlemi, paket havuzu ve bir sanal ağ kabul eder.

### `serve_local`

Mevcut thread tek bir kuyruğu münhasıran kullanır; gönderim ve alma aynı turda iç içe yürür. Tek çekirdek yönlendirme, test veya thread yönetimini çağıran tarafın üstlendiği senaryolar için uygundur.

Kontrol kanalı aynı çekirdek üzerinde eşzamanlı olarak sürülür; böylece yerel veya çekirdekler arası gönderilen kontrol komutları kontrol çekirdeğini uyandırır, zamanlayıcıyla sorgu yapmaya gerek yoktur.

### `run_pinned`

`queue_cnt`'ye göre çekirdeğe bağlanarak çalışır. Her çekirdek için sanal ağ, kapanış tarafından indekse göre oluşturulur; kapanış iki kez çağrılır: cihaz açılmadan önce yalnızca `Vnet::spec` okunarak sığmayan geometri reddedilir, ardından o çekirdekte asıl çalışan örnek oluşturulur. Yapıcı fonksiyon yalnız kaynakları işgal edemez çünkü keşif örneği anında atılır.

Kuyruk sayısı ile çekirdek sayısı eşleşmesi:

- Arka uç, çekirdek sayısına eşit kuyruk döndürdüğünde, her çekirdek bir kuyruğu münhasıran kullanır ve cihazı doğrudan sürer.
- Arka uç yalnızca tek kuyruk açtığında (`utun`, Wintun), 0 numaralı çekirdek cihazı tutar ve paketleri akış özetine göre diğer çekirdekler üzerine dağıtır.
- Kuyruk sayısı ne çekirdek sayısına ne de 1'e (0'a ya da birden fazla ama çekirdek sayısına eşit olmayan) eşitse arka uç desteklenmiyor sayılır, hata dönülür; artan kuyruklar birden fazla çekirdeğe zorla bölünmez.

Dağıtımın yönlendirme anahtarı tek yönlü beşli özetidir; aynı bağlantının iki yönü farklı çekirdeklerde sonlanır, dolayısıyla akış başına durum yön bazında ayrı tutulmalıdır.

Dağıtım bağlantısının kanalı dolunca paketler ağ arabirimi gibi atılır, kontrol çekirdeği bloke edilmez. Giden yanıt her partide en fazla yaklaşık `64 - 64/(çekirdek_sayı+1)` alan işgal eder, bu çekirdeğin kendi çıkışına yer bırakır.

Doğrudan bağlı, dağıtım sahibi ve iş çekirdeklerinin çıkışları, paket alma/giden yönde eşzamanlı sorgulanır: `poll_tun_tx` uzun süre `Pending` olduğunda bile paket alınabilir ve durdurma sinyali yanıtlanır; iptal edilebilir olmalıdır. `Ok(0)` döndükten sonra, bir sonraki paket alma, yanıt veya giden olayına kadar yeniden sorgulanmaz.

### Geometri Doğrulaması

Paket alma tamponunun geometrisini `TunCfg` belirler; `Vnet::spec` yalnızca daha az isteyebilir. Başlık ayrılanı, son ayrılanı veya MTU yapılandırma değerini aştığında, `run_pinned` cihaz açılmadan önce ağ reddeder; vaat edilenden daha dar blok teslim etmez.

`serve_local`, `TunCfg`'ye erişemez; bu karşılaştırmayı çağıran taraf yapmalıdır.

### Durdurma ve Hatalar

Herhangi bir çekirdek bittiğinde (hata veya stop), diğer çekirdeklerin durdurulması yayınlanır; doğrudan bağlı ve dağıtım davranışı aynıdır.

Tüm çekirdekler bittikten sonra en küçük endexteki başarısız çekirdek hatası döndürülür, zaman olarak en erkene ait olan değil; `Closed` yalnızca yedektir, gerçek hata varsa gerçek hata döndürülür.

`run_pinned` kendi başına durdurma parametresi taşımaz; stop kaynağı asla tamamlanmaz, dolayısıyla yalnızca hata ile sonlanır. Temiz durdurma için `run_pinned_with_stop` kullanılır; bitişte her çekirdek normal `on_detach` işlemini yapar ve `Ok(())` döndürür.

## Zarif Durdurma

`run_pinned_with_stop`, bir durdurma fabrikası kabul eder. Fabrika her çekirdekte bir kez çağrılır; ancak **herhangi bir** future tamamlandığında, runner durdurma olayını diğer çekirdekler üzerine yayınlar; `Notify::notify_one` depolanan izin, "henüz poll edilmemiş" penceresini kapsamaya yeterken, `notify_waiters` bekleme yapan yoksa olayı yitirir.

`itun::stop::ctrl_c`, ilk Ctrl+C'de tamamlanır; Unix'te `SIGTERM`'a da yanıt verir. hio çalışma zamanında ilk poll'de tetiklenir; sinyali tetikleyemeyen arka uç, future'ı kalıcı olarak askıya alır, böylece cihaz çalışır kalır; eksik sinyal altyapısı sessiz durdurma yaratmaz.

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
  // Fabrika her çekirdekte bir kez çağrılır; herhangi bir future tamamlandığında tüm çekirdekler durdurulur.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Kontrol düzlemi yalnızca kontrol sapasını tutan çekirdekte bulunur. Bu çekirdek, diğer çekirdeklerin `on_detach` işlemleri bitene kadar komutları işlemeye devam eder; port kapanma bekleme süresi 5 saniye ile sınırlıdır, dolayısıyla her çekirdek detach'te adres ve yolları temizleyebilir. Ancak çağrı, çekirdek future'larının bitip bitmediğine bağlıdır; ağ kendiliğinden dönmiyorsa zorla iptal edilmez.

`serve_local` da `stop` future'ı kabul eder. Yerel simülasyon durdurmanın tam örneği `examples/ctrl_c.rs` içinde bulunur.

Render döngüsünde future beklemeksizin sorgulama gerektiğinde [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) `CtrlC` kelepçesini kullanın:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio çalışma zamanı içinde Ctrl+C ve Unix SIGTERM'i tetikleyin.
  if !sig.watch_shutdown() {
    // Mevcut thread hio çalışma zamanı içinde değil, sinyal tetiklenmemiş.
    return;
  }
  loop {
    // Bir kare render edin; her karede yalnızca bir atomik okuma yapılır, future oluşturulmaz.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ve `hio_ctrl_c` aynı sinyal arka ucunu paylaşır. `watch` / `watch_shutdown` çağrılmadıkça kelepçeyi tutmak süreç işleyicisi kurmaz ve küresel yan etki yaratmaz.

## Dinamik Kontrol

Her giriş noktası, kopyalanabilir `CtlHandle`'ı sanal ağa devreder. Aşağı akış görevleri, cihaz çalışırken sanal IPv6 adreslerini ve yollarını ekleyip silebilir veya MTU'yu ayarlayabilir.

Sap, bir komut iletir ve kontrol çekirdeğinin uygulamalarını bekler: uçtan uca kilitseri; komut kendisi kopyalanmaz, taşınır; kuyruk yalnızca genişletilmede atanır.

- Sonlanmış bir çalıştırma için oluşturulan sap, derhal `Closed` döndürür.
- Henüz runner'ın kontrol hizmetini tutmadığı sırada oluşturulan sap, bir sonraki çalıştırmayı bekler; çünkü kontrol çekirdeğinin var olup komutları işlediği an budur.
- Kontrol hizmeti, çalıştırma bittiğinde mevcut nesli kapatır ve boş yeni nesil açar; bu sayede yarışta geç gelen gönderiler de `Closed` alır, asla yanıt almadan beklenmez.

## Kullanım Gösterimi

### Özel Sanal Ağ ve Dinamik Kontrol

`Vnet` uygulayarak çekirdekten gelen IPv6 paketlerini işleyin ve `CtlSink` ile çalışma zamanında adres, yol ekleyip silin veya MTU'yu ayarlayın:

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
    // Bağlama sırasında başlangıç sanal IPv6 adresini yazın.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Ayrılmış sonda yerinde kapsayıcıyı ekleyin; yük verisini taşıma gerekmez.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // İlk pakette adres ve yol ekleyip MTU'yu bir kez ayarlayın; sonraki partiler sistem çağrısını tekrarlamaz.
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

Çalışır tam örnek `examples/echo_mock.rs` içinde bulunur.

### Yerel Çalıştırma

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

`MockTunPair`, `itun::mock` altındadır; crate kökünden yeniden dışa aktarılmaz. `CtlServer`, `serve_local`, `run_pinned_with_stop` ise doğrudan `itun` kökünden içe aktarılır.

### Çoklu Sanal Ağın Tek Ağ Arabirimi Paylaşımı Yönlendirmesi

Varsayılan etkin `mux` modülü, `ClaimTable` ile önek çakışmasını doğrulayıp asgari kontrol farkını dağıtır; `MuxRouter` ile akış önbelleğine göre ilgili sanal ağa yönlendirir:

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
  // Üçüncü parametre cihazın kendi MTU'sudur: MTU bildiren son ağ ayrıldığında bununla geri yüklenir.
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

Tam örnek `examples/mux_demo.rs` içinde bulunur.

## Arayüz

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

Mevcut çekirdekte tek kuyruk ve tek sanal ağ sürer. Önce `Vnet::spec`'in havuz blokları tarafından taşınabileceği doğrulanır, ardından ağ bağlanır, gönderim/alma iç içe yürütülür, durdurulma veya hata durumunda `on_detach` çalıştırılır. Döngü hatası öncelikli raporlanır, yoksa söküm hatası raporlanır.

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

`queue_cnt`'ye göre çekirdeğe bağlanarak çalışır, çekirdek başına bir sanal ağ. `Placement`, CPU seçer; varsayılan olarak fiziksel performans çekirdekleri önceliklidir. Durdurma kaynağı yoksa yalnızca cihaz hatası veya dağıtım iş çekirdeğinin bitişinde döner.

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

`run_pinned` ile aynıdır, ancak her çekirdeğe bir durdurma future'ı verilir; herhangi biri tamamlandığında durdurma yayınlanır ve `Ok(())` ile sonlanır. Çekirdek sayısı, topoloji ve geometri, cihaz açılmadan önce denetlenir.

### `CtlServer::new`

Açılmış senkron cihaz kontrol sapını kapsar. Her cihaz çekirdeği yalnızca bir hizmet örneği taşımalıdır.

### `CtlServer::handle`

Mevcut kontrol nesline işaret eden `CtlHandle` oluşturur. Çalıştırma bittikten sonra bu sap komut gönderdiğinde `Closed` döner; çalıştırmadan önce oluşturulan sap, bir sonraki çalıştırmayı bekler.

### `CtlServer::ctl`

Hizmetin tuttuğu senkron cihaz sapını ödünç alır; çalıştırmadan önce yapılandırma veya çalıştırmadan sonra geri okuma için kullanılabilir.

### `CtlHandle`

`CtlSink`'i uygular, `'static + Send + Sync + Clone`. `submit`, `CtlCmd`'i kilitseri kuyruğa koyar ve kontrol çekirdeğinde uygulandıktan sonra tamamlanır; adres, yol ve MTU hızlı yöntemleri `CtlSink` tarafından sağlanır.

### `stop::ctrl_c`

İlk Ctrl+C'yi bekler; Unix'te aynı anda `SIGTERM`'a da bekler. `run_pinned_with_stop` fabrikası veya `serve_local` stop future'u olarak kullanılır. Kullanılabilir sinyal arka ucu yoksa kalıcı olarak askıya kalır.

### `open_plat`

Hedef platforma göre cihazı açar ve `(PlatCtl, Vec<PlatQueue>)` döndürür. Linux arabirimi başlatır; macOS önce kuyruğu açar, adıyla kontrol düzlemini kurar; Windows Wintun adaptörü ve oturumu açar veya oluşturur.

### `PlatCtl` / `PlatQueue`

Derleme zamanında seçilen platform kontrol sapa ve kuyruk türleri: Linux için `LinuxTunCtl` / `LinuxTunQueue`, macOS için `MacTunCtl` / `MacTunQueue`, Windows için `WinTunCtl` / `WinTunQueue`. Her ikisi sırasıyla `TunCtl` ve `TunQueue<Batch = PktBatch>` uygular.

### `Error`

Cephane katmanı hataları: `Tun(TunError)` sözleşme iletme hatası, `Io(std::io::Error)` çalışma zamanı veya cihaz işletim sistemi hatası.

### `Result`

`Result<T>`, `std::result::Result<T, Error>` takma adıdır; `serve_local`, `run_pinned` ve `run_pinned_with_stop` bunu kullanır.

## İsteğe Bağlı Özellikler

- `mux` (varsayılan): `itun_mux`'ı `itun::mux` olarak yeniden dışa aktarır; tek ağ arabirimiyle birden fazla sanal ağ barındırır.
- `mock`: `itun_mock`'ı `itun::mock` olarak yeniden dışa aktarır; imtiyazsız test cihazı sağlar. `MockTunPair` yalnız buradan içe aktarılabilir.
- `hot`: `elev`'ı olduğu gibi yeniden dışa aktarır; `hotup`'ı `itun::hot`, `hotup::abi`'yi `itun::abi` olarak yeniden dışa aktarır; yetki yükseltme, sistem hizmeti, dinamik kitaplık ve çalıştırılabilir dosya canlı yükseltme için kullanılır.
- `full`: `mux`, `hot` ve `mock`'u aynı anda etkinleştirir.

## Performans Değerlendirmesi Detayları

${ ./bench/detail.md }

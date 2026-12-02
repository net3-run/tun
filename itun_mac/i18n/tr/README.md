# itun_mac

macOS `utun` toplu vektörel gönderme/alma ve yerel BSD kontrol düzlemi.

XNU'nun `recvmsg_x` / `sendmsg_x` tek sistem çağrısıyla en fazla 64 paket taşınır; iki `iovec` segmentiyle 4 baytlık protokol ailesi başlığı ve IPv6 yükü ayrılır, alma yolu yükü ne kaydırır ne sıfırlar.

Kontrol düzlemi BSD `ioctl` ve `PF_ROUTE` yönlendirme mesajlarını doğrudan kullanır; `ifconfig` veya `route` süreci başlatmaz.

## Performans Değerlendirmesi

${ ./bench.md }

## Temel Yetenekler

### Toplu Gönderme/Alma

Tek bir `utun` kontrol soketi tek bir kuyruktur, yapılandırılmış kuyruk sayısı ne olursa olsun; çok çekirdekli gereksinim olduğunda üst katman tek kuyrukta akış tabanlı hash ile yelpaze dağıtımı yapar.

`MacTunQueue` açılırken özel `recvmsg_x` ve `sendmsg_x` simgelerini algılar:

- Simgeler kullanılabilir olduğunda tek çağrıda en fazla 64 paket taşınır.
- Kumuş simgeleri gizlediğinde, her paket için ayrı `recvmsg` / `sendmsg` çağrısına otomatik olarak geri düşer.

Alma yuvaları havuz paketlerini önceden tahsis eder; ikinci iovec doğrudan paket yüküne, ilki 4 baytlık protokol ailesi scratch alanına işaret eder. Çekirdek yazmayı tamamladıktan sonra yalnızca gerçek uzunluğu iletir; kopyalama ya da sıfırlama yapmaz.

Gönderimde her yuva IPv6 ailesi işaretini geri yükler, ardından iki iovec segmentiyle gönderir; bir alma turu bu scratch yuvalarını üzerine yazacağından her göndermede yeniden yazar.

Boş kuyruk, `hio` kqueue hazırlık beklemede askıya alınır; az önce paket almış kuyruk birkaç anında yeniden denemeden sonra askıya alınır. `hio` çalışma zamanı yoksa `NotSupported` döndürülür.

Alma yuvalarının barındırabileceği çerçeve uzunluğu, havuz bloğundan başlık ve sonda saklanması çıkarılarak belirlenir; dolayısıyla `mtu_bound` blok boyutundan küçük olabilir. Sınırı aşan çerçeveler alınmaz.

### Kontrol Düzlemi

`MacTunCtl` arayüz açıp/kapama, MTU, IPv6 adres ve yönlendirmeyi yönetir:

- Arayüz bayrakları ve MTU, `SIOCGIFFLAGS` / `SIOCSIFMTU` üzerinden yürür.
- Adresler `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` üzerinden yürür; eklenirken `IN6_IFF_NODAD` işareti taşır.
- Yönlendirme, `PF_ROUTE` soketi üzerindeki `RTM_ADD` / `RTM_DELETE` ile yürür.

Adres öneki değiştirilince önce eski biçim silinir sonra eklenir; çünkü Darwin ikinci bir alias'a izin verir ama eski maskayı korur. Adres silme, çekirdek yönlendirme satırını yeniden yazmaz; yalnızca anlık görüntüde ona bağlı birincil kaynak temizlenir: çekirdek satırı korur ve sisteme başka bir kaynak adresi seçtirir; yeniden yazma, yönlendirmeyi sildirebilir.

Adres öneki değişince ona bağlı yönlendirme önce yakalanır, adres kurulduktan sonra yeniden yüklenir:

- Silme başarısız: anlık görüntü kaynaksız biçime dönüştürülür.
- Silme başarılı ama kaynaksız yeniden ekleme başarısız: varış noktası siyah delik olmasın diye elden geldiğince kaynaksız bir yönlendirme eklenir; yalnızca bu geri dönüş de başarısız olursa anlık görüntüden o satır kaldırılır.

Yönlendirme anlık görüntüsünde her varış öneki için yalnızca bir satır tutulur; çünkü yönlendirme soketi varış + maska eşleşmesi yapar. Eklemede `EEXIST` karşılaşırsa bu öneki zaten bir yönlendirme tarafından sahipleniliyor demektir, ancak satırın bu tutamaç tarafından kurulduğu garanti edilemez; dolayısıyla anlık görüntüye yazılmaz. Silmede yalnızca anlık görüntüde kayıtlı varış noktaları gönderilir, ana makinenin kendi yönlendirmelerinin yanlışlıkla silinmesi önlenir.

## Kullanım

`utun` birim adını çekirdek atar; bu yüzden önce kuyruk açılıp ad alınır, sonra ad, MTU ve kuyruğun kaldırabileceği üst sınır kontrol düzlemine devredilir:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Kontrol düzlemi önce MTU'yu uygular ve arayüzü ayakta getirir.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Paket alma/gönderme diğer arka uçlarla aynıdır:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Yetkiler

`utun` kontrol soketi oluşturma, arayüz bayrakları ve MTU değiştirme, adres ve yönlendirme ekleme/silme için root yetkisi gerekir.

Yetki yetersizse hata `TunError::PermissionDenied` olarak eşleştirilir. crate kendi başına yetki yükseltmez; sistem hizmeti olarak çalıştırılması veya yetki yükseltilmesi gerektiğinde `itun`'un `hot` özelliğiyle [elev](https://crates.io/crates/elev) birlikte kullanılabilir.

## Arayüz

### `MacTunQueue::open`

`TunCfg` ile bir `utun` kuyruğu açılır. Boş ad veya `utun`, birim adını çekirdek atar; `utun<N>` belirli bir birim ister. Yapılandırma geçersizse, alma paket geometrisi havuz bloğuna sığmıyorsa veya soket ayarları başarısız olursa hata döndürülür; tampon ayarlama başarısızlığı açmayı etkilemez.

### `MacTunQueue::name`

Çekirdek tarafından atanan arayüz adını döndürür.

### `MacTunQueue::mtu_bound`

Güncel havuz bloğundan saklamalar çıkarıldığında alıncak en büyük MTU'yu döndürür. Kontrol düzlemi, alma sırasında kısaltılacak MTU'yu reddetmek için bunu kullanır.

### `MacTunCtl::open`

Kontrol düzlemini açar, MTU'yu uygular ve arayüzü ayakta getirir. `max_mtu` genellikle `queue.mtu_bound()` olarak verilir; MTU IPv6 asgari değerinin altındaysa `InvalidMtu`, üst sınırı aşıyorsa `NoSpace` döndürülür.

### `MacTunCtl`'ün `TunCtl` Uygulaması

`name`, `if_idx`, `mtu`, `set_mtu`, adres ve yönlendirme ekleme/silme ile geri okuma sağlar. Adres ve yönlendirme silme idempottur; yönlendirme varış noktasına göre eşleşir.

## Bağımlılıklar

- [itun_trait](https://crates.io/crates/itun_trait): kuyruk, kontrol düzlemi ve adres türleri.
- [itun_pkt](https://crates.io/crates/itun_pkt): havuz, IPv6 çözümleme, denetim toplamı ve bölümleme.
- [hio](https://atomgit.com/net3/hio): `watch` özelliğiyle sunulan kqueue hazırlık bekleme.
- [libc](https://crates.io/crates/libc): Darwin kontrol soketi, ioctl ve yönlendirme mesajları.

## Performans Değerlendirmesi Detayı

${ ./bench/detail.md }

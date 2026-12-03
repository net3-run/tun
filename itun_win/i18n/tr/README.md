# itun_win

Windows Wintun paylaşılan bellek halkaları ve IP Helper denetim arka ucu.

`wintun.dll` kitaplığını dinamik olarak yükler, okuma olayını `hio`'nun IOCP bekleme paketi mekanizmasına bağlar ve paylaşılan halka ile havuz paketleri arasında gerekli tek kopyalamayı gerçekleştirir.

Denetim düzlemi, arabirim LUID'si üzerinden IP Helper'ı çağırarak MTU'yu yapılandırır, yinelenen adres algılamayı kapatır ve IPv6 adresleriyle rotaları yönetir.

## Performans değerlendirmesi

${ ./bench.md }

## Temel yetenekler

### Wintun dinamik bağlaması

`Wintun`, ilk kullanımda kitaplığı yükler ve tüm giriş noktalarını çözümler; sıcak yolda yalnızca işlev işaretçileri çağrılır.

Varsayılan yükleme sırası:

1. `ITUN_WINTUN_DLL` ortam değişkeninin belirttiği yol.
2. Yürütülebilir dosyayla aynı dizindeki `wintun.dll`.
3. Sistemin varsayılan arama sırası.

İlk iki adımın önce uygulanması, kötü amaçlı `PATH` girdilerinin DLL'yi yalın dosya adı üzerinden ele geçirmesini önlemek içindir; varsayılan aramadan tamamen kaçınmak gerektiğinde dağıtım, ortam değişkenini ayarlamalı veya DLL'yi yürütülebilir dosyanın yanına koymalıdır.

Aynı adlı bağdaştırıcı zaten varsa doğrudan açılır, yoksa oluşturulur; bağdaştırıcı GUID'si addan türetilir ve kimliği yeniden başlatmalardan sonra da değişmez.

Wintun'da her bağdaştırıcının yalnızca bir çift paylaşılan halkası vardır; bu nedenle `queue_cnt` ne olarak yapılandırılırsa yapılandırılsın yalnızca bir kuyruk açılır ve çok çekirdekli dağıtım, üst katmanda akış karmasına göre yapılır. Bir bağdaştırıcıda yalnızca bir oturuma izin verilir; aynı adlı bağdaştırıcı başka bir işlem tarafından açılmışsa `AlreadyExists` döndürülür.

### Paket alma

`WinTunQueue`, paketi alma halkasından alır, IPv6'yı ayrıştırıp filtreledikten sonra havuz paketine kopyalar ve ardından halka yuvasını hemen serbest bırakır.

Halka boş olduğunda oturumun read-wait olayı, yoklama iş parçacığını meşgul etmeden `hio`'nun IOCP bekleme paketi köprüsüne verilir. Eşitleme olayları bağlantı kesilmesi veya hata bildirmediğinden bekleme en fazla 1 saniye sürer; sonraki paket alma işlemi, kaybolan bağdaştırıcıyı `ERROR_HANDLE_EOF` hatasına dönüştürür ve işlem sonsuza kadar askıda kalmaz.

Tek paket alma işlemi en fazla 64 tur işler; böylece filtreleme fırtınasının bütün bir çekirdeği meşgul etmesi önlenir. Yalnızca o turda henüz paket alınmamışsa beklenir; paket alınmışsa hemen çağırana dönülür.

### Paket gönderme

Wintun'da segmentasyon veya sağlama toplamı boşaltma özelliği yoktur; göndermeden önce `wire_ready`, GSO süper paketlerini normal segmentlere ayırır ve sağlama toplamlarını eksiksiz hesaplar.

Ardından her paket için gönderme halkasında yuva ayrılır, yük kopyalanır ve paket gönderilir:

- Halka dolu olduğunda önce birkaç kez yürütme hakkı bırakılır; böylece bağdaştırıcı iş parçacığına halkayı boşaltacak zaman tanınır.
- Hâlâ doluysa kalan paketler sonraki tura bırakılır ve gönderilen paket sayısı döndürülür.
- Boş yüklü paketler doğrudan tüketilmiş sayılır.

Hata durumunda, o ana kadar gönderilmiş baştaki paketler grubun dışında tutulur; çağıran bu girdileri atarak yeniden denemenin yinelemeye yol açmasını önler.

### Denetim düzlemi

`WinTunCtl`, arabirim LUID'si üzerinden adreslenir; bağdaştırıcının yeniden adlandırılması, komutları başka bir arabirime yöneltmez.

Açılışta arabirim satırı şu şekilde ayarlanır:

- `DadTransmits = 0`; yeni oluşturulan adreslerin yinelenen adres algılamasını beklemesi gerekmez.
- Yönlendirici duyuruları ile yönetilen/durum bilgili yapılandırma kapatılır; böylece sistemin, tünelin sonradan sileceği adresleri eklemesi önlenir.
- `NlMtu`, yapılandırılan değeri kullanır.

Adres ve rota anlık görüntüleri açılışta çekirdekten alınan verilerle başlatılır; böylece aygıt yeniden açıldığında da işlemlerin idempotentliği korunur:

- Adres eklenirken adres zaten var ancak öneki farklıysa, mevcut satır okunur ve yeni önekle güncellenmesi sağlanır.
- Var olmayan bir adresin silinmesi başarılı sayılır.
- Rotalar arabirim, hedef öneki ve sonraki atlama ile adreslenir; yalnızca `MIB_IPPROTO_NETMGMT` türündeki on-link satırları kurulup silinir.
- Rota silme işleminde yalnızca anlık görüntüde kayıtlı hedef önekleri gönderilir; böylece `open` sonrasında başka işlemlerin oluşturduğu satırların yanlışlıkla silinmesi önlenir.
- Sistemin arabirim adresleri için otomatik oluşturduğu satırlar değiştirilmez veya silinmez.
- Windows iletme satırlarında tercih edilen kaynak alanı yoktur; `pref_src` yalnızca önbellek farkı hesabında kullanılır. Metric değeri, çakışan satırlarda istenen değer olarak geri yazılır.

## Kullanım

Varsayılan arama sırasını kullanarak açma:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL yolunu belirtme:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Yol mevcut değilse veya kitaplık yüklenemiyorsa LibLoad döndürülür.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Paket alma ve gönderme diğer arka uçlarla aynıdır:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## İzinler ve dağıtım

Wintun bağdaştırıcısı oluşturmak veya açmak, arabirimi ve IP Helper adreslerini/rotalarını yapılandırmak yönetici ayrıcalıkları gerektirir.

`wintun.dll`, programla birlikte dağıtılmalıdır; yükleme hatasında `Error::LibLoad`, giriş noktası eksikliğinde `Error::Symbol` döndürülür. Ayrıcalıklar yetersizse Win32 durumu `TunError::PermissionDenied` olarak eşlenir.

Crate kendi ayrıcalıklarını yükseltmez ve sürücü paketini kaldırmaz: Wintun sürücüsü makine düzeyinde paylaşılan bir kaynaktır ve dağıtımdan sorumlu tarafça yönetilir.

## Arabirim

### `itun_win::open`

Wintun'u varsayılan arama sırasıyla yükler, bağdaştırıcıyı açar veya oluşturur, oturumu başlatır ve `(WinTunCtl, Vec<WinTunQueue>)` döndürür. Yapılandırma geçersizse, geometri havuz bloklarına sığmıyorsa, kitaplık yüklenemiyorsa veya Win32 çağrısı başarısız olursa hata döndürür.

### `itun_win::open_with_dll`

`open` ile aynıdır, ancak DLL'yi açıkça belirtilen yoldan yükler; yol kullanılamıyorsa `LibLoad` döndürür.

### `DLL_ENV`

DLL yolunu geçersiz kılan ortam değişkeninin adı; değeri `ITUN_WINTUN_DLL`.

### `WinTunQueue`

`TunQueue<Batch = PktBatch>` uygular; `queue_idx` her zaman 0'dır. Alınan paketleri havuz paketlerine kopyalar; gönderilecek paketleri ise böldükten sonra paylaşılan halkaya yazar.

### `WinTunCtl`

`TunCtl` uygular; `name`, `if_idx`, `mtu`, `set_mtu`, adres ve rota ekleme/silme ile geri okuma işlevlerini sağlar. MTU, açılış değerinden yüksek olamaz; artık var olmayan bir adresin veya rotanın silinmesi başarılı sayılır.

## Bağımlılıklar

- [itun_trait](https://crates.io/crates/itun_trait): Kuyruk, denetim düzlemi ve adres türleri.
- [itun_pkt](https://crates.io/crates/itun_pkt): Havuz, IPv6 ayrıştırma ve `wire_ready` segmentasyonu.
- [hio](https://atomgit.com/net3/hio): `watch` özelliğiyle sağlanan IOCP bekleme paketi köprüsü.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun yükleme ve IP Helper çağrıları.

## Performans değerlendirmesi ayrıntıları

${ ./bench/detail.md }

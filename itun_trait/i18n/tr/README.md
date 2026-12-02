# itun_trait

Saf IPv6 sanal ağ kartının veri düzlemi ve kontrol düzlemi sözleşme katmanı.

Platform arka uçları, paket işleme motoru ve üst katman sanal ağlar yalnızca burada tanımlanan türler ve özelliklere bağımlıdır; bu sayede her katman yalnızca bir kez uygulanır ve alt katmanın Linux TUN, macOS `utun`, Wintun veya bellek simülasyon cihazı olduğunu bilmek zorunda değildir.

Bu crate cihaz, tampon veya çalışma zamanı tutmaz; sanal ağların karşı ucunu nasıl adresleyeceğini de belirlemez.

Tüm asenkron metodlar açık `use<..>` yakalama listesiyle birlikte çıplak `impl Future` döndürür; `dyn`, kutulanmış future veya `Send` kısıtı yoktur: çalışma zamanı çekirdekleri thread başına özel olarak tahsis eder, böylece future `!Send` ödünçleri boyunca tüm bölüme ait olabilir.

## Temel Yetenekler

### Kopyasız Paketler ve Toplular

`TunPkt` yükün önünde ve ardında birer yazılabilir alan saklar: kapsülleme başlığı, AEAD nonce ve kimlik doğrulama etiketi hepsi yerinde okunur/yazılır; yük baytları taşınmaz.

`TunBatch` paketleri geliş sırasına göre taşır ve alttaki vektörü yeniden kullanır; gönderim yolu `alloc_one`'u doğrudan çağırarak batch'e ait havuzdan tahsis eder, havuzun kendisine erişmez.

### Asenkron Kuyruklar

`TunQueue` toplu alım/satım sağlar. Alım, çağıranın ilettiği batch'e eklenir ve bu seferde eklenen paket sayısı döndürülür; `Ok(0)` şu an paket olmadığını belirtir. Alım future'ünün iptali batch'in değişmez kalmasını gerektirir, çünkü çalışma zamanı bunu durdurma sinyaliyle yarıştıracaktır.

Gönderim, cihazın aslında tükettiği baştaki girdi sayısını döndürür; kalan girdiler bir sonraki tura bırakılır. Arka uç aynı akıştaki paketleri birleştirebilir, bu nedenle bu sayı iletilen paket sayısından az olabilir. Gönderim hatası kısmi tüketimle sonuçlanmış olabilir; çağıran tüm batch'i atmak zorundadır, tekrar denememelidir, aksi takdirde mükerrer yayına neden olur.

### Kontrol Düzlemi

`TunCtl`, cihaz çekirdeğindeki senkron bir tutamdır; `CtlSink`, herhangi bir çekirdeğin tutabileceği asenkron bir gönderim noktasıdır; `CtlCmd`, ikisinin ortak komut setidir: adres ekleme/silme, rota ekleme/silme, tam tablo senkronizasyonu ve MTU ayarlama.

- Bir adres yalnızca bir önek saklar; silme, adres kimliğine göre uygulanır; girdi zaten yoksa başarı sayılır.
- Yönetilen bir varış öneği yalnızca bir rota saklar; silme kimliğe göre uygulanır, zaten yoksa yine başarı sayılır.
- Sistemin kendi oluşturduğu satırlar, snapshot tabanlı silme tarafından kaldırılmaz; sıradan ekleme/silme de sistem satırlarını değiştirmez.
- `sync_addr_li` ve `sync_route_li` tüm cihazın uzlaşmasını sağlar: adres veya varış öneğine göre karşılaştırır, yalnızca farkları iletir. Aynı adres birden fazla kez görülürse son yazarlık kazanır; önek değişikliği bir silme ile bir eklemedir.
- Rota karşılaştırmasında her iki taraf da `norm_route`'tan geçer. Varsayılan uygulama, varış öneğini ağ adresine maskelemeyi ve belirtilmemiş tercih edilen kaynağı `None`'a katlamayı sağlar; Linux ayrıca metric `0`'ı çekirdeğin varsayılan önceliği `1024`'e katlar, bu nedenle Linux'ta `metric: 0` varsayılan önceliği, joker'i değil, ifade eder. Uygulama idempotent olmalı ve `add_route`, `del_route`, `route_li` aynı formu kullanmalıdır.

### Kontrol Düzlemi Anlık Görüntüsü

`CtlCache`, bir cihazda kurulu adres ve rotaları saklar; böylece `TunCtl::addr_li` ve `TunCtl::route_li` her seferinde çekirdeği okumak zorunda kalmaz.

Yalnızca anlık görüntüyü ve kimlik kurallarını sürdürür; sistem çağrıları, errno idempotensi ve platformların normalleştirilmiş formları arka uca bırakılır:

- Bir adres yalnızca bir önek saklar; silme adres kimliğine göre uygulanır ve o adresin tüm önek formlarını temizler.
- Varsayılan olarak bir varış öneği yalnızca bir rota saklar; Linux'un yönetilen rotaları varış öneği + metric ile ayrılır; macOS, Windows ve simülasyon cihazları varış öneğine göre tekilleştirir.
- Çekirdek tam tablosuyla üstü yazıldığında yalnızca tam kopyalar kaldırılır; bu nedenle çekirdekte aynı varışa ait birden fazla metric'e sahip rotalar, arka uç eski satırları silene kadar görünür kalır.
- Adres silindikten sonra, ona çakılı rota yalnızca tercih edilen kaynağı temizler; satırın kendisi korunur.

### Sanal Ağ Ömür Döngüsü

`Vnet`, bağlama, paket alma, paket gönderme anketi ve koparma olmak üzere dört aşamayı belirler. Kontrol tutamacı her çağrıda iletilir, ağda saklanmaz; böylece ağ, cihaz ömründen uzun tutamaciler tutamaz.

`VnetSpec`'in bildirdiği başlık rezerve, kuyruk rezerve ve MTU, `TunCfg` yapılandırma değerlerine eşit veya daha küçük olmalıdır. Paket alma tamponunun geometrisi cihaz tarafından belirlenir; `run_pinned`, cihaz açılmadan önce daha geniş beyanları reddeder; `serve_local` karşılaştırılacak `TunCfg`'a sahip değildir, sorumluluk çağırandadır.

### Paket Tanımı ve Adres Türleri

`PktMeta`, 16 baytı geçmeyecek şekilde sabittir; akış özetini, `NetId`'i, GSO segment boyutunu, karo değerini ve durumunu taşır. GSO paketleri üç duruma ayrılır: offload yok ve karo tamamlanmış, offload yok ama karo bekliyor, segmentasyon offload var; offload varken karo yuvası offload türünden türetilir, `needs_csum` artık yetkin değildir.

`Ipv6Cidr`, oluşturulmadaki host bitlerini korur; çünkü adres beyanları çekirdeğe olduğu gibi iletilmelidir; yalnızca `network` ve `Ipv6Route::masked`, maskelemiş ağ adresini kimlik olarak kabul eder. `is_claimable` yalnızca adresi kontrol eder; bağlantı lokal, çoklu yayın, döngü ve atamasız adresleri reddeder; önek uzunluğu çağıran tarafından belirlenir, arka uç bu beyanlara tutarlı olarak `NotSupported` döndürür.

`Ipv6Route`'in `pref_src` alanı Linux ve macOS'ta etkin, Windows'ın ileri yönlendirme satırında bu alan yoktur, yalnızca önbellek farklarına katılır; `metric` Linux ve Windows'ta etkin, macOS rota mesajında bu alan yoktur, benzer şekilde yalnızca önbellek farklarına katılır.

`TunCfg` varsayılanları, tek kuyruklu bir IPv6 kartını doğrudan açmaya yeterlidir: MTU 1500, başlık rezerve 128 bayt, kuyruk rezerve 32 bayt, bağlantı lokal ve çoklu yayın gürültüsünü filtrele, `vnet_hdr` etkin. İsim 15 bayta kadar harf, rakam, `_`, `-`, `.` ile sınırlıdır ve nokta veya boşlukla sonlanamaz.

## Minimal Uygulama

Sadece gelen paket batch'ini temizleyen bir ağ uygulayın ve bağlanırken bir adres beyan edin:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Bağlanırken sanal IPv6 adresi yazar; hata bu çalışmayı sonlandırır.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batch yeniden kullanılır; ağ paketleri korumak istiyorsa kendisi kopyalamalıdır.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Gönderilecek paket yoksa 0 döner; gönderim yolu bir sonraki cihaz olayına kadar bekleyip tekrar anket eder.
    Ok(0)
  }
}
```

## Arayüz

### `Vnet`

Ağ ömür döngüsünün tek giriş noktası. `on_attach` ve `on_detach` varsayılan olarak başarılıdır; `on_tun_rx` ve `poll_tun_tx` zorunludur. Çalışma zamanı, paket alma ve `poll_tun_tx`'i eş zamanlı anket eder; paket alma önce tamamlanırsa gönderim future'ü atılır; bu nedenle ağ paketleri önceden batch'e koyabilir, ancak batch'e konan her paket tek başına gönderilebilir olmalıdır.

### `VnetSpec`

Ağın ihtiyaç duyduğu başlık rezerve, kuyruk rezerve ve maksimum paket boyutunu beyan eder. Varsayılanlar `TunCfg` ile aynıdır.

### `TunQueue`

Cihaz kuyruğu. `recv_batch` yalnızca paket bekleme aşamasında iptal edilebilir; `send_batch` iptal güvenliği garanti edilmez, yalnızca cihaz sökülürken atılır.

### `TunCtl`

Senkron kontrol tutamacı. `apply_cmd`, `CtlCmd`'yi ilgili yönteme yönlendirir; `sync_addr_li` ve `sync_route_li` en az farkı uzlaştırır; `norm_route`, cihazın rotayı saklama biçimini tanımlar.

### `CtlSink`

Asenkron kontrol gönderim noktası. `submit` bir komut gönderir ve cihaz uyguladıktan sonra tamamlanır; diğer yöntemler, `TunCtl`'deki eş adlı işlemlerin kısayol sarmalayıcılarıdır. Tam tablo senkronizasyonu da tüm cihazı uzlaştırır; birden fazla ağ bir cihazı paylaşıyorsa ekleme/silme tek tek yapılmalıdır.

### `CtlCache`

Arka uçların ortak adres ve rota anlık görüntüsü. `addr_li` / `route_li`, sıralanmış ve tekilleştirilmiş salt-okunur listeler döndürür; `replace_addr_li` / `replace_route_li` çekirdek tam tablosuyla üstü yazar; `record_addr` / `forget_addr` adres kimliğine göre bir önek formu sürdürür, `addr` o adresin ilk formunu alır, `contains_addr` tam formun varlığını kontrol eder; `record_route` / `forget_route` varış öneğine göre bir rota sürdürür, `record_route_at` / `forget_route_at` Linux'un varış öneği + metric ile sürdürmesi içindir; `route_other_metric` aynı varışa ait diğer metric'lere sahip eski satırları bulur; `clear_pref_src` adres silindikten sonra çakılı rotanın tercih edilen kaynağını temizler. Sistem çağrıları ve errno işleme bu türün dışındadır.

### `CtlCmd`

Kontrol komut enum'ı: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Tek paketin baş/kuyruk yerinde düzenleme arayüzü. Her işlem ya başarılı olur ya da paketi değiştirmez: rezerve yetersizse `false` veya `None` döner, yük kırpılmaz.

### `TunBatch`

Sıralı batch kapsayıcısı: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front`, cihazın zaten almış olduğu ön paketleri kaldırmak için kullanılır.

### `TunCfg`

Cihaz yapılandırması. `validate`, açmadan önce minimum MTU, sıfırdan farklı kuyruk sayısı ve arayüz adı geçerliliğini kontrol eder; platform, bu türün kabul ettiği bir değeri yine de reddedebilir, bildirimi ilgili arka uç yapar.

### `Ipv6Cidr`

Adres + önek uzunluğu. `FromStr` desteklenir: çıplak adres `/128` olarak çözümlenir, `addr/prefix` ilgili öneğe çözümlenir; önek 128'i aşarsa `InvalidCidr` döner. `is_claimable` adresin beyan edilebilir olup olmadığını belirler.

### `Ipv6Route`

Varış öneği, tercih edilen kaynak ve metric. `masked`, varışı ağ adresine maskelemeyi ve belirtilmemiş tercih edilen kaynağı `None`'a katlamayı sağlar.

### `NetId`

Sanal ağ kimliği, paketle birlikte `PktMeta`'ya girer; yönlendirici yükün tekrar çözümlenmesine gerek kalmadan ağları ayırt eder.

### `TunError`

Sözleşme ortak hatası. Arka uç, işletim sistemi hatalarını `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` gibi anlamsal varyantlara eşler; sınıflandırılamayan hatalar `Io` olarak korunur.

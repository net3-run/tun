# itun_pkt

Saf IPv6 sanal ağ kartları için paket havuzu, başlık ayrıştırma, gürültü filtreleme, kontrol toplamı ve GRO/GSO motoru.

Platform arka uçları paketi alma ve gönderme için bunu kullanır; sanal ağlar kapsülleme ve segmentasyon için bunu kullanır. Her iki taraf aynı tampon geometrisini paylaşarak sıcak yolda yük taşıma veya sıfırlama yapmaz.

[hio_buf](https://crates.io/crates/hio_buf) üzerine kurulu, sayfa hizalı bloklarda kademe kademe atama yapan tek çekirdekli bellek havuzu.

## Performans Değerlendirmesi

${ ./bench.md }

## Çekirdek Yetenekler

### Sıfırlama İstemeyen Tampon

`PktPool`, `hio_buf::BufPool`'u paketlerin ihtiyaç duyduğu dört boyut kademesine daraltır ve tek bir `alloc_one` çağrısıyla atamayı tamamlar.

`PktBuf`, yükün başlangıcını, uzunluğunu ve başlatılmış aralığı `init_lo..init_hi` kaydeder. Yeni bloklar sıfırlanmaz; yalnızca API başlatılmamış baytları `&[u8]` olarak açığa çıkarmak zorunda olduğunda ilgili sınırlar doldurulur, bu sayede paket alma yolu hiçbir sıfırlama trafiği üretmez.

Baş ve kuyruk rezervleri her ikisi de işaretçi kaymasıdır: `push_head` / `pull_head`, `push_tail` / `pull_tail` düzenlemeleri yükü taşımaz; `spare_head_mut` ve `spare_tail_mut`, commit öncesi doğrudan rezerv alana yazar.

Varsayılan baş rezervi 128 bayt, kuyruk rezervi 32 bayt; bir çapta 64 yuva önceden atanır. `block_byte`, verilen geometrinin düştüğü havuz bloğu boyutunu döndürür; `block_cap`, aynı bloğun baş/kuyruk rezervleri düşüldükten sonraki yük kapasitesini döndürür; `cfg_fits_block`, paket alma geometrisinin en büyük havuz bloğuna sığıp sığmadığını (IPv6 sabit uzunluklu başlık dahil) değerlendirir; `max_block_byte`, havuz bloğu üst sınırını verir.

### Ayrıştırma ve Filtreleme

`Ipv6View::parse`, sabit uzunluklu IPv6 başlığa tek bir sınır denetimi yapar ve başlıkta bildirilen yük uzunluğuna göre görünümü kısaltır; sürüm 6 değilse veya bildirilen uzunluk tamponu aşarsa `None` döner.

`flow_hash` yalnızca tek bir pakette değişmeyen alanları özetler: akım etiketi, kaynak/amaç adresleri, sonraki başlık ve sabit uzunluklu başlığın hemen ardındaki TCP/UDP/SCTP portları. Yük uzunluğu, trafik sınıfı ve sıçrama sayısı dahil edilmez; dolayısıyla aynı akıma ait farklı boyutlardaki paketler aynı kuyruğa düşer.

Port okuma, taşıma katmanı başlığının sabit başlığa hemen bitişik olmasını gerektirir; genişletilmiş başlıklar mevcutken `src_port` ve `dst_port` `None` döner, başlık gezinme yapılmaz.

`should_keep`, yalnızca amaç adresine göre filtreler; çünkü amaç adresi paketin bu host'a yönlendirilip yönlendirilmeyeceğini belirler. `FilterCfg::strict`, hem `fe80::/10` hem de `ff00::/8`'i atar; IPv6 olmayan paketler her zaman atılır.

### Akım Kimliği

`FlowKey`, GRO ve mux arasında ortak akım kimliğidir. `FlowKey::new(src, dst)`, iki `u128` adresle yalnızca adres çifti içeren bir anahtar oluşturur; `addr_hash`, adres çiftinin özetini döndürür ve mux akım önbelleği bunu grup seçimi için kullanır. Alanlar iç uygulama ayrıntısıdır, herkese açık API'de yer almaz.

### Kontrol Toplamı

Kontrol toplamı uygulaması, RFC 1071'e uygun olarak yerel uç düzeninde 32 bitlik kelimeleri 8 paralel `u64` birikim kanalında toplar, ardından 16 bite katlar; bu, uzun bağımlılık zincirlerinden kaçınmayı ve otomatik vektörleştirmeyi kolaylaştırır.

- `inet_csum`, bir bayt aralığını çağıranın sağladığı başlangıç toplamına ekler.
- `ipv6_pseudo_sum`, IPv6 sahte başlığını toplar; `compute_partial_csum`, ofload cihazlarının doğrudan devam edebileceği kısmi toplamı döndürür.
- `fill_l4_csum`, sabit uzunluklu IPv6 başlıklı TCP/UDP paketlerini kabul eder; kontrol toplamı alanını yerinde sıfırlar ve tam değeri yazar. Başlık kısılmışsa, uzunluk alanları iç tutarsızlıksa veya protokol desteklenmiyorsa `false` döner ve paketi değiştirmez.
- Hesaplanan sonuç 0 olduğunda `0xffff` yazılır; karşı tarafın sıfır alanı "kontrol toplamı devre dışı" olarak yorumlaması önlenir.

### Alım Agregasyonu

`GroTable::coalesce`, bir çat içinde altılı (NetId dahil) türe göre aynı akımın segmentlerini doğrusal olarak birleştirir, hayatta kalan paketlerin orijinal sırasını korur ve birleştirilen segment sayısını döndürür.

Yalnızca veri taşıyan TCP ACK segmentleri birleştirilir; el sıkışma, koparma ve diğer bayrakları taşıyan segmentler katılmaz. UDP varsayılan olarak birleştirilmez; `coalesce_with(batch, true)` etkinleştirir ve UDP segmentasyon ofload'u müzakere edilmiş gönderim yolları için kullanılır.

Agregasyon, IPv6 16 bit yük uzunluğu sınırı ve havuz bloğu sınırına uyar: sınır aşıldığında mevcut agregasyon sona erer ve sonraki segmentler yeni bir agregasyon başı olur. Değiştirilen her agregasyon, çat sonunda taşıma katmanı kontrol toplamını yalnızca bir kez yeniden hesaplar; değiştirilmemiş paketler orijinal kontrol toplamını korur.

`UDP_GSO_SEG_MAX`, çekirdeğin tek bir UDP GSO süper paketinde kabul ettiği segment üst sınırını belirtir (eski çekirdeklerde 64'tür); gönderim tarafındaki agregasyon bu sınırı aşmamalıdır.

### Gönderim Segmentasyonu

`gso_split`, bir TCP/UDP süper paketini `PktMeta::gso_size`'ye göre bölerek çıktı çatına ekler; son segment kalan baytları alır. Her segment kaynak paketin `net_id` ve `flow_hash` değerlerini devralır ve GSO betikliğini temizler. `gso_split_with`, segment başına özel baş/kuyruk rezervi belirtmeye olanak tanır; kuyruklar kendi geometri sözlemelerini bu yolla karşılar.

`GSO_SEG_MAX`, tek açılımdaki segment sayısını sınırlar; çok küçük bir `gso_size`'in tek paketi on binlerce atamaya şişirmesini önler. Sıfır yük süper paketi yine de tek sıradan paket üretir. TCP segmentasyonu sıra numarasını artırır ve `FIN`/`PSH` yalnızca son segmentte korunur; ilk segment `CWR`'ı korur.

Segmentasyon başarısız olduğunda, çıktı çatına eklenmiş olan başlangıç segmentleri hâlâ var olur; çağıran bu çatı geri almalı veya atmalı, yarım kalan ürünü hattı bırakmamalıdır.

`wire_ready`, çatın tamamını ofload'suz cihazların doğrudan gönderebileceği forma dönüştürür: süper paketler orijinal sırada segmentlerle değiştirilir, bekleyen kontrol toplamları yerinde tamamlanır. Dönüştürülemeyen paketler çatın tamamının başarısız olması yerine çatdan çıkarılır; çünkü kalan her paket olduğu gibi hatta gönderilebilmelidir. Çatda ofload paketi yoksa yalnızca paket başına bir kez betik denetimi yapılır, veriye dokunulmaz.

### Test Araçları

`test-util` özelliği, kontrol toplamı doğruluğu olan `udp6`, `udp6_flow`, `tcp6` paket oluşturucularını ve adres/port değişimi ile kontrol toplamı yeniden hesaplama yapan `echo_swap`'ı sunar; testler, örnekler ve referans test suite'leri tarafından paylaşılmak üzere tasarlanmıştır.

## Kullanım

Aşağıdaki akış `examples/pkt_pool.rs` ile tutarlıdır: havuzdan bir paket atayın, IPv6/UDP yükü yazın, başlığı ayrıştırın, ardından kontrol toplamını tamamlayın.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("IPv6 paketi değil")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Kontrol toplamı alanı sıfırdı; fill_l4_csum bunu yerinde tamamlar.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Kontrol toplamı hesaplaması başarısız".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Arayüz

### `PktPool::alloc_one`

`headroom + tailroom + cap` değerine göre en küçük uygun boyut kademesi seçilir ve boş bir paket atanır. Üçü de sıfırsa, toplama taşarsa veya hiçbir kademe sığdıramıyorsa `NoSpace` döner. Boyut kademesi istenenden büyük olabilir; fazla kısım kuyruk rezervine eklenir.

### `PktBuf::rx_buf_mut`

`head - prefix`'ten blok sonuna kadar yazılabilir bir pencere döndürür; baytlar "başlatılmamış olabilir" durumunda kalır. Arka uç, çekirdek okuma işaretçisini doğrudan bu pencereye yerleştirir, önceden sıfırlama yapmaz.

### `PktBuf::commit_rx`

Alma çağrısı döndüğünde, fiilen yazılan `total` bayt yük olarak onaylanır ve başlangıç `prefix` kadar ileri taşınır. Bu bir `unsafe` yöntemdir: `true` döndüğünde, çekirdek bu pencerenin ilk `total` baytını başlatmış olmalıdır.

### `PktBuf::put_payload`

Bir bayt aralığını yükün sonuna ekler; hedef bölgeye önceden sıfırlama yapmadan doğrudan yazar. Yetersiz alanda `false` döner ve paket değişmeden kalır.

### `PktBatch`

`new` bir çat kadar yuva önceden atar; `with_capacity` kapasiteyi özelleştirir. `drain` ve `drain_prefix`, altta yatan vektörü koruyup elemanları boşaltır; `retain`, koşulu sağlayan paketleri yerinde tutar. Çat aynı zamanda `TunBatch` uygular; bu nedenle `alloc_one`, ait olduğu havuzdan doğrudan atama yapabilir.

### `Ipv6View::parse`

Sabit uzunluklu IPv6 başlığını ayrıştırır ve bildirilen yük uzunluğunu doğrular. Dönen görünüm paketin önekini ödünç alır; sonraki okuma/yazım ödünçmeyi mümkün olan en kısa sürede sonlandırmalıdır.

### `Ipv6View::should_keep`

Amaç adresine göre paketi koruyup korumayacağını belirler. Bağımsız `should_keep(pkt, cfg)` ile eşdeğerdir; ikincisi yalnızca ayrıştırma ile denetimin birleşimidir.

### `Ipv6View::flow_hash`

Kuyruk seçimi ve akım yakın kalıcılığını korumak için akım özetini döndürür. Genişletilmiş başlıklar hata vermez; yalnızca port kısmı okunamaz olarak işlenir.

### `FlowKey`

GRO ve mux arasında ortak akım kimliği. `FlowKey::new(src, dst)`, iki `u128` adresle yalnızca adres çifti içeren bir anahtar oluşturur; `addr_hash`, adres çiftinin özetini döndürür ve mux akım önbelleği bunu vana ataması için kullanır. Alanlar iç uygulamadır, herkese açık arayüzde yer almaz.

### `fill_l4_csum`

Sabit uzunluklu IPv6 başlıklı TCP/UDP paketleri için kontrol toplamını tamamlar. Yalnızca bu crate'in tam olarak kodunu çözebildiği taşıma katmanı başlıklarını kabul eder; diğer protokoller veya bozuk paketler için `false` döner.

### `GroTable::coalesce`

Yerinde birleştirir ve birleştirme sayısını döndürür. `coalesce_with(batch, udp)`, UDP birleştirme kontrolünü sağlar; UDP segmentasyon ofload'u müzakere edilmemiş gönderim yolları `false` geçmelidir.

### `gso_split` / `gso_split_with`

Süper paketleri betiklerine göre böler ve çıktı çatına ekler. Varsayılan olarak 128/32 bayt rezerv kullanılır; kuyruk farklı bir geometri sözlemişse `gso_split_with` kullanılmalıdır.

### `GSO_SEG_MAX`

Tek `gso_split` açılımındaki segment üst sınırı, sabit olarak 2048'dir.

### `wire_ready`

Çattaki GSO taşıyan veya kontrol toplamı bekleyen tüm paketleri, doğrudan hatta gönderilebilir sıradan paketlere dönüştürür. Ofload paketi yoksa maliyet yalnızca paket başına bir kez betik denetimidir.

### Kontrol Toplamı Yardımcı Fonksiyonları

- `inet_csum(data, initial)`: Bir bayt aralığını RFC 1071'e uygun olarak çağıranın 64 bitlik başlangıç toplamına ekler.
- `csum_fold(acc)`: 64 bitlik biriktiriciyi 16 bitlik ones complement toplamına katlar.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6 sahte başlığının kısmi toplamı.
- `compute_partial_csum(...)`: Ofload cihazlarının doğrudan devam edebileceği kontrol toplamı başlangıç değerini döndürür.

### Protokol Sabitleri

`IPV6_HDR_LEN` 40'tür; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` sırasıyla 6, 17, 58'dir; paket inşası ve ayrıştırma kararlarında kullanılır.

### Geometri ve Filtreleme Yardımcı Fonksiyonları

- `block_byte(headroom, tailroom, mtu)`: Bu geometrinin düştüğü havuz bloğu bayt sayısını döndürür; sığmıyorsa `None` döner.
- `block_cap(headroom, tailroom, mtu)`: Havuz bloğundan baş/kuyruk rezervleri düşüldükten sonraki yük kapasitesini döndürür; sığmıyorsa `None` döner.
- `cfg_fits_block(headroom, tailroom, mtu)`: Paket alma geometrisinin en büyük havuz bloğuna sığıp sığmadığını değerlendirir; IPv6 sabit uzunluklu başlık hesaba katılmıştır.
- `max_block_byte()`: Havuz bloğu üst sınırı.
- `should_keep(pkt, cfg)`: Bir paketin ayrıştırıp korunup korunmaması gerektiğini belirler; `FilterCfg::strict()`, bağlantı yerel ve çok yayına amaç adreslerini atar.

### Test Paket Oluşturucuları

`test-util` özelliği `udp6`, `udp6_flow`, `tcp6` ve `echo_swap` dışa aktarır. Bunlar kontrol toplamı doğruluğu olan paketler üretir; testler, örnekler ve referans suite'ler tarafından yeniden kullanım içindir, derleme yapımlarına girmez.

## Bağımlılıklar

- [itun_trait](https://crates.io/crates/itun_trait): Paket ve çat sözleşmeleri, `PktMeta` ve `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): Sayfa hizalı blok havuzu ve boyut kademeleri.
- [ihash](https://crates.io/crates/ihash): Akım özetleme.

## Performans Değerlendirmesi Detayları

${ ./bench/detail.md }

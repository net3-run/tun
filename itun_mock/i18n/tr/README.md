# itun_mock

İmtiyazsız çift yönlü sanal ağ kartı simülatörü.

Bellek içinde iki sanal bağlantıyı eşleştirir; yönetici yetkisi, çekirdek sürücüsü veya gerçek cihaz gerektirmeden paket alma, filtreleme, dağıtım, ters baskı ve kontrol düzlemi iş akışlarının tamamını çalıştırır.

Birim testler, örnekler ve benchmark setleri için uygundur; Miri altında da çalıştırılabilir.

## Çekirdek Özellikler

### Eşleşik Uç Noktalar

`MockTunPair::new` iki ucu `TunCfg`'ye göre oluşturur. Her ucun bağımsız bir kontrol düzlemi ve `queue_cnt` kuyruğu vardır; ad boşsa uçlar sırasıyla `mock0` ve `mock1` olarak adlandırılır, ad yapılandırılmışsa her iki uç aynı adı paylaşır çünkü aynı sanal bağlantıyı tanımlarlar.

Kuyruklar `Rc<RefCell<..>>` tabanlıdır, tüm nesne `!Send`'tir; değiştirdiği tek iş parçacıklı çalışma zamanıyla tutarlı biçimde, onu oluşturan iş parçacığında kalmalıdır.

### Veri Düzlemi

Bir uca gönderilen paketler önce o ucun kendi gürültü ve MTU filtrelemesinden geçer, ardından IPv6 beşli demet karmasıyla karşı uctaki bir kuyruğa yönlendirilir; gerçek çok kuyruklu ağ kartlarının RSS davranışını simüle eder.

Havuz blokları uçlar arasında doğrudan devredilir; gidiş-dönüşte yalnızca bir işaretçi taşınır, yük baytları kopyalanmaz; bir bloğun son tutucusu serbest bıraktığında blok orijinal havuzuna döner.

Her kuyruk en fazla `QUEUE_CAP` (64) paket tutar:

- `send_batch` yalnızca sığabilen ve sırayla yönlendirilen öneki kabul eder; ilk paket bile sığmıyorsa 0 döner, kalanlar partide bırakılır.
- `recv_batch` boş bir kuyrukta askıya alınır; karşı uç yazıp uyandıranaya kadar bekler, ters baskı ve iptal güvenliği doğrulamasında kullanılabilir.

Gönderim ve alma taraflarının ikisinde de gürültü ile MTU aşımı filtrelemesi yapılır; gerçek arka uçlar yalnızca alma tarafında filtreler, mock daha katıdır.

Paket alma, göndericinin `PktMeta`'sını doğrudan yeniden kullanır; `net_id` ve GSO betimleyicileri dahil, gerçek cihazda betimleyici yeniden oluşturmasını simüle etmez. Cihazlar arası meta veriye bağımlı testler yalnızca mock için geçerlidir.

Her taraftaki kuyruk sayısı `queue_cnt` ile kesin olarak eşittir; bu nedenle çok kuyruklu dağıtım test vakaları yalnızca Linux'u temsil eder; macOS ve Windows'un gerçek arka uçları yalnızca tek kuyruk açar.

### Kontrol Düzlemi

`MockTunCtl` MTU, sanal IPv6 adresleri ve yönlendirme tablosunu bellek içinde sürdürür; dinamik kontrol etkilerinin gerçek zamanlı geri okunarak doğrulanmasına olanak tanır. Semantik gerçek arka uçlarla hizalıdır:

- Bir adres bir önek, bir hedef önek bir yönlendirme yolu; silme kimlik bazında geçerli olur.
- Bağlantı yerel, çok yayın, döngü ve tanımlanmamış adresler `NotSupported` döndürür.
- Bir adres silindiğinde sabitlenmiş yönlendirmelerin tercih edilen kaynağı temizlenir.
- `add_route` yalnızca metric farklıysa satırı değiştirir; Linux ve Windows ile tutarlıdır; macOS eski satırı korur, metric değiştirmek için `sync_route_li` üzerinden bir silme ve bir ekleme gerekir.
- `del_route` hedef öneke göre siler; macOS ve Windows ile tutarlıdır; Linux hedef + metric'e göre ve yalnızca anlık görüntü satırını siler.
- Önek değişikliği tercih edilen kaynağı temizlemez; macOS ve Windows ile tutarlıdır; Linux temizler.
- `norm_route` Linux'a uygun olarak metric `0`'ı `1024`'e dönüştürür.

Mock, Linux'un metric dönüşüm kuralını benimseyerek aynı ifadenin üç arka uçta karşılaştırmada tutarlı olmasını sağlar; `del_addr` sabitlenmiş yönlendirmelerin tercih edilen kaynağını temizler, Linux ve macOS ile tutarlıdır. Katı Linux yönlendirme silme semantiği gerektiren durumlarda, mux testlerindeki cihaz mock'unu kullanın.

Açılışta `vnet_hdr`'nin 10 baytlık başlık ayırması ve kuyruk sayısı üst sınırı 256 doğrulanır; Linux ile tutarlıdır. `set_mtu`, IPv6 minimumunun altında veya açılış MTU'sunun üstündeki değerleri reddeder: paket alma penceresi açılışta belirlenmiştir, gerçek cihazda olduğu gibi yalnızca yeniden açılarak genişletilebilir.

## Kullanım

Aşağıdaki iş akışı `examples/pair_echo.rs` ile tutarlıdır: bir uca adres eklenir, diğer uçtan bir IPv6/UDP paketi gönderilir, ardından karşı uçta alınır ve kontrol düzlemi geri okunur.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Bir IPv6/UDP paketi oluşturur; sanal cihaz yalnızca IPv6 başlığına göre filtreler ve dağıtır.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // Karşı uç IPv6 beşli demet karmasıyla yönlendirir; tek kuyrukta bu kuyruğa düşmesi kaçınılmazdır.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Gönderilen {sent} paket, alınan {got} paket, ilk yük {} bayt",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, Adres={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Arayüz

### `MockTunPair::new`

Yapılandırmaya göre iki ucu oluşturur. Yapılandırma geçersizse, paket alma geometrisi havuz blokları içinde sığmıyorsa, `vnet_hdr` başlık ayırması 10 baytdan azsa veya kuyruk sayısı 0 ya da 256'yı aşıyorsa hata döndürür; yarım kalmış nesne bırakmaz.

### `MockSide`

Bir ucun iki herkese açık alanı: `ctl` kontrol düzlemi, `queue_li` `queue_idx`'e göre sıralanmış kuyruklardır.

### `MockTunQueue::rx_len`

Bu kuyruktaki şu an bekleyen paket sayısını döndürür. Testler `recv_batch` askıya alınmadan önce kuyruğun boş olmadığını doğrulayabilir.

### `QUEUE_CAP`

Tek bir paket alma kuyruğunun kapasitesi, sabit olarak 64'tür.

### `MockTunCtl`

`TunCtl`'yi uygular; `name`, `if_idx`, `mtu`, `set_mtu`, adres ve yönlendirme ekleme/silme/geri okuma ile `norm_route` sağlar. Ekleme ve silmeler tümleşiktir; `sync_addr_li` ve `sync_route_li` özel durum gerektirmeden yakınsar.

## Bağımlılıklar

- [itun_trait](https://crates.io/crates/itun_trait): cihaz, kuyruk, kontrol düzlemi ve sanal ağ sözleşmeleri.
- [itun_pkt](https://crates.io/crates/itun_pkt): havuz blokları, IPv6 ayrıştırma ve gürültü filtrelemesi.
- [hio](https://atomgit.com/net3/hio): `sync` özelliği tarafından sağlanan tek iş parçacıklı uyandırma ilkesi.

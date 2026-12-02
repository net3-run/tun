# itun_mux

Birden çok bağımsız sanal ağın aynı TUN cihazını ortak kullanmasını sağlar.

Kontrol düzlemi, önce her ağın adres ve yönlendirme öneklerinin birbirini örtmediğini kanıtlar, ardından her değişikliği en küçük artıma indirger; veri düzlemi, hedef adresin en uzun önekle eşleşmesine göre trafiği yönlendirir ve sınırlı akış önbelleği ile doğrulanmış akışları ilgili ağına sabitler.

Aynı ana makinede birden çok örtü ağı çalıştırıp tüm trafiğin tek bir sanal ağ kartı ve çekirdeğe sabitlenmiş bir alım-gönderme döngüsünü paylaşması gerektiği senaryolarda kullanılır.

## Performans Değerlendirmesi

${ ./bench.md }

## Temel Yetenekler

### Karşılıklı Dışlama Bildirimi

`MuxClaim`, bir ağın kullanacağı yerel adresleri, yönlendirmeleri ve MTU'yu tanımlar. Her iki taraftaki listeler de küme olarak ele alınır: sıralama, kopya giderme yapıldıktan sonra karşılaştırma yapılır; çağıran tarafın verdiği sıra artımı etkilemez.

Aynı bildirim içinde aynı adres için yalnızca en geniş önek saklanır, aynı hedef öneki için yalnızca en düşük metrik tutulur; bu, çekirdeğin nihayetinde sakladığı girdilerle tutarlıdır.

`ClaimTable::upsert`, önce tüm doğrulamaları yapar, ardından tek seferde işler:

- Adres bildirilebilir olmalıdır; bağlantı yerel, çoklu yayın, döngü ve atanmamış adresler `NotSupported` döner.
- Yönlendirmenin birincil kaynağı bu ağına ait bir adres olmalıdır, aksi takdirde `Conflict` döner. Çekirdek, adres yok olduğunda yönlendirmenin birincil kaynağını çözer; başka bir ağın bu adresi kaldırması, bu bildirimi cihaza kalıcı olarak geç yapar ve hiçbir sonraki artım bunu düzeltemez.
- Yeni bildirim, diğer ağların adres ve yönlendirme önekleriyle örtüşmemelidir, aksi takdirde `Conflict` döner; reddedilen bildirim yarım kalmaz.

Adresin öneki değiştirildiğinde, onu sabitleyen yönlendirmelerle birlikte yeniden yazılır, böylece birincil kaynak adres geri yüklendikten sonra yeniden etkinleşir; adres kalıcı olarak kaldırıldığında, o ağına ait onu sabitleyen yönlendirmeler birincil kaynağı temizler.

### Minimal Artım ve Hata Düzeltme

`MuxDelta`, yalnızca gerçekten değişen girdileri taşır: adres eklenmesi/silinmesi, yönlendirme eklenmesi/silinmesi, yeni minimal MTU ya da "MTU bildiren son ağ ayrılmış" işareti.

`ClaimTable::sync_ctl`, artımı eşzamanlı cihaz tutamacına geri sarar; üçüncü parametre, cihazın açılış anındaki MTU'südür: MTU bildiren son ağ ayrıldığında bu değerle geri yükleme yapılır.

- Geri sarmadan önce, artımın hâlâ mevcut tabloya (paylaşılan MTU dahil) karşılık gelip gelmediği doğrulanır. Bu arada yeni bir bildirim artım üretmişse, eski artım `Superseded` döner ve cihazı eski duruma geri çevirmez.
- Adresler ve yönlendirmeler önce uygulanır, MTU en sona bırakılır; cihaz bir MTU'yu reddettiğinde, aynı artımdaki adresler ve yönlendirmeler de bloke edilmez.
- Silme, eklemeden önce yapılır; adres kısa süreliğine iki kez görünmez. Cihazda eşleşen girdiler atlanır, bu nedenle aynı artımın yeniden oynatılması idempotenttir.
- Adres silme, onu sabitleyen yönlendirmelerin birincil kaynağını temizler; bu yüzden yönlendirme anlık görüntüsü adres aşamasından sonra okunur, böylece sonraki ekleme o satırı yeniden yazabilir.

Herhangi bir adımda hata oluşursa tablo onarım bekleyen olarak işaretlenir. Sonraki bildirim değişikliği, mevcut tüm girdileri yeniden bildirir ve başarısız artımda tamamlanmamış silmeleri telafi eder; aksi halde kaldırılmış ağına ait adres veya yönlendirmeler cihaza kalıcı olarak kalır.

`ClaimTable::submit`, eşzamansız `CtlSink` üzerinden gönderir; aynı tazelik doğrulaması ve hata kayıt mekanizmasını yeniden kullanır. `MuxDelta::submit`, tablo kullanılamadığında ham gönderim girişidir: cihaz anlık görüntüsüyle karşılaştırma yapamaz veya artımın hâlâ güncel olup olmadığını doğrulayamaz; yalnızca `ClaimTable`'e erişilemeyen yerlerde uygundur.

### Sıfır Kilitlemeli Yönlendirme

`MuxRouter`, önek uzunluğuna göre hash kovalarını oluşturur; en uzun önekt en kısana doğru sorgular. Aynı akışın kaynak adresi hedef önekin içinde değilse, eşleşen ağına da ait olmalıdır.

Hem alım hem gönderim yolu kilit almaz, atomik değişkene dokunmaz, paket başına yığın ayırımı yapmaz, ara geçici parti üzerinden geçmez:

- `dispatch_rx`, hedef adrese göre ağ seçer, kaynak adresin aidiyetini doğrular, `PktMeta::net_id`'ye yazar ve ardından paketleri orijinal sırayla geri çağırmaya iletir.
- `collect_tx`, yalnızca hedef adresin gönderim ağına ait olduğunu doğrular. Sanal ağlar, cihaz tutamacını tutan aynı süreç içi koddur; kaynak adresi taklidi bu katmanda savunulacak bir sınırlama değildir; yalnızca hedefi denetlemek, ağların bağlantı yerel kaynak adreslerini yasal olarak kullanmasına da izin verir.

`FlowCache`, `itun_pkt::FlowKey` adres çiftini anahtar olarak kullanır, `addr_hash` ile grup seçer, 4 yollu grup birleşik önbellek düzeni uygular; sabit üst sınır `FLOW_CACHE_LIMIT` (4096 girdi), girdiler `FLOW_TTL_SEC` (180 sn) kullanılmadan sonra süresi dolar. Tip, `itun_pkt` tarafından tanımlanır; `itun_mux` artık aynı adı taşıyan tipi dışa aktarmaz. Tablonun tamamen temizlenmesi, nesil numarası üzerinden sabit sürede gerçekleşir, yığına dokunulmaz.

Önek listesi değişmeden yapılan sıcak güncelleme (örneğin yalnızca MTU ayarlaması) akış önbelleğini korur; öneklerde herhangi bir değişiklik önbelleği boşaltır, çünkü önbellekteki ağ artık onu sabitleyen hedef adresi elinde tutmayabilir.

### Cephe

`Mux`, hem `ClaimTable` hem de `MuxRouter`'u aynı anda tutar. Bir bildirim değişikliği, kontrol tablosunu, yönlendirme öneklerini ve artımı birlikte günceller; böylece yalnızca tablonun güncellenip yönlendirmenin unutulması ve trafiğin kaldırılmış ağına yönelmesi önlenir.

İki nesne bağımsız olarak da kullanılabilir: kontrol düzlemi ile veri düzlemi farklı çekirdeklerden sürülmesi gerektiğinde, `ClaimTable` ile `MuxRouter` doğrudan bir araya getirilir.

## Kullanım

Aşağıdaki akış `examples/claim_router.rs` ile uyumludur: örtüşmeyen iki önek bildirilir, çakışan bildirimlerin reddedildiği doğrulanır, ardından paketler hedef öneke göre ilgili ağına iletir.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// IPv6/UDP paketi oluşturur; yönlendirme yalnızca adresleri okur, taşıma katmanı denetim toplamlarını doğrulamaz.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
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

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} adres +{} yönlendirme; net_b +{} adres +{} yönlendirme; etkin MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Bir adres veya yönlendirme yalnızca bir ağına ait olabilir; örtüşen bildirimler uygulanmadan önce reddedilir.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Yönlendirilen ağ {net:?}, yük {} bayt", pkt.payload().len());
  });
  Ok(())
}
```

Artımı cihaza uygulamak için eşzamanlı tutamaç kullanın:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Üçüncü parametre, cihazın açılış MTU'sudur; MTU bildiren son ağ ayrıldığında bu değerle geri yükleme yapılır.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Arayüz

### `ClaimTable::upsert`

Bir ağıın tam bildirimini değiştirir ve minimal artımı döndürür. Doğrulama başarısız olduğunda ne tablo ne cihaz değişir.

### `ClaimTable::add_addr` / `del_addr`

Mevcut bildirim üzerinde bir adres ekler veya siler ve artımı döndürür. Adres zaten bildirimde varsa veya hiç yoksa boş artım döner, sistem çağrısı üretilmez.

### `ClaimTable::add_route` / `del_route`

Mevcut bildirim üzerinde bir yönlendirme ekler veya siler ve artımı döndürür. Yönlendirme önce ağ adresine göre normalize edilir, ardından karşılaştırmaya dahil edilir.

### `ClaimTable::remove`

Bir ağ kaldırılır ve serbest bıraktığı tüm adresler ve yönlendirmeler döndürülür.

### `ClaimTable::claim` / `effective_mtu`

Bir ağıın mevcut bildirimini ve tüm takılı ağların bildirdiği minimal MTU'yu okur.

### `ClaimTable::sync_ctl`

Artımı `TunCtl`'e geri sarar. Önce tazelik kontrolü yapılır, hata durumunda onarım bekleyen durum kaydedilir; MTU en sona bırakılır.

### `ClaimTable::submit`

Artımı `CtlSink` üzerinden eşzamansız olarak gönderir; doğrulama ve hata kaydı `sync_ctl` ile aynıdır.

### `MuxDelta::is_empty`

Artımın herhangi bir cihaz işlemi içerip içermediğini kontrol eder.

### `MuxDelta::submit`

`ClaimTable` yokken artımı doğrudan gönderir: önce silme, ardından ekleme, en son MTU. Tazelik doğrulanamaz; tekrar gönderim yalnızca cihaz işlemlerinin idempotentliğine dayanarak yakınsar.

### `MuxRouter::upsert`

Bir aığa ait hedef önekleri kurar veya değiştirir. Önek listesi normalize edildikten sonra karşılaştırılır; yalnızca liste değiştiğinde kovalar yeniden oluşturulur ve akış önbelleği boşaltılır.

### `MuxRouter::remove`

Ağı kaldırır ve sabitlenmiş akışları temizler.

### `MuxRouter::dispatch_rx`

Hedef adresin en uzun önekle eşleşmesi yapılır, kaynak adresin aidiyeti doğrulanır, `net_id` yazıldıktan sonra geri çağırmaya iletilir. Eşleşmeyen veya kaynağı o aığa ait olmayan paketler düşürülür.

### `MuxRouter::collect_tx`

Hedef adresi `net`'e ait paketleri ağ kartı çıktı partisina birleştirir, `net_id`'yi yazar; kalan paketler düşürülür.

### `MuxRouter::flow_len`

Şu an sabitlenmiş akış sayısını döndürür; önbellek titremesi gözlemlemek için kullanılır.

### `FlowCache::get` / `insert`

Önbellek sorgu ve yazma için halka arayüzü, anahtar tipi `itun_pkt`'ten gelir:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Yalnızca adres çifti içeren anahtar; diğer alanlar itun_pkt'nin dahili uygulamasıdır.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` zaman damgasını yenilemez; `insert`, grup doluyken dolmuş ya da en eski girdiyi ezer.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert`, bildirim tablosu ile yönlendirme öneklerini birlikte günceller; reddedildiğinde iki taraf da değişmez.

## Bağımlılıklar

- [itun_trait](https://crates.io/crates/itun_trait): Adres, yönlendirme, `TunCtl`, `CtlSink` ve `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 ayrıştırma, paket partisyonu ve akış önbellek anahtarı `FlowKey`.
- [ihash](https://crates.io/crates/ihash): Önek tablosu ve akış önbelleği hash'i.
- [coarsetime](https://crates.io/crates/coarsetime): Akış önbelleği için iri taneli saat.

## Performans Değerlendirmesi Ayrıntıları

${ ./bench/detail.md }

# itun_mock

Privilejiyadan azad iki istiqamətli virtual şəbəkə adaptoru emulyatoru.

Yaddaşda iki virtual linki birləşdirərək, idarəçi hüquqlarına, nüvə sürücüsünə və ya real cihaza ehtiyac olmadan tam paket qəbuledilməsi, süzülməsi, paylanması, geri basqı və idarəetmə sahəsi axınlarını işlətmək mümkün olur.

Vahid testlər, nümunələr və standart dəstləri üçün uyğundur, Miri altında da işləyə bilər.

## Əsas bacarıqlar

### Cütləşdirilmiş uc nöqtələri

`MockTunPair::new` `TunCfg` əsasından iki ucu yaradır. Hər ucun müstəqil idarəetmə sahəsi və `queue_cnt` sayda növbəsi var; ad boş olduqda iki uca müvafiqətlə `mock0` və `mock1` adları verilir, ad konfiqurasiya olunduqda iki uc eyni adı bölüşür, çünki eyni virtual linki təsvir edir.

Növbələr `Rc<RefCell<..>>`-ə əsaslanır, bütün obyekt `!Send`-dir, onun əvəzlədiyi tək-ixtaçlı işləmə mühiti ilə uyğundur, onu yaradan ixtaçda qalmalıdır.

### Məlumat sahəsi

Bir uca göndərilən paket əvvəl həmin ucun öz səs-küy və MTU süzgücündən keçir, sonra IPv6 beşlü tərkibi üzrə xəritə hesablanması ilə qarşı ucun növbələrindən birinə çatdırılır, real çoxnövbəli şəbəkə adaptoru RSS davranışını imitasiya edir.

Havza blokları uclar arasında birbaşa köçürülür, get-gəl yalnız bir göstərici hərəkət etdirilir, yükləmə baytları kopyalanmır; bloğun son saxlayıcısı sərbəst buraxıldıqda blok əvvəlki havzaya qaytarılır.

Hər növbə ən çox `QUEUE_CAP` (64) paket saxlaya bilər:

- `send_batch` yalnız sığan və ardıcıllıqla yönləndirilən prefiksi qəbul edir; ilk paket belə sığmasa 0 qaytarır, qalanlar batch-də qalır.
- `recv_batch` boş növbə üzərində donur, qara uc yazıb oyatdıqdan sonra davam edir, geri basqı və ləğv təhlükəsizliyini yoxlamaq üçün istifadə oluna bilər.

Göndərmə və qəbuledmə tərəflərində hər ikisində səs-küy və MTU-dan keçən süzgü tətbiq olunur; real backend yalnız paket qəbuledmə tərəfində süzür, surətdə daha sərt şərtlər var.

Paket qəbuledmə göndərən tərəfin `PktMeta`-sını, `net_id` və GSO deskriptoru daxil olmaqla, birbaşa təkrar istifadə edir, real cihazda deskriptorun yenidən qurulmasını imitasiya etmir. Cihazlar arası metaməlumata əsaslanan testlər yalnız surətdə keçərlidir.

Hər tərəfdəki növbə sayı dəqiq `queue_cnt`-a bərabər olduğundan, çoxnövbəli paylama halları yalnız Linux-ı təmsil edir; macOS və Windows üçün real backend-lər yalnız bir növbə açır.

### İdarəetmə sahəsi

`MockTunCtl` yaddaşda MTU, virtual IPv6 ünvanları və marşrutizasiya cədvəlini saxlayır, dinamik idarəetmə təsirlərini real vaxt rejimində oxuyub yoxlamaq mümkündür. Semantika real backend-lərlə uyğundur:

- Bir ünvana bir prefiks, bir məqsəd prefiksində bir marşrut, silinmə kimliyə görə tətbiq olunur.
- Lokal link, çoxlayıcı, dövr və müəyyən edilməmiş ünvallar `NotSupported` qaytarır.
- Ünvanın silinməsi qandallanmış marşrutun üstün təyinat mənbəsini təmizləyir.
- `add_route` yalnız fərqləndikdə cədvəl sətirlərini əvəz edir, Linux və Windows ilə uyğundur; macOS köhnə sətirləri saxlayır, metrik dəyişdirmək `sync_route_li`-nin bir silinmə və bir əlavə etmə tələb edir.
- `del_route` məqsəd prefiksində silir, macOS və Windows ilə uyğundur; Linux məqsəd və metrik üzrə yalnız snapşot sətirlərini silir.
- Prefiks dəyişdirilməsi üstün təyinat mənbəsini təmizləmir, macOS və Windows ilə uyğundur; Linux təmizləyir.
- `norm_route` Linux-dakı qaydanəzər metrik `0`-ı `1024`-ə çevirir.

Surətdə Linux-in metrik qatlama qaydaları götürülür, eyni elan üç backend-də nisbətən uyğun olmasını təmin edir; `del_addr` qandallanmış marşrutun üstün təyinat mənbəsini təmizləyir, Linux və macOS ilə uyğundur. Sərt Linux marşrut silinmə semantikası tələb olunduqda, mux testlərindəki cihaz surətindən istifadə edin.

Açılma zamanı `vnet_hdr`-in 10 baytlıq başlanğıc ehtiyatı və növbə sayının 256 yuxarı həddi yoxlanılır, Linux ilə uyğun saxlanılır. `set_mtu` IPv6 minimumından aşağı və ya açılma zamanı MTU-dan yüksək qiymətləri rədd edir: paket qəbuledmə pəncərəsi açılma zamanı artıq müəyyən olunur, real cihaz kimi yalnız yenidən açmaqla genişləndirmək mümkündür.

## İstifadə

Aşağıdakı axın `examples/pair_echo.rs` ilə uyğundur: bir uca ünvan əlavə edin, digər ucdan bir IPv6/UDP paketi göndərin, sonra qarşı ucdə qəbuledin və idarəetmə sahəsini geri oxuyun.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Bir IPv6/UDP paketi qurur; imitasiya cihazı yalnız IPv6 başlığına görə süzür və paylayır.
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

    // Qarşı uc IPv6 beşlü tərkibi üzrə xəritə hesablanması ilə çatdırır, tək növbə olduqda mütləq bu növbəyə düşür.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Göndərilmiş {sent} paket, qəbul edilmiş {got} paket, ilk yükləmə {} bayt",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, ünvan={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## İnterfeys

### `MockTunPair::new`

Konfiqurasiya əsasından iki uc qurulur. Konfiqurasiya qanunsuz, paket qəbuledmə həndəsi havza blokuna sığmır, `vnet_hdr`-in başlanğıc ehtiyatı 10 baytdan az, növbə sayı 0-dan aşağı və ya 256-dan çox olduqda xəta qaytarılır, yarım qurulmuş obyekt saxlanmır.

### `MockSide`

Bir ucun iki ictimai sahəsi: `ctl` idarəetmə sahəsidir, `queue_li` `queue_idx` əsasından düzülmüş növbələrdir.

### `MockTunQueue::rx_len`

Bu növbədə hazırda gözləyən paket sayını qaytarır. Testlər `recv_batch` donmadan əvvəl növbənin boş olmadığını yoxlaya bilər.

### `QUEUE_CAP`

Tək qəbuledmə növbəsinin tutumu, sabit 64-dür.

### `MockTunCtl`

`TunCtl`-i təyin edir, `name`, `if_idx`, `mtu`, `set_mtu`, ünvan və marşrutların əlavə etmə, silinmə və geri oxuma, eləcə də `norm_route` təqdim edir. Əlavə etmə və silinmələr idempotentdir, `sync_addr_li` və `sync_route_li` xüsusi hallar tələb etmədən konverqiyaya çatır.

## Asılılıqlar

- [itun_trait](https://crates.io/crates/itun_trait): cihaz, növbələr, idarəetmə sahəsi və virtual şəbəkə müqavilələri.
- [itun_pkt](https://crates.io/crates/itun_pkt): havza blokları, IPv6 təhlili və səs-küy süzgüyü.
- [hio](https://atomgit.com/net3/hio): `sync` xüsusiyyəti təqdim olunan tək-ixtaçlı oyanma primitivi.

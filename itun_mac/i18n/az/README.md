# itun_mac

macOS `utun` topcu vektor göndərmə/əldirmə və yerli BSD idarəetmə səviyyəsi backend.

XNU-dakı `recvmsg_x` / `sendmsg_x` ilə tək sistem çağırması ən çox 64 paketi köçürür, iki `iovec` bölməsi isə 4 bayt protocol ailəsi başlığını IPv6 yükləməsindən ayırır; qəbul yolu yükləməni nə köçürür, nə sıfırlayır.

İdarəetmə səviyyəsi birbaşa BSD `ioctl` və `PF_ROUTE` marşrutlaşdırma mesajlarından istifadə edir, `ifconfig` və ya `route` proseslərini işə salmır.

## Effektivlik testi

${ ./bench.md }

## Əsas imkanlar

### Topcu göndərmə/əldirmə

Tək `utun` idarəetmə soketi tək növbədir, konfiqurasiya olunmuş növbə sayından asılı deyil; çox-əğac nüvə tələb olunduqda yuxarı təbəqə tək növbədə axın həşəti əsasında paylanır.

`MacTunQueue` açılışda özəl simvolları `recvmsg_x` və `sendmsg_x`-i yoxlayır:

- Simvollar mövcud olduqda, tək çağırma ən çox 64 paketi köçürür.
- Qum sandıq simvolları gizlədəndə, avtomatik şəkildə hər paket üçün bir `recvmsg` / `sendmsg`-a qayıdır.

Qəbəla slotları pool paketlərini öncədən ayırır; ikinci iovec birbaşa paket yükləməsinə göstərir, birinci isə 4 bayt protocol ailəsi iş sahəsinə göstərir. Kerner yazdıqdan sonra yalnız faktiki uzunluq təsdiqlənir, köçürmə və sıfırlama olmaz.

Göndərmədə hər slot IPv6 ailə nişanını bərpa edir, sonra iki iovec bölməsi ilə göndərir; qəbəla dəvri bu iş slotlarını örtür, ona görə hər göndərmə yenidən yazılır.

Boş növbələr `hio`-nun kqueue hazırlıq gözləməsi ilə təxirə salınır; son qəbul etmiş növbələr təxirə salmazdan əvvəl bir neçə dəfə dərhal təkrar yoxlayır. `hio` işgün mühiti olmadıqda `NotSupported` qaytarılır.

Qəbəla slotlarının yerləşdirə biləcəyi maksimum kadr uzunluğu pool bloku baş və quyruq ehtiyatlarından mənfedildikdə müəyyənləşir, ona görə `mtu_bound` blok ölçüsündən kiçik ola bilər; həddi aşan kadr qəbul olunmur.

### İdarəetmə səviyyəsi

`MacTunCtl` interfeysin açılıb-bağlanması, MTU, IPv6 ünvan və marşrutlaşdırma idarə edir:

- Interfeys bayraqları və MTU `SIOCGIFFLAGS` / `SIOCSIFMTU` ilə keçir.
- Ünvan `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` ilə idarə olunur, əlavə edildikdə `IN6_IFF_NODAD` ilə birlikdə verilir.
- Marşrutlaşdırma `PF_ROUTE` soketi üzərində `RTM_ADD` / `RTM_DELETE` istifadə edir.

Ünvan prefiksi dəyişildikdə, əvvəlki forma əvvəl silinir, sonra əlavə edilir, çünki Darwin ikincili alias-ı qəbul edir, lakin köhnə maskanı saxlayır. Ünvan silinməsi kerner marşrut satırlarını yenidən yazmır, yalnız snapshot-dakı sabitlənmiş birincili mənbəni təmizləyir: kerner satırı saxlayır və sistemin başqa mənbə ünvanı seçməsinə icazə verir, yenidən yazma əksinə marşrutu silmək riski daşır.

Ünvan prefiksi dəyişildikdə, ona sabitlənmiş marşrut əvvəl tutulur və ünvan bərpa edildikdən sonra yenidən quraşdırılır:

- Silinmə uğursuz oldu: snapshot mənbəsiz formaya dəyişdirilir.
- Silinmə uğurlu oldu, lakin mənbə ilə yenidən əlavə etmə uğursuz oldu: məqsəd qara deşiyi qarşısını almaq üçün mümkün qədər mənbəsiz marşrut əlavə edilir; yalnız bu ehtiyat da uğursuz olduqda snapshot-dan çıxarılır.

Marşrut snapshot hər məqsəd prefiksi üçün yalnız bir satır saxlayır, çünki marşrut soketi məqsəd plus maska ilə üst-üstə düşür. Əlavə edildikdə `EEXIST` qarşılaşma bu prefiksi artıq bir marşrutun əsaslandığını bildirir, lakin zəmanət verilmir ki, bu sözü sözü ilə bu idarəetmə qurğusu tərəfindən quraşdırılıb, ona görə snapshot-a qeydə alınmır; silinmə yalnız snapshot-da qeyd olunmuş məqsədləri irəliyə salır, ev sahibinin öz marşrutlarını təsadüfən silməkdən qaçınır.

## İstifadə

`utun` vahid adı kerner tərəfindən təyin edilir, ona görə əvvəl növbəni açıb adı əldə edin, sonra adı, MTU və növbənin təşkil edə biləcəyi üst həddi idarəetmə səviyyəsinə verin:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // İdarəetmə səviyyəsi əvvəl MTU-nu tətbiq edir və interfeysi açıq saxlayır.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Paket göndərmə/əldirmə digər backend-lərlə uyğundur:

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

## İcazələr

`utun` idarəetmə soketi yaratmaq, interfeys bayraqlarını və MTU-nu dəyişmək, ünvan və marşrut əlavə/sil root icazəsi tələb edir.

İcazələr çatışmaz olduqda xəta `TunError::PermissionDenied` kimi xərclənir. crate özbaşına icazə artırması etmir; sistem xidməti kimi işlətmək və ya icazə artırması tələb olunduqda, `itun`-un `hot` xüsusiyyəti və [elev](https://crates.io/crates/elev) ilə bərabər istifadə edilə bilər.

## Interfeys

### `MacTunQueue::open`

`TunCfg` əsasından bir `utun` növbəsi açın. Boş ad və ya `utun` vahidi kerner təyin edir, `utun<N>` müəyyən vahidə tələb edir. Konfiqurasiya qeyri-düzgün olduqda, qəbul geometriyası pool blokuyma sığmadıqda və ya soket quruluşu uğursuz olduqda xəta qaytarılır; bufer ayar uğursuzluğu açılmaya təsir etmir.

### `MacTunQueue::name`

Kerner təyin etdiyi interfeys adını qaytarır.

### `MacTunQueue::mtu_bound`

Cari pool bloku və öncədən ehtiyat olunmuş qəbul oluna bilən maksimum MTU-nu qaytarır. İdarəetmə səviyyəsi onu qəbəla zamanı kəsilməyə məruz qalan MTU-ları rədd etmək üçün istifadə edir.

### `MacTunCtl::open`

İdarəetmə səviyyəsinə qoşul, MTU-nu tətbiq et və interfeysi aç. `max_mtu` adətən `queue.mtu_bound()` kimi verilir; IPv6 minimumundan aşağı MTU `InvalidMtu` qaytarır, üst həddən yuxarı isə `NoSpace`.

### `MacTunCtl`-in `TunCtl` realizasiyası

`name`, `if_idx`, `mtu`, `set_mtu`, ünvan və marşrut əlavə/sil və oxu qaytarma təmin edir. Həm ünvan, həm marşrut silinməsi idempotentdir; marşrutlar məqsəd əsasından üst-üstə düşür.

## Asılılıqlar

- [itun_trait](https://crates.io/crates/itun_trait): növbə, idarəetmə səviyyəsi və ünvan növləri.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 təhlili, yoxlama cəmi və parçalanma.
- [hio](https://atomgit.com/net3/hio): `watch` xüsusiyyəti ilə təmin olunan kqueue hazırlıq gözləməsi.
- [libc](https://crates.io/crates/libc): Darwin idarəetmə soketi, ioctl və marşrutlaşdırma mesajları.

## Effektivlik testi təfərrüatları

${ ./bench/detail.md }

# itun_win

Windows Wintun paylaşımlı yaddaş halqası və IP Helper idarəetmə arxa planı.

`wintun.dll` dinamik yüklənir, oxuma hadisələri `hio`-nun IOCP gözləmə paketi mexanizminə qoşulur və paylaşımlı halqa ilə havuz pakəti arasında zəruri kopyalama aparılır.

İdarəetmə sahəsi interfeys LUID-ə görə IP Helper çağırır, MTU-yi konfiqurasiya edir, dublikat ünvan yoxlamasını söndürür və IPv6 ünvanları ilə yönləndirmələri idarə edir.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas qabiliyyətlər

### Wintun-un dinamik bağlanması

`Wintun` ilk istifadədə kitabxananı yükləyir və bütün giriş nöqtələrini ayırır, isti yol yalnız funksiya körsətmələrini çağırır.

Susuz yükləmə ardıcıllığı:

1. `ITUN_WINTUN_DLL` mübadilə dəyişəni ilə göstərilən yol.
2. İcra olunan faylın eyni qovundakı `wintun.dll`.
3. Sistemin susuz axtarış ardıcıllığı.

İlk iki addım əvvəl icra olunur ki, pislərin `PATH` elementləri sadəcə fayl adından istifadə edərək DLL-i oğurlamasın. Susuz axtarışdan tam qaçınmaq tələb olunarsa, yerləşdirilmə zamanı mübadilə dəyişəni quraşdırılmalı və ya DLL icra olunan faylın yanında yerləşdirilməlidir.

Eyni adda adapter mövcuddursa birbaşa açılır, əks halda yaradılır; adapter GUID adından törədilir, yenidən başladan sonra kimlik sabit qalır.

Wintun-da hər adapterdə yalnız bir paylaşımlı halqa cütlüyi var, ona görə də `queue_cnt` qədər konfiqurasiya edilsə belə yalnız bir növbə açılır, çoxnüvəli işləmə yuxarı təbəqə axın hash-lə fənout edir. Bir adapterdə yalnız bir seans icazə olunur, eyni adda adapter başqa proses tərəfindən açıldıqda `AlreadyExists` qaytarılır.

### Paket qəbulu

`WinTunQueue` qəbuledici halqadan paketləri alır, IPv6 təhlili və filtrindən keçdikdən sonra havuz paketinə kopyalayır və dərhal halqa yuvasını buraxır.

Halqa boş olduqda seansın read-wait hadisəsi `hio`-nun IOCP gözləmə paketi körpüsünə təhvil verilir, sorğulama qrupu işğal olunmur. Sinkron hadisələr kəsilmə və ya xəta məlumat vermir, ona görə gözləmə 1 saniyə məhdudiyyəti ilə gedir; növbəti paket qəbuledi yoxa çıxmış adapteri `ERROR_HANDLE_EOF`-a çevirir, daimi asılıq yaranmır.

Tək qəbuledmə dövründə ən çox 64 tur işlənir, filtr fırtınasının bütün nüvəni tutması qarşısını alınır; yalnız cari turda hələ paket əldə edilməmişsə gözlənilir, paket əldə olunubsa dərhal çağırana qaytarılır.

### Paket göndərişi

Wintun-da segmentasiya və ya yoxlama cəmi offload yoxdur, göndərişdən əvvəl `wire_ready` ilə GSO super paketlər adi segmentlərə ayrılır və yoxlama cəmi tamamlaşdırılır.

Dərhal sonra hər paket üçün göndəriş halqasında yuva ayrılır, yük kopyalanır və təsdiqlənir:

- Halqa dolandıqda əvvəl bir neçə dəfə icra hüququ buraxılır, adapter qrupuna boşaltmaq üçün vaxt verilir.
- Hələ dolusadı qalan paketlər növbəti tura saxlanılır, göndərilən say qaytarılır.
- Boş yükli paket birbaşa istehlak edilmiş hesab olunur.

Uğursuz olduqda təsdiqlənmiş əvvəlki paketlər partiya dışında saxlanılır, çağaran bu qeydləri atır, təkrar cəhdin dublikat yaradması qarşısı alınır.

### İdarəetmə sahəsi

`WinTunCtl` interfeys LUID-ə görə ünvanlanır, adapter adının dəyişdirilməsi əmrləri başqa interfeysə yönəltmır.

Açılanda interfeys sətirləri aşağıdakı kimi təyin olunur:

- `DadTransmits = 0`, yeni ünvanlar dublikat ünvan yoxlamasını gözləmədən yaradılır.
- Yönləndirmə elanları və idarə olunan/vəziyyətli konfiqurasiya söndürülür ki, sistemin tunel vasitəsilə enjeksiya edəcəyi və sonradan siləcəyi ünvanlardan qaçınılsın.
- `NlMtu` konfiqurasiya dəyəri istifadə olunur.

Ünvan və yönləndirmə snapşotları açılanda kernel-dən toxumlanır, ona görə də cihazın yenidən açılması idempotent qalır:

- Ünvan əlavə olunduqda mövcuddursa, lakin prefiks fərqlidirsə, mövcud sətir oxunur və yeni prefikslə yenilənir.
- Mövcud olmayan ünvanın silinməsi uğur hesab olunur.
- Yönləndirmələr interfeys, hedef prefiksi və növbəti sıçrayışa görə ünvanlanır; yalnız `MIB_IPPROTO_NETMGMT`-in on-link sətirləri quraşdırılır və silinir.
- Yönləndirmə silinməsində yalnız snapşotda qeydə alınan hedef prefiksləri göndərilir, `open`-dən sonra başqa proseslər tərəfindən yaradılmış sətirlərin səhvən silinməsi qarşısı alınır.
- Sistemin interfeys ünvanları üçün avtomatik yaradılmış sətirləri dəyişdirilmir və silinmir.
- Windows irəli ötürmə sətirində üstün tercih olunacaq mənbə sahəsi yoxdur, `pref_src` yalnız keş fərqlərində iştirak edir; metric ziddiyyətli sətir üzərində tələb olunan dəyərlə yazılır.

## İstifadə

Susuz axtarış ardıcıllığından açmaq:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL yolunu göstərmək:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Yol mövcud olmadıqda və ya kitabxana yüklənə bilmədikdə LibLoad qaytarılır.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Paket qəbulu və göndərişi digər arxa planlarla uyğundur:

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

## İcazələr və yerləşdirilmə

Wintun adapterinin yaradılması və ya açılması, interfeysin və IP Helper ünvan/yönləndirmə konfiqurasiyası administrator icazəsi tələb edir.

`wintun.dll` proqramla birlikdə yerləşdirilməlidir; yükləmə uğursuz olarsa `Error::LibLoad` qaytarılır, giriş nöqtəsi çatışmazlığında `Error::Symbol` qaytarılır. İcazə çatışmadıqda Win32 status `TunError::PermissionDenied`-yə xəritələnir.

crate özbaşına icazə artırmır, sürücü paketini ləğv etmir: Wintun sürücüsü maşıntəfəqqütlü paylaşımlı resursdur, yerləşdirən tərəfindən idarə olunur.

## İnterfeys

### `itun_win::open`

Susuz axtarış ardıcıllığından Wintun yüklənir, adapter açılır və ya yaradılır, seans başlandırılır və `(WinTunCtl, Vec<WinTunQueue>)` qaytarılır. Konfiqurasiya qeyri-düzgün, geometriya havuz bloquna sığmır, kitabxana yükləmə uğursuz və ya Win32 çağırış uğursuz olduqda xəta qaytarılır.

### `itun_win::open_with_dll`

`open` ilə eyni, lakin DLL aydın yoldan yüklənir; yol əlçatmaz olduqda `LibLoad` qaytarılır.

### `DLL_ENV`

DLL yolunu əvəz edən mübadilə dəyişənin adı, dəyəri `ITUN_WINTUN_DLL`-dir.

### `WinTunQueue`

`TunQueue<Batch = PktBatch>` tətbiq olunur, `queue_idx` həmişə 0-dur. Paket qəbuledə havuz paketinə kopyalanır, göndərişdə paketlər ayrıldıqdan sonra paylaşımlı halqaya yazılır.

### `WinTunCtl`

`TunCtl` tətbiq olunur, `name`, `if_idx`, `mtu`, `set_mtu`, ünvan və yönləndirmənin əlavə edilməsi, silinməsi və oxunması təklif olunur. MTU açılma dəyərindən yüksək ola bilməz; artıq mövcud olmayan ünvan və ya yönləndirmənin silinməsi uğur hesab olunur.

## Asılılıqlar

- [itun_trait](https://crates.io/crates/itun_trait): növbə, idarəetmə sahəsi və ünvan tipləri.
- [itun_pkt](https://crates.io/crates/itun_pkt): havuz, IPv6 təhlili və `wire_ready` segmentasiyası.
- [hio](https://atomgit.com/net3/hio): `watch` xüsusiyyəti ilə təmin edilən IOCP gözləmə paketi körpüsü.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun yükləmə və IP Helper çağırışları.

## Performans qiymətləndirməsinin təfərrüatları

${ ./bench/detail.md }

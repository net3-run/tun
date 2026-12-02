# itun_trait

Təmiz IPv6 virtual interfeys üçün data və idarəetmə təbəqələri müqaviləsi qatı.

Platforma backendi, paket emal engine-i və yuxarı virtual şəbəkə yalnız burada təyin olunan tiplərdən və xüsusiyyətlərdən asılıdır, beləliklə hər təbəqə yalnız bir dəfə tədbiq olunur və alt təbəqənin Linux TUN, macOS `utun`, Wintun və ya yaddaşda simulyasiya edilən cihaz olduğunu bilməyə ehtiyac yoxdur.

Bu crate cihaz, bufer və ya runtime saxlamır, həmçinin virtual şəbəkənin qarşı tərəfə necə ünvanlandığını müəyyənləşdirmir.

Bütün asinxron metdlər çıl `impl Future` qaytarır, aydın `use<..>` tutma siyahılarıyla; `dyn`, qutulaşdırılmış future və `Send` məhdudiyyəti yoxdur: runtime thread-ləri çiplərə xüsusi təyin edir, future bütün `!Send` istinadları saxlaya bilər.

## Əsas qabiliyyətlər

### Nul kopyalama paketi və partiya

`TunPkt` yükləmənin ön və arxa tərəfində yazılabilir sahə saxlayır: kapsulə başlığı, AEAD nonce və autentifikasiya etiketi yerində oxunur və yazılır, yükləmə baytları köçürülmür.

`TunBatch` paketləri çatma ardıcıllığı ilə daşıyır və alt vektorları təkrar istifadə edir; göndərmə yolu `alloc_one`-ı birbaşa partiyanın aid olduğu hovuzdan təyin edir, hovuzun özü ilə əlaqə qurmur.

### Asinxron növbə

`TunQueue` partiya oxuma-yazma təmin edir. Qəbul çağırışdan ötürülən partiyanı əlavə edir və bu dəfə artıq yeni say qaytarır, `Ok(0)` hazırda paket olmadığını göstərir; qəbul future-unun ləğv edilməsi partiyaya təsir etməməlidir, çünki runtime onu shutdown siqnalı ilə yarışa qoyacaq.

Göndərmə cihazın real olaraq istehlak etdiyi ön girişlərin sayını qaytarır, qalan girişlər növbəti dövrə qalır. Backend eyni axın paketlərini birləşdirə bilər, buna görə bu say ötürülən paket sayından kiçik ola bilər. Göndərmə uğursuz olsa belə qismən istehlak baş vermiş ola bilər; çağırış yalnız bütün partiyayı atmalıdır, təkrarlaşdırmağa icazə yoxdur, təkrar təkrarlanmanı önəmək üçün.

### İdarəetmə təbəqəsi

`TunCtl` cihaz əsli üzərində sinkron məlumatdır, `CtlSink` istənilən əsldə saxlanıla bilən asinxron təqdimat portalıdır, `CtlCmd` ikisinin ortaq əmrlər dəstidir: ünvan əlavə/silmə, marşrut əlavə/silmə, tam cədvəl sinxronizasiyası və MTU tənzimi.

- Bir ünvan yalnız bir prefix saxlayır; silmə ünvan identiliyinə görə təsir edir, qeyd artıq mövcud olmadığı halda uğur sayılır.
- Bir idarə olunan məqsəd prefixi yalnız bir marşrut saxlayır; silmə identiliyə görə təsir edir, artıq mövcud olmadığı halda eyni şəkildə uğur sayılır.
- Sistemin öz tərəfindən yaradılmış sətirləri snappotdan törəmə silmə ilə yoxa çıxarmır; adi əlavə/silmə də sistem sətirlərini dəyişmir.
- `sync_addr_li` və `sync_route_li` bütün cihaz üçün uzlaşmadır: ünvan və ya məqsəd prefixinə görə müqayisə, yalnız fərqləri təyin edir. Eyni ünvanın təkrarlanması halında sonuncu yazılış qalib gəlir; prefix dəyişdirməsi bir silmə və bir əlavədir.
- Marşrut müqayisəsi hər iki tərəfdə `norm_route`-dan keçir. Default tədbiq məqsəd prefixini şəbəkə ünvanına qədər qısaltır və müəyyən edilməmiş üstün mənbəyi `None`-ə qovur; Linux əlavə olaraq metrik `0`-ı kernel default prioriteti `1024`-ə qovur, buna görə Linux-da `metric: 0` default prioritet deməkdir, universal deyil. Tədbiq idempotent olmalıdır və `add_route`, `del_route`, `route_li` eyni formada istifadə etməlidir.

### İdarəetmə təbəqəsi snappotu

`CtlCache` bir cihazın quraşdırılmış ünvannarı və marşrutlarını saxlayır ki, `TunCtl::addr_li` və `TunCtl::route_li` hər dəfə kerildən oxumaya.

O yalnız snappot və identilik qaydalarını saxlayır; sistem çağırışları, errno idempotentliyi və hər platformanın normalizasiya forması backenddə qalır:

- Bir ünvan yalnız bir prefix saxlayır; silmə ünvan identiliyinə görə təsir edir, həmin ünvanın bütün prefix formalarını silir.
- Default olaraq bir məqsəd prefixi yalnız bir marşrut saxlayır; Linux-un idarə olunan marşrutları məqsəd prefixi + metrik ilə fərqlənir, macOS, Windows və simulyasiya cihazları məqsəd prefixinə görə təkrarsızlaşdırılır.
- Keral cədvəllə əvəzləmədə yalnız tam təkrar olan elementlər çıxarılır, buna görə kerildə eyni məqsəd üçün birdəfədən artıq metrik marşrutları hələ də görünə bilər, backend köhnə sətirləri silməyincə.
- Ünvan silindikdə onu tutan marşrutların yalnız üstün mənbəyi təmizlənir, sətir özünə qalır.

### Virtual şəbəkə yaşam dövrü

`Vnet` quraşdırma, paket qəbul, paket göndərmə polling və çıxarış dörd mərhələsini təyin edir. İdarəetmə məlumatı çağırış zamanı ötürülür və şəbəkədə saxlanmır, beləliklə şəbəkə cihazın ömründən uzun olan məlumatları saxlaya bilməz.

`VnetSpec`-in elan etdiyi ön təyinat, arxa təyinat və MTU `TunCfg`-in konfiqurasiya qiymətlərindən böyük ola bilməz. Paket qəbul buferinin həndəsəsi cihaz tərəfindən müəyyən olunur; `run_pinned` cihazı açmadan daha geniş elanları rədd edir, `serve_local`-da müqayisə edilə biləcək `TunCfg` yoxdur, bu məsuliyyət çağırışda qalır.

### Paket təsviri və ünvan tipləri

`PktMeta` 16 baytdan çox olmaması qəbul edilir, axın hashini, `NetId`, GSO segment ölçüsünü, checksum mövqeyini və statusu daşıyır. GSO paketi üç statusda olur: offload-sız və checksum tamdır, offload-sız amma checksum tamamlanmayıb, segment offload ilə; offload var olduqda checksum yeri offload növündən törədir, `needs_csum` artıq səlahiyyətli deyil.

`Ipv6Cidr` quruluş zamanı möhtərisi bitlərini saxlayır, çünki ünvan elanı kerildəki forma ilə göndərilir; yalnız `network` və `Ipv6Route::masked` prefixdən sonra şəbəkə ünvanını identilik kimi qəbul edir. `is_claimable` yalnız ünvanı yoxlayır, link-local, multicast, loopback və müəyyən edilməmiş ünvannarı rədd edir; prefix uzunluğunu çağırış müəyyən edir, backend bu elanlara bərabər şəkildə `NotSupported` qaytarır.

`Ipv6Route`-un `pref_src` Linux və macOS-da təsir edir, Windows-da ön yönləndirmə sətiri bu sahəyə malik deyil, yalnız snappot fərqinə iştirak edir; `metric` Linux və Windows-da təsir edir, macOS marşrut mesajında bu sahə yoxdur, eyni şəkildə yalnız snappot fərqinə iştirak edir.

`TunCfg`-in default qiymətləri birbaşa tək növbəli IPv6 interfeysi açmaq üçün kifayətdir: MTU 1500, ön təyinat 128 bayt, arxa təyinat 32 bayt, link-local və multicast filtrləməsi, `vnet_hdr` aktivdir. Ad 15 bayta qədər hərflərdən, rəqəmlərdən, `_`, `-`, `.`-dən ibarət olmalıdır və nöqtə və ya boşluqla bitməməlidir.

## Minimum tədbiq

Yalnız paket qəbul partiyasını təmizləyən və quraşdırma zamanı bir ünvan elan edən şəbəkə tədbiq edin:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Quraşdırma zamanı virtual IPv6 ünvanı yazılır; uğursuzluq bu icranı dayandıracaq.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Partiya təkrar istifadə edilir, şəbəkə paketləri saxlamaq istəyirsə özündən kopyalamalıdır.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Göndərmə gözləyən paket yoxdursa 0 qaytarılır, göndərmə yolu növbəti cihaz hadisəsinə qədər gözləyir.
    Ok(0)
  }
}
```

## İnterfeys

### `Vnet`

Şəbəkə yaşam dövrünün yeganə giriş nöqtəsi. `on_attach` və `on_detach` default uğur qaytarır; `on_tun_rx` və `poll_tun_tx` tədbiq edilməlidir. Runtime paket qəbul və `poll_tun_tx`-ı eyni vaxtda polling edir, qəbul əvvəl tamamlanıbsa göndərmə future-u atılır, buna görə şəbəkə paketləri partiyanı əvvəlcədən qoya bilər, amma partiya yerləşdirilən hər paket ayrı-ayrılıqda göndərilə bilməlidir.

### `VnetSpec`

Şəbəkənin tələb etdiyi ön təyinat, arxa təyinat və maksimal paket uzunluğunu elan edir. Default qiymətlər `TunCfg` ilə eynidir.

### `TunQueue`

Cihaz növbəsi. `recv_batch` yalnız paket gözləmə mərhələsində ləğv edilə bilər; `send_batch` ləğv təhlükəsizliyi təmin etmir, yalnız cihaz parçalanarkən atılır.

### `TunCtl`

Sinkron idarəetmə məlumatı. `apply_cmd` `CtlCmd`-i konkret metdlərə paylayır; `sync_addr_li` və `sync_route_li` minimum fərq uzlaşması təmin edir; `norm_route` cihazın marşrut saxlama formasını təyin edir.

### `CtlSink`

Asinxron idarəetmə təqdimat portalı. `submit` bir əmr təqdim edir və cihaz tətbiq etdikdə tamamlanır; digər metdlər `TunCtl`-ın eyniadlı əməliyyatlarının qısqaldırılmış bəzəməsidir. Tam cədvəl sinxronizasiyası da bütün cihaz üçün uzlaşmadır, bir çox şəbəkə bir cihazı paylaşdıqda əmrləri bərlə-bərlə əlavə/silmək lazımdır.

### `CtlCache`

Backend-in ortaq ünvan və marşrut snappotu. `addr_li` / `route_li` sıralanmış və təkrarsız yalnız oxunur siyahı qaytarır; `replace_addr_li` / `replace_route_li` keral cədvəllə əvəzləyir; `record_addr` / `forget_addr` ünvan identiliyinə görə bir prefix saxlayır, `addr` həmin ünvanın birinci formasını götürür, `contains_addr` dəqiq forma mövcudluğunu yoxlayır; `record_route` / `forget_route` məqsəd prefixinə görə bir marşrut saxlayır, `record_route_at` / `forget_route_at` Linux-un məqsəd prefixi + metrik ilə saxlanmasında istifadə olunur; `route_other_metric` eyni məqsəd, digər metrik köhnə sətirlərini tapır; `clear_pref_src` ünvan silindikdə tutulmuş marşrutların üstün mənbəsini təmizləyir. Sistem çağırışları və errno emalı bu tiptə yoxdur.

### `CtlCmd`

İdarəetmə əmrləri enumı: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Tək paket ön-arka yerində redaktə interfeysi. Hər əməliyyat ya uğurlu olur, ya da paketi dəyişməz saxlayır: yetərli təyinat olmadığı zaman `false` və ya `None` qaytarılır, yükləmə qısaltılmır.

### `TunBatch`

Sıralı partiya konteyneri: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` cihazın artıq qəbul etdiyi ön paketləri silmək üçün istifadə olunur.

### `TunCfg`

Cihaz konfiqurasiyası. `validate` açılmadan əvvəl minimum MTU, növbə sayının sıfır olmaması və interfeys adının qanunililiyini yoxlayır; platforma bu tiptə qəbul edilən qiymətləri rədd edə bilər, bu konkret backend tərəfindən bildirilir.

### `Ipv6Cidr`

Ünvan + prefix uzunluğu. `FromStr` dəstəklənir: yalın ünvan `/128` kimi təhlil olunur, `addr/prefix` uyğun prefix kimi təhlil olunur; prefix 128-dən çoxdursa `InvalidCidr` qaytarılır. `is_claimable` ünvanın elan edilə biləcəyini yoxlayır.

### `Ipv6Route`

Məqsəd prefixi, üstün mənbə və metrik. `masked` məqsədi şəbəkə ünvanına qədər qısaltır və müəyyən edilməmiş üstün mənbəyi `None`-ə qovur.

### `NetId`

Virtual şəbəkə identifikasiyası, paketlə birlikdə `PktMeta`-ya daxil olur, splitter-in yükləməni təkrar təhlil etmədən şəbəkələri fərqləndirməsinə imkan verir.

### `TunError`

Müqavilə bəhə qəbul edilmiş xəta. Backend əməliyyat sistemi uğursuzluqlarını `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` kimi mənalı variantlara çevirir; təsnifat edilə bilməyən xətalar `Io` kimi qorunur.

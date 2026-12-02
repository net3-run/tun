# itun_trait

Toza IPv6 virtual tarmoq interfeysi uchun ma'lumotlar va boshqaruv qatlari shartnomasi qatlami.

Platforma backendlari, paket qayta ishlash dvigateli va yuqori qatlamdagi virtual tarmoqlar faqat shu yerda belgilangan turlar va xususiyatlarga tayanadi, shuning uchun har bir qatlam faqat bir marta implementatsiya qilinadi, pastki qatlamning Linux TUN, macOS `utun`, Wintun yoki xotira simulyatsiya qurilmasi ekanligini bilmaydi.

Bu crate qurilma, bufer yoki runtime'ni ushlab turmaydi va virtual tarmoq raqibga qanday manzil topishini belgilamaydi.

Barcha asinxron metodlar `use<..>` olish ro'yxati bilan ochiq `impl Future` qaytaradi; `dyn`, qutilgan future yoki `Send` cheklovlari yo'q: runtime har threadni alohida yadroga bog'laydi, shuning uchun future butun qismni `!Send` so'rash sifatida ushlab turishi mumkin.

## Asosiy imkoniyatlar

### Nol nusxalanishli paketlar va to'plamlar

`TunPkt` yuklama oldida va ortida yoziladigan bo'shliqlarni ajratib turadi: kapsulatsiya sarlavhasi, AEAD nonce va autentifikatsiya teglari joyida o'qiladi-yoziladi, yuklama baytlari ko'chirilmaydi.

`TunBatch` paketlarni kelish tartibida olib boradi va pastki vektorni qayta ishlatadi; yuborish yo'li `alloc_one` ni to'plamga tegishli havzadan taqsimlash uchun to'g'ridan-to'ri chaqiradi, o'zi havzaga tegmaydi.

### Asinxron navbatlar

`TunQueue` to'plamli o'qish-yozishni taqdim etadi. Qabul qilish chaqiruvchi tomon tomonidan berilgan to'plamga qo'shiladi va hozirgi yangi son qaytariladi, `Ok(0)` hozir paket yo'qligini anglatadi; qabul qilish future'ini bekor qilish to'plamni o'z holida qoldirishi shart, chunki runtime uni to'xtatish signali bilan tanish.

Yuborish qurilma tomonidan haqiqatan yo'qirilgan bosh qatorlari sonini qaytaradi, qolgan qatorlar keyingi davrga qoldiriladi. Backend o'qim paketlarni birlashtirishi mumkin, shuning uchun bu son o'tkazilgan paketlar sonidan kichik bo'lishi mumkin. Yuborishda xato bo'lsa, qisman yo'qirilgan bo'lishi mumkin; chaqiruvchi faqat butun to'plamni tashlashi mumkin, qayta urinish qilmaydi, takrorlanishni oldini olish uchun.

### Boshqaruv qatlari

`TunCtl` qurilma yadrosidagi sinxron qo'l tutqichi, `CtlSink` istalgan yadroda ushlab turiladigan asinxron yuborish ochig'i, `CtlCmd` ikkalasi uchun umumiy buyruqlar to'plami: manzillarni qo'shish-olib tashlash, marshrutlarni qo'shish-olib tashlash, to'liq jadval sinxronlash va MTU ni sozlash.

- Bitta manzil faqat bir prefix'ni saqlaydi; o'chirish manzil identifikatori bo'yicha amalga oshiriladi, kiriting allaqachon bo'lmasa muvaffaqiyat deb hisoblanadi.
- Bitta boshqariladigan manzil prefix'i faqat bitta marshrutni saqlaydi; o'chirish identifikator bo'yicha amalga oshiriladi, allaqachon bo'lmasa ham muvaffaqiyat deb hisoblanadi.
- Tizim o'zi yaratgan qatorlar snapshot asosidagi o'chirish bilan olib ketilmaydi; oddiy qo'shish-olib tashlash ham tizim qatorlarini o'zgartirmaydi.
- `sync_addr_li` va `sync_route_li` butun qurilma bo'yicha solishtirishdir: manzil yoki manzil prefix'i bo'yicha solishtiriladi, faqat farqlar yuboriladi. Bitta manzil takrorlanib chiqsa, oxirgi yozuv g'alab qozonadi; prefix'ni almashtirish bitta o'chirish va bitta qo'shish hisoblanadi.
- Marshrut solishtirishda ikkala tomon `norm_route` orqali o'tadi. Standart implementatsiya manzil prefix'ini tarmoq manziliga maskalaydi va belgilanmagan afzal manbani `None` ga aylantiradi; Linux qo'shimcha ravishda metric `0` ni yadro standart afzalligi `1024` ga aylantiradi, shuning uchun Linux'da `metric: 0` standart afzallikni anglatadi, wildcard emas. Implementatsiya idempotent bo'lishi va `add_route`, `del_route`, `route_li` bir xil shakldan foydalanishi kerak.

### Boshqaruv qatlari snapshoti

`CtlCache` qurilmada o'rnatilgan manzil va marshrutlarni saqlaydi, shunda `TunCtl::addr_li` va `TunCtl::route_li` har marta yadrodan o'qish shart bo'lmaydi.

U faqat snapshot va identifikator qoidalarini saqlaydi; tizim chaqiruvlari, errno idempotentligi va platformalarga moslashgan shakllar backend'da qoladi:

- Bitta manzil faqat bir prefix'ni saqlaydi; o'chirish manzil identifikatori bo'yicha amalga oshiriladi va shu manzilning barcha prefix' shakllarini tozaydi.
- Standart holda bitta manzil prefix'i faqat bitta marshrutni saqlaydi; Linux'da boshqariladigan marshrutlar manzil prefix' + metric bo'yicha ajratiladi, macOS, Windows va simulyatsiya qurilmalari manzil prefix'i bo'yicha takrorlanishni olib tashlaydi.
- Yadro to'liq jadvali bilan yopishda faqat to'liq takrorlanuvchi elementlar olib tashlanadi, shuning uchun yadroda bir xil manzilga bir nechta metric marshrutlari yana ko'rinadi, garchi backend eski qatorlarni o'chirmaguncha.
- Manzil o'chirilgandan so'ng, uni qo'ng'iroq qiladigan marshrutlar faqat afzal manbani tozalaydi, qatorning o'zi saqlanadi.

### Virtual tarmoq hayot davri

`Vnet` ulash, paket qabul qilish, yuborish poll va ajratish – to'rt bosqichni belgilaydi. Boshqaruv qo'l tutqichi chaqiruv orqali beriladi, tarmoqda saqlanmaydi, shuning uchun tarmoq qurilma umridan uzunroq qo'l tutqichni ushlab turmaydi.

`VnetSpec` da e'lon qilingan sarlavha ajratmasi, oxirgi ajratma va MTU faqat `TunCfg` sozlamalar qiymatlaridan kichik yoki teng bo'lishi mumkin. Paket qabul buferi geometriyasini qurilma belgilaydi; `run_pinned` qurilmani ochishdan oldin kengroq e'lonlarni rad etadi, `serve_local` da `TunCfg` solishtirish mumkin emas, chaqiruvchi javobgard.

### Paket tavsifi va manzil turlari

`PktMeta` 16 baytni oshmaydigan o'lchamda, oqim xeshi, `NetId`, GSO segment o'lchami, checksum pozitsiyasi va holatni olib boradi. GSO paketlar uch holatga bo'linadi: offload yo'q va checksum to'liq, offload yo'q lekin checksum to'ldirish kerak, segmentatsiya offload mavjud; offload bo'lganda checksum sloti offload turidan kelib chiqadi, `needs_csum` endi avtoritet emas.

`Ipv6Cidr` tuzilishdagi host bitlarini saqlab qoladi, chunki manzil e'loni o'z holida yadroga yuborilishi kerak; faqat `network` va `Ipv6Route::masked` maskalangan tarmoqni identifikator sifatida qo'llaydi. `is_claimable` faqat manzilni tekshiradi, link-local, multicast, loopback va belgilanmagan manzillarni rad etadi; prefix' uzunligini chaqiruvchi hal qiladi, backend bu e'lonlarga bitta `NotSupported` qaytaradi.

`Ipv6Route` ning `pref_src` Linux va macOS'da amalga kiradi, Windows'ning forward qatorida ushbu maydon yo'q, u faqat kesh farqlarida qatnashadi; `metric` Linux va Windows'da amalga kiradi, macOS marshrut xabarida ushbu maydon yo'q, xuddi shunga o'xshab faqat kesh farqlarida qatnashadi.

`TunCfg` ning standart qiymatlari bir toifa IPv6 interfeysni to'g'ridan-to'ri ochish uchun yetarli: MTU 1500, sarlavha ajratmasi 128 bayt, oxirgi ajratma 32 bayt, link-local va multicast shovqinni filtrlash, `vnet_hdr` o'rganish. Nom 15 baytgacha harflar, raqamlar, `_`, `-`, `.` bilan cheklangan va nuqta yoki bo'sh joy bilan tugamaydi.

## Minimal implementatsiya

Paket qabul to'plamini faqat tozalaydigan tarmoqni implementatsiya qiling va ulash paytida manzil e'lon qiling:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Ulash paytida virtual IPv6 manzil yoziladi; muvaffaqiyatsizlik ushbu ishni to'xtatadi.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // To'plam qayta ishlatiladi, tarmoq paketni saqlash uchun o'zi nusxalab olishi kerak.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Yuborish uchun paket bo'lmasa 0 qaytaradi, yuborish yo'li keyingi qurilma hodisaga oqib qayta poll qiladi.
    Ok(0)
  }
}
```

## Interfeyslar

### `Vnet`

Tarmoq hayot davri uchun yagona kirish nuqtasi. `on_attach` va `on_detach` standart holda muvaffaqiyatli; `on_tun_rx` va `poll_tun_tx` majburiy implementatsiya qilinadi. Runtime paket qabul qilish va `poll_tun_tx` ni parallel poll qiladi, qabul avval tugasa yuborish future'ini tashlaydi, shuning uchun tarmoq paketlarni oldin to'plamga qo'yishi mumkin, lekin to'plamga qo'yilgan har bir paket alohida yuborilishi kerak.

### `VnetSpec`

Tarmoq talab qiladigan sarlavha ajratmasi, oxirgi ajratma va maksimum paket o'lchamini e'lon qiling. Standart qiymatlar `TunCfg` bilan mos.

### `TunQueue`

Qurilma navbati. `recv_batch` faqat paket kutilayotgan bosqichda bekor qilinadi; `send_batch` bekor qilish xavfsizligini kafolatlamaydi, faqat qurilma ajratilganda tashlanadi.

### `TunCtl`

Sinxron boshqaruv qo'l tutqichi. `apply_cmd` `CtlCmd` ni aniq metodlarga jo'naydi; `sync_addr_li` va `sync_route_li` minimal farq solishtirishni taqdim etadi; `norm_route` qurilma saqlovchi marshrut shaklini belgilaydi.

### `CtlSink`

Asinxron boshqaruv yuborish ochig'i. `submit` bitta buyruqni yuboradi va qurilma qo'llagach tugaydi; qolgan metodlar `TunCtl` dagi xuddi shu nomli amallarning tez o'rab olishdir. To'liq jadval sinxronlashi ham butun qurilmani solishtirish, bir nechta tarmoq bitta qurilmadan foydalansa, har birini alohida qo'shib-olib tashlash kerak.

### `CtlCache`

Backend uchun umumiy manzil va marshrut snapshoti. `addr_li` / `route_li` saralanib takrorlar olingan o'qish uchun ro'yxat qaytaradi; `replace_addr_li` / `replace_route_li` yadro to'liq jadvali bilan yopadi; `record_addr` / `forget_addr` manzil identifikatori bo'yicha bitta prefix'ni saqlaydi, `addr` shu manzilning birinchi shaklini oladi, `contains_addr` aniq shakl mavjudligini tekshiradi; `record_route` / `forget_route` manzil prefix'i bo'yicha bitta marshrutni saqlaydi, `record_route_at` / `forget_route_at` Linux uchun manzil prefix' + metric bo'yicha saqlash; `route_other_metric` bir xil manzil, boshqa metric eski qatorini qidiradi; `clear_pref_src` manzil o'chirilgandan so'ng qo'ng'iroq marshrutlarining afzal manbasini tozalaydi. Tizim chaqiruvlari va errno ishlovi ushbu turda yo'q.

### `CtlCmd`

Boshqaruv buyruqlar enumi: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Bitta paket sarlavhasi va oxirini joyida tahrirlash interfeysi. Har bir amal yoki muvaffaqiyatli, yoki paketni o'zgarmas qoldiradi: ajratma yetarli bo'lmasa `false` yoki `None` qaytariladi, yuklama kesilmaydi.

### `TunBatch`

Tartibli to'plam konteyneri: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` qurilma tomonidan qabul qilingan bosh paketlarni olib tashlash uchun.

### `TunCfg`

Qurilma sozlamalari. `validate` ochishdan oldan minimal MTU, navbatlar sonining noldan farqlig'i va interfeys nomining to'g'riligini tekshiradi; platforma hali ham ushbu tur qabul qilgan qiymatlarni rad etishi mumkin, aniq backend xabar beradi.

### `Ipv6Cidr`

Manzil va prefix' uzunligi. `FromStr` qo'llab-quvvatlanadi: oddiy manzil `/128` ga parse qilinadi, `addr/prefix` mos prefix'ga parse qilinadi; prefix' 128'dan oshsa `InvalidCidr` qaytariladi. `is_claimable` manzil e'lon qilinishini aniqlaydi.

### `Ipv6Route`

Manzil prefix'i, afzal manba va metric. `masked` manzilni tarmoq manziliga maskalaydi va belgilanmagan afzal manbani `None` ga aylantiradi.

### `NetId`

Virtual tarmoq identifikatori, paket bilan `PktMeta` ga kiradi, splitter yuklama qayta parse qilmasdan tarmoqlarni ajratish uchun.

### `TunError`

Shartnoma umumiy xato. Backend operatsion tizim xatolarini `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` kabi semantik variantlarga xaritalaydi; tasniflanmagan xatolar `Io` sifatida qoldiriladi.

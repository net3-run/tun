# itun_win

Windows Wintun umumiya xotira halqasi va IP Helper boshqaruv orqasi.

`wintun.dll` ni dinamik yuklab, o'qish voqelarini `hio` IOCP kutish paket mexanizmi bilan ulaydi va umumiya halqa bilan hovuz paketi orasida zarur nusxani amalga oshiradi.

Boshqaruv qismi interfeys LUID asosida IP Helper'ga murojaat qiladi, MTU ni sozlaydi, takroriy manzil aniqlashni o'chiradi va IPv6 manzillar hamda yo'nalishlarni boshqaradi.

## Ish samaradorligi baholashi

${ ./bench.md }

## Asosiy imkoniyatlar

### Wintun dinamik bog'lanishi

`Wintun` birinchi ishlatishda kutubxonani yuklab, barcha kirish nuqtalarini tahlil qiladi; issiq yo'l faqat funksiya ko'rsatkichlarini chaqiradi.

Standart yuklash tartibi:

1. `ITUN_WINTUN_DLL` atamali o'zgaruvchan belgi ko'rsatgan yo'l.
2. Ijrochi faylning joylashgan direktoridagi `wintun.dll`.
3. Tizim standart qidiruv tartibi.

Birinchi ikki qadam avval bajariladi — bu, shafqatsiz `PATH` elementlari oddiy fayl nomi orqali DLL'ni o'zlashtirishidan saqlanish uchun; standart qidiruvni to'liq chetlab o'tish kerak bo'lsa, joylashtirishda atamali o'zgaruvchan belgini sozlash yoki DLL'ni ijrochi fayl yoniga qo'yish lozim.

Xuddiy nomdagi adapter allaqachon mavjud bo'lsa, to'g'ridan-to'g'ri ochiladi, aks holda yaratiladi; adapter GUID nomi asosida hosil qilinadi, qayta ishga tushgandan keyin identifikatsiya barqaror qoladi.

Wintunda har bir adapterda faqat bir juft umumiya halqa mavjud, shuning uchun `queue_cnt` qanday sozlanishidan qat'i nazar, faqat bir navbat ochiladi; ko'p yadroli ishlash yuqori qatlam tomonidan oqim xeshi asosida tarqatiladi. Bir adapter faqat bitta seansga ruxsat beradi, xuddiy nomdagi adapter boshqa jarayon tomonidan ochilsa, `AlreadyExists` qaytariladi.

### Paket qabul qilish

`WinTunQueue` qabul qilish halqasidan paket olib, tahlil qilib IPv6 ni filtrlashdan keyin hovuz paketiga nusxalaydi, so'ngra halqa o'rnini darhol ozod qiladi.

Halqa bo'sh bo'lsa, seansning read-wait voqeasi `hio` IOCP kutish paket ko'prigi orqali topshiriladi, polling ulani band qilmaydi. Sinxron voqealar uzilish yoki xatolikni xabar bermaydi, shuning uchun kutish 1 soniyalik chekka ega; keyingi paket qabul qilishda yo'qolib ketgan adapter `ERROR_HANDLE_EOF` ga aylantiriladi va doimiy osilib qolmaydi.

Bitta paket qabul qilishda eng ko'p 64 marta davr ishlanadi, filtrlash to'stini butun yadro band qilib qolishdan saqlanish uchun; faqat shu davrda hali paket olinmagan bo'lsa kutiladi, paket olingan bo'lsa darhol chaqiruvchiga qaytariladi.

### Paket yuborish

Wintunda segmentatsiya yoki tekshiruv summasi offload yo'q; yuborishdan oldin `wire_ready` orqali GSO super-paket oddiy segmentlarga bo'linadi va tekshiruv summalari to'ldiriladi.

Keyin har bir paket uchun yuborish halqasida o'rin ajratiladi, yuklama nusxalanadi va topshiriladi:

- Halqa to'la bo'lsa, bir necha marta boshqaruv taqdim etiladi, adapter ulaniga bo'shatish uchun vaqt beriladi.
- Hali to'la bo'lsa, qolgan paketlar keyingi davrgacha saqlanadi va yuborilgan son qaytariladi.
- Bo'sh yuklamali paket to'g'ridan-to'g'ri iste'mol qilingan deb hisoblanadi.

Xatolikda topshirilgan oldingi paketlar partiya tashqarisida saqlanadi; chaqiruvchi bu yo'nalishlarni tashlaydi, qayta urinishda takrorlanishning oldini olish uchun.

### Boshqaruv qismi

`WinTunCtl` interfeys LUID asosida manzilga tushiriladi; adapter nomini o'zgartirish buyruqlarni boshqa interfeysga yo'naltirmaydi.

Ochilganda interfeys qatori quyidagicha sozlanadi:

- `DadTransmits = 0`, yangi manzil uchun takroriy manzil aniqlashni kutish talab qilinmaydi.
- Yo'nalish e'lonlari hamda boshqariladigan/holatli sozlamalar o'chiriladi; tizim kanallarga joylashtiradigan va keyinchalik o'chirib tashlaydigan manzillardan saqlanish uchun.
- `NlMtu` sozlamalar qiymatidan foydalaniladi.

Manzillar va yo'nalishlar surati ochilishda yadrodan qayta yuklanadi, shuning uchun qurilmani qayta ochish idempotentlikni saqlaydi:

- Manzil qo'shilganda u allaqachon mavjud bo'lsa, lekin prefiks farq qilsa, mavjud qator o'qilib yangi prefiks bo'yicha yangilanadi.
- Mavjud bo'lmagan manzilni o'chirish muvaffaqiyat deb hisoblanadi.
- Yo'nalishlar interfeys, maqsad prefiksi va keyingi sakrash asosida manzilga tushiriladi; faqat `MIB_IPPROTO_NETMGMT` on-link qatorlari o'rnatiladi va o'chiriladi.
- Yo'nalishni o'chirishda faqat suratda qayd etilgan maqsad prefikslari yuboriladi; `open` dan keyin boshqa jarayonlar tomonidan yaratilgan qatorlarni tasodifan o'chirishdan saqlanish uchun.
- Tizim interfeys manzillari uchun avtomatik yaratgan qatorlar o'zgartirilmaydi hamda o'chirilmaydi.
- Windows yo'nalish qatorlarida afzallik berilgan manba maydoni yo'q; `pref_src` faqat kesh farqlarida ishtirok etadi, metric to'qnashuv qatorlarida so'ralgan qiymatga yozib qaytariladi.

## Ishlatish

Standart qidiruv tartibidan ochish:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL yo'lini ko'rsatish:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Yo'l mavjud bo'lmasa yoki kutubxona yuklab bo'lmasa LibLoad qaytariladi.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Paket qabul qilish va yuborish boshqa orqalar bilan bir xil:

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

## Ruxsatlar va joylashtirish

Wintun adapterini yaratish yoki ochish, interfeys va IP Helper manzil/yonalishlarini sozlash uchun administrator ruxsatlari talab qilinadi.

`wintun.dll` dastur bilan birga joylashtirilishi shart; yuklash xatoligida `Error::LibLoad`, kirish nuqtasi yetishmaganda `Error::Symbol` qaytariladi. Ruxsatlar yetarli bo'lmasa Win32 holati `TunError::PermissionDenied` ga o'xshatiladi.

crate o'zi ruxsatni oshirmaydi va haydovchi paketini o'chirmaydi: Wintun haydovchisi mashina darajasidagi umumiy resurs hisoblanadi va joylashtiruvchi tomonidan boshqariladi.

## Interfeys

### `itun_win::open`

Standart qidiruv tartibidan Wintun'ni yuklab, adapterni ochadi yoki yaratadi, seansni ishga tushiradi va `(WinTunCtl, Vec<WinTunQueue>)` qaytaradi. Sozlamalar noto'g'ri, geometriya hovuz blokidan katta, kutubxona yuklash xatoligi yoki Win32 chaqiruv xatoligida xatolik qaytariladi.

### `itun_win::open_with_dll`

`open` bilan bir xil, lekin DLL ni aniq yo'l orqali yuklaydi; yo'l mavjud bo'lmasa `LibLoad` qaytariladi.

### `DLL_ENV`

DLL yo'lini almashtriradigan atamali o'zgaruvchan belgi nomi, qiymati `ITUN_WINTUN_DLL`.

### `WinTunQueue`

`TunQueue<Batch = PktBatch>` amalga oshiriladi, `queue_idx` doim 0 ga teng. Paket qabul qilishda hovuz paketiga nusxalanadi, yuborishda paket bo'linib umumiya halqaga yoziladi.

### `WinTunCtl`

`TunCtl` amalga oshiriladi, `name`, `if_idx`, `mtu`, `set_mtu`, manzil va yonalishlarni qo'shish/o'chirish hamda qayta o'qish taqdim etiladi. MTU ochilganda qiymatidan yuqori bo'lmasligi kerak; allaqachon mavjud bo'lmagan manzil yoki yonalishni o'chirish muvaffaqiyat deb hisoblanadi.

## Bog'liqliklar

- [itun_trait](https://crates.io/crates/itun_trait): navbatlar, boshqaruv qismi va manzil turlari.
- [itun_pkt](https://crates.io/crates/itun_pkt): hovuz, IPv6 tahlil va `wire_ready` segmentatsiyasi.
- [hio](https://atomgit.com/net3/hio): `watch` xususiyati taqdim etadigan IOCP kutish paket ko'pri.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun yuklash va IP Helper chaqiruvlari.

## Ish samaradorligi baholashi tafsilotlari

${ ./bench/detail.md }

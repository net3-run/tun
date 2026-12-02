# itun_pkt

Toza IPv6 virtual tarmoq interfeyslari uchun paket havuzi, sarlavha tahlili, shovqin filtrlash, kontrol' yig'indi va GRO/GSO dvigateli.

Platforma orqa tomon uni yuborish va qabul qilishni o'tkazish uchun ishlatadi; virtual tarmoq esa unda qoplash va segmentatsiyani amalda. Ikkala tomon bir xil bufer geometriyasini ulashadi, issiq yo'lda yuklamani ko'chirish yoki nollashga yo'l bermaydi.

[hio_buf](https://crates.io/crates/hio_buf) asosidagi yakka yadroli xotira havuzi; sahifaga mos bloklar bo'yicha darajalar ajratiladi.

## Ishlash samaradorligi baholash

${ ./bench.md }

## Asosiy qobiliyatlar

### Nollashsiz buferlar

`PktPool` `hio_buf::BufPool` ni paketlar talab qiladigan to'rtta o'lcham darajasigacha toraytiradi; ajratish bir marta `alloc_one` orqali amalga oshiriladi.

`PktBuf` yuklama boshlanishi, uzunligi va tashkil etilgan oralik `init_lo..init_hi` ni saqlaydi. Yangi bloklar nollanmaydi; faqat API tashkil etilmagan baytlarni `&[u8]` sifatida ochish shart bo'lganda mos chegaralar to'ldiriladi, shuning uchun paket qabul yo'li hech qanday nollash oqimini keltirib chiqarmaydi.

Sarlavha va tuga zaxiralari ikkalasi ham ko'rsatkich siljishi sifatida ishlaydi: `push_head` / `pull_head`, `push_tail` / `pull_tail` tahrirlari yuklamani ko'chirmaydi; `spare_head_mut` va `spare_tail_mut` tasdiqlashdan oldin zaxira maydonga to'g'ridan-to'g'ri yozadi.

Standart sarlavha zaxirasi 128 bayt, tuga zaxirasi 32 bayt; bir xavfda 64 ta slot oldindan ajratiladi. `block_byte` berilgan geometriya tushadigan havuz blok o'lchamini qaytaradi; `block_cap` shu blokdan sarlavha va tuga zaxiralari ayirilgach qoladigan yuklama sig'imini qaytaradi; `cfg_fits_block` paket qabul geometriyasi eng katta havuz blokka (IPv6 o'z uzunlikdagi sarlavhasi bilan) sig'ishini tekshiradi; `max_block_byte` havuz blokining yuqori chegarasini beradi.

### Tahlil va filtrlash

`Ipv6View::parse` o'z uzunlikdagi IPv6 sarlavhasiga bitta chegara tekshiruvidan o'tkazadi va sarlavhada e'lon qilingan yuklama uzunligiga qarab ko'rinishni qisqartiradi; versiya 6 bo'lmasa yoki e'lon qilingan uzunlik buferdan ortiq bo'lsa `None` qaytaradi.

`flow_hash` faqat bir paket bilan o'zgarmaydigan maydonlarni xeshlaydi: oqim belgisi, manba/manzil manzillari, keyingi sarlavha, shuningdek o'z uzunlikdagi sarlavhadan keyin to'g'ridan-to'g'ri turgan TCP/UDP/SCTP portlari. Yuklama uzunligi, trafik klassi va sakrash soni ishtirok etmaydi, shuning uchun bir xil oqimga mansub turli o'lchamdagi paketlar bir xil navbatga tushadi.

Port o'qish transport qatlami sarlavhasi o'z uzunlikdagi sarlavhadan keyin to'g'ridan-to'g'ri kelishini talab qiladi; kengaytirilgan sarlavhalar mavjud bo'lganda `src_port` va `dst_port` `None` qaytaradi, sarlavha yurishini bajarmaydi.

`should_keep` faqat manzil bo'yicha filtrlaydi, chunki manzil paketing ushbu mashinaga yuborilishini belgilaydi. `FilterCfg::strict` `fe80::/10` va `ff00::/8` ni birga tashlab yuboradi; IPv6 bo'lmagan paketlar doim tashlanadi.

### Oqim identifikatsiyasi

`FlowKey` — GRO va mux o'zaro ulashadigan oqim identifikatsiyasi. `FlowKey::new(src, dst)` ikkita `u128` manzil asosida faqat manzil juftligidan iborat kalit tuzadi; `addr_hash` manzil juftligining xeshini qaytaradi, mux oqim keshi undan guruh tanlashda foydalanadi. Maydonlar ichki amaliyotga tegishli, ochiq interfeysga kirishmaydi.

### Kontrol' yig'indi

Kontrol' yig'indi tadbiri RFC 1071 bo'yicha yagona tartibdagi 32 bitlik so'zlarni 8 ta parallel `u64` yig'ish kanallarida hisoblaydi, so'ng 16 bitgacha qisqartiradi, uzun bog'liqlik zanjirlaridan qochadi va avtomatik vektorlashni osonlashtiradi.

- `inet_csum` bir qator baytlarni chaqiruvchi beradigan boshlang'ich yig'indiga qo'shadi.
- `ipv6_pseudo_sum` IPv6 pseudo-sarlavhasini yig'adi; `compute_partial_csum` offload qurilmasi to'g'ridan-to'g'ri davom ettirishi mumkin bo'lgan qisman yig'indini qaytaradi.
- `fill_l4_csum` o'z uzunlikdagi IPv6 TCP/UDP paketlarini qabul qiladi, kontrol' yig'indi maydonini joyida nolga olib to'liq qiymatni yozadi; sarlavha qisqartirilgan bo'lsa, uzunlik maydonlari ziddiyatli bo'lsa yoki protokol qo'llab-quvvatlanmasa `false` qaytaradi va paketni o'zgarmas qoldiradi.
- Hisob natijasi 0 bo'lsa `0xffff` yoziladi, qaramchi tomon nol maydonni "kontrol' yig'indi o'chirilgan" deb talqin qilmasligi uchun.

### Qabul agregatsiyasi

`GroTable::coalesce` bir xavf ichida olti elementli to'plam (shu jumladan `NetId`) bo'yicha bir xil oqim segmentlarini chiziqli birlashtiradi, omon qolgan paketlarning asl tartibini saqlaydi va birlashtirib tashlangan segmentlar sonini qaytaradi.

Faqat ma'lumot olib boradigan TCP ACK segmentlari birlashtiriladi; qo'liq, zanjir bo'lish va boshqa belgilar bor segmentlar ishtirok etmaydi. UDP asosiy rejimda birlashtirilmaydi; `coalesce_with(batch, true)` orqali yoqiladi, bu UDP segmentatsiya offloadi kelishilgan yuborish yo'llari uchun mo'ljalangan.

Agregatsiya IPv6 16 bitli yuklama uzunligi cheklovi va havuz blok chekloviga bo'ysunadi: cheklovi oshilganda joriy agregatsiya tugaydi, keyingi segmentlar yangi agregatsiya boshlanishi bo'ladi. O'zgartirilgan har bir agregat xavf oxirida bir marta transport qatlami kontrol' yig'indisini qayta hisoblaydi; o'zgarmagan paketlar asl kontrol' yig'indisini saqlab qoladi.

`UDP_GSO_SEG_MAX` — yadro bir UDP GSO super-paketida qabul qiladigan maksimum segment soni (eski yadroda 64); yuborish tomonidagi agregatsiya shu cheklovdan o'tmasligi kerak.

### Yuborish segmentatsiyasi

`gso_split` bir TCP/UDP super-paketni `PktMeta::gso_size` ga ko'ra bo'lib chiqarilgan xavfga qo'shadi; so'nggi segment qolgan baytlarni oladi. Har bir segment manba paketidan `net_id` va `flow_hash` ni meros qiladi va GSO deskriptorini tozalaydi. `gso_split_with` har bir segment sarlavha va tuga zaxiralarini belgilashga imkon beradi, navbat o'z geometriya va'dasini bajarishi uchun.

`GSO_SEG_MAX` bir marta kengaytiriladigan segmentlar sonini cheklaydi, juda kichik `gso_size` bitta paketni on minglab ajratishlarga olib chiqishidan himoya qiladi. Nol yuklama super-paket ham bir oddiy paket hosil qiladi. TCP segmentlari ketma-ket raqamlarni oshiradi; `FIN`/`PSH` faqat so'nggi segmentda saqlanadi; birinchi segment `CWR` ni saqlaydi.

Segmentatsiya muvaffaqiyatsiz bo'lganda chiqarilgan xavfga allaqachon qo'shilgan oldingi segmentlar hali ham mavjud; chaqiruvchi xavfni qaytarib yuborishi yoki butunlay tashlab yuborishi shart, yarim tayyor xavfni simmaga chiqarib bo'lmaydi.

`wire_ready` butun xavfni offload qurilmasisiz to'g'ridan-to'g'ri yuboriladigan ko'rinishda qayta yozadi: super-paketlar asl tartibda segmentlarga almashtiriladi, kutib turgan kontrol' yig'indilar joyida to'ldiriladi. Qayta yozib bo'lmaydigan paketlar xavftan olib tashlanadi, butun muddat muvaffaqiyatsiz bo'lishi o'rniga, chunki qolgan har bir paket asl ko'rinishida simmaga chiqishi shart. Xavfta offload paketlar bo'lmasa faqat har bir paket uchun bitta deskriptor tekshiruvi bajariladi, ma'lumotga tegilmaydi.

### Test vositalari

`test-util` xususiyati kontrol' yig'indisi to'g'ri bo'lgan `udp6`, `udp6_flow`, `tcp6` paket quruvchilarini va manzillar va portlarni almashtirib kontrol' yig'indisini qayta hisoblaydigan `echo_swap` ni taqdim etadi; testlar, namunalar va benchmark to'plamlari uchun biriktirilgan.

## Foydalanish

Quyidagi oqim `examples/pkt_pool.rs` bilan mos: havuzdan bir paket ajratish, IPv6/UDP yuklamani yozish, sarlavhani tahlil qilish, so'ng kontrol' yig'indisini to'ldirish.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("IPv6 paket emas")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Kontrol' yig'indi maydoni aslida nol edi; fill_l4_csum uni joyida to'ldiradi.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Kontrol' yig'indi hisoblash muvaffaqiyatsiz".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfeys

### `PktPool::alloc_one`

`headroom + tailroom + cap` bo'yicha eng kichik mavjud o'lcham darajasini tanlab bir bo'sh paket ajratadi. Uchala ham nol bo'lsa, qo'shish osib ketse yoki daraja sig'masa `NoSpace` qaytaradi. Daraja so'ralgandagidan katta bo'lishi mumkin; oshiq qism tuga zaxiraga qo'shiladi.

### `PktBuf::rx_buf_mut`

`head - prefix` dan blok oxirigacha yoziladigan oynani qaytaradi; baytlar "mumkin tashkil etilmagan" holatda qoladi. Orqa tomon yadro o'qish ko'rsatkichini shu oynaga to'g'ridan-to'g'ri qo'yadi, oldindan nollamasdan.

### `PktBuf::commit_rx`

Qabul chaqiruvi qaytgach, aslida yozilgan `total` bayt yuklama sifatida tasdiqlanadi va boshlanish `prefix` ga oldga siljitiladi. Bu `unsafe` usul: `true` qaytalganda yadro shu oyna tashqisidagi `total` bayt ni allaqachon tashkil etgan bo'lishi shart.

### `PktBuf::put_payload`

Bir qator baytlarni yuklama tugasiga qo'shadi, zaxira maydonga to'g'ridan-to'g'ri yozadi, oldindan nollamasdan. Joy yetishmasa `false` qaytaradi, paket o'zgarmas qoladi.

### `PktBatch`

`new` bir xavf slotlarini oldindan ajratadi; `with_capacity` sig'imni moslashtiradi; `drain` va `drain_prefix` asosiy vektor saqlanib uning elementlari tozalanadi; `retain` shartlarni qonaydigan paketlarni joyida saqlab qoladi. Xavf shunda `TunBatch` ni ham amalda qiladi, shuning uchun `alloc_one` to'g'ridan-to'g'ri egasi havuzdan ajrata oladi.

### `Ipv6View::parse`

O'z uzunlikdagi IPv6 sarlavhasini tahlil qilib e'lon qilingan yuklama uzunligini tekshiradi. Qaytilgan ko'rinish paket old qismini qarz oladi; keyingi o'qish/yozishlar qarzni iloji boricha erta tugatishi kerak.

### `Ipv6View::should_keep`

Manzil bo'yicha saqlab qolishni belgilaydi. Mustaqil `should_keep(pkt, cfg)` ga ekvivalent; u faqat tahlil va tekshiruv kombinatsiyasi.

### `Ipv6View::flow_hash`

Oqim xeshini qaytaradi, navbat tanlash va oqim yo'l qo'shiqligini saqlash uchun. Kengaytirilgan sarlavhalar xatoga olib bormaydi; port qismi faqat o'qib bo'lmaydigan deb talqin qilinadi.

### `FlowKey`

GRO va mux o'zaro ulashadigan oqim identifikatsiyasi. `FlowKey::new(src, dst)` ikkita `u128` manzil asosida faqat manzil juftligidan iborat kalit tuzadi; `addr_hash` manzil juftligining xeshini qaytaradi, mux oqim keshi undan guruh ajratishda foydalanadi. Maydonlar ichki amaliyot, ochiq interfeysga kirmaydi.

### `fill_l4_csum`

O'z uzunlikdagi IPv6 TCP/UDP paketlari uchun kontrol' yig'indisini to'ldiradi. Faqat ushbu crate to'liq decode qila oladigan transport qatlami sarlavhalarini qabul qiladi; boshqa protokollar yoki nosoz paketlar uchun `false` qaytaradi.

### `GroTable::coalesce`

Joyida agregatsiya qilib birlashtirilgan sonini qaytaradi. `coalesce_with(batch, udp)` UDP ning birlashtirilishini boshqaradi; UDP segmentatsiya offloadi kelishilmagan yuborish yo'llari uchun `false` berish kerak.

### `gso_split` / `gso_split_with`

Deskriptor bo'yicha super-paketni bo'lib chiqarilgan xavfga qo'shadi. Asosiy rejimda 128/32 bayt zaxiralardan foydalanadi; navbat boshqa geometriya va'dasiga ega bo'lsa `gso_split_with` dan foydalaning.

### `GSO_SEG_MAX`

Bir marta `gso_split` kengaytiradigan segmentlar sonining chegarasi, 2048 ga o'zlashtirilgan.

### `wire_ready`

Xavftagi barcha GSO yoki kutib turgan kontrol' yig'indiga ega paketlarni to'g'ridan-to'g'ri simmaga chiqariladigan oddiy paketlarga qayta yozadi. Offload paketlar bo'lmasa xarajat har bir paket uchun bitta deskriptor tekshiruvidan iborat.

### Kontrol' yig'indi yordamchi funksiyalari

- `inet_csum(data, initial)`: bir qator baytlarni RFC 1071 bo'yicha chaqiruvchining 64 bitli boshlang'ich yig'indiga qo'shadi.
- `csum_fold(acc)`: 64 bitli yig'uvchini 16 bitli birinchi to'rtlik qoldiq yig'indisigacha qisqartiradi.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6 pseudo-sarlavhasining qisman yig'indisi.
- `compute_partial_csum(...)`: offload qurilmasi to'g'ridan-to'g'ri davom ettirishi mumkin bo'lgan kontrol' yig'indi urug'ini qaytaradi.

### Protokol doimiylari

`IPV6_HDR_LEN` 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` mos ravishda 6, 17, 58; paket qurish va tahlil qarorlari uchun ishlatiladi.

### Geometriya va filtrlash yordamchi funksiyalari

- `block_byte(headroom, tailroom, mtu)`: shu geometriya tushadigan havuz blok bayt sonini qaytaradi; sig'masa `None` qaytaradi.
- `block_cap(headroom, tailroom, mtu)`: shu havuz blokdan sarlavha va tuga zaxiralari ayirilgach qoladigan yuklama sig'imini qaytaradi; sig'masa `None` qaytaradi.
- `cfg_fits_block(headroom, tailroom, mtu)`: paket qabul geometriyasi eng katta havuz blokka sig'ishini tekshiradi, IPv6 o'z uzunlikdagi sarlavha hisobga olingan.
- `max_block_byte()`: havuz blok yuqori chegarasi.
- `should_keep(pkt, cfg)`: bir paket saqlab qolinishini tahlil qilib belgilaydi; `FilterCfg::strict()` link-local va multimanzil manzillarni tashlab yuboradi.

### Test paket quruvchilari

`test-util` xususiyati `udp6`, `udp6_flow`, `tcp6` va `echo_swap` ni eksport qiladi. Ular kontrol' yig'indisi to'g'ri paketlar hosil qiladi; testlar, namunalar va benchmark to'plamlari uchun qayta ishlatiladi, chiqish buildiga kirmaydi.

## Bog'liqliklar

- [itun_trait](https://crates.io/crates/itun_trait): paket va xavf shartnomalari, `PktMeta` va `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): sahifaga mos blok havuzi va o'lcham darajalari.
- [ihash](https://crates.io/crates/ihash): oqim xeshi.

## Ishlash samaradorligi tafsilotlari

${ ./bench/detail.md }

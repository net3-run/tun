# itun_mux

Bir nechta mustaqil virtual tarmoq bitta TUN qurilmasini qayta ishlata oladi.

Boshqaruv qatlami avval har bir tarmoq manzillari va marosim oldi qismlarining bir-biriga mos kelmasligini isbotlaydi, so'ng har bir o'zgarishni minimal delta'ga qisqartiradi; ma'lumotlar qatlami manzil bo'yicha eng uzun oldi qism moslash orqali oqimni ajratadi va chegaralangan oqim keshi orqali tasdiqlangan yo'nalishlarni mos tarmoqqa mahkamalaydi.

Bitta xostda bir nechta overlay tarmoq ishlatib, barcha trafik bitta virtual tarmoq kartasi va bitta yadroga bog'langan yuborish–qabul qilish sikli orqali ulashishni talab qiladigan holatlar uchun mos.

## Ishlash bahosi

${ ./bench.md }

## Asosiy imkoniyatlar

### Mutxollik taleplari

`MuxClaim` bir tarmoq band qiladigan mahalliy manzil, marosim va MTU'ni tasvirlaydi. Ikkala to'plam ham to'plam sifatida qabul qilinadi: tartiblash, takrorlarni olib tashlash so'ng solishtirish; chaqiruvchi tomon berilgan tartib delta'ga ta'sir qilmaydi.

Bir talep ichida bir xil manzil uchun faqat eng keng oldi qism saqlanadi, bir xil manzil oldi qismi uchun faqat eng past metric saqlanadi; bu yadro nihoyat saqlaydigan yozuvlar bilan mos.

`ClaimTable::upsert` avval barcha tekshiruvlarni bajaradi, so'ng bitta martaba tasdiqlaydi:

- Manzil e'lon qilinadigan bo'lishi shart; link-local, multicast, loopback va belgilanmagan manzillar `NotSupported` qaytaradi.
- Marosimning afzal manbai shu tarmoq manzillariga tegishli bo'lishi kerak, aks holda `Conflict` qaytariladi. Yadro manzil yo'qolishida marosim afzal manbazini buzadi; boshqa tarmoq shu manzilni olib tashlarsa, bu talep qurilmadan doimiy uzoqda qoladi va keyinchalik delta tuzatolmaydi.
- Yangi talep qolgan tarmoqlarning manzil va marosim oldi qismlari bilan mos kelmasligi kerak, aks holda `Conflict` qaytariladi; rad etilgan talep yarim joylashtirilmaydi.

Manzil oldi qismi almashganda uni mahkamalagan marosim ham birga yoziladi, afzal manbaz manzil qayta o'rnatilgandan keyin tiklanadi; manzil doimiy olib tashlanganda, shu tarmoq uni mahkamalagan marosimlarning afzal manbai to'lanadi.

### Minimal delta va xatolarni tuzatish

`MuxDelta` faqat haqiqatan o'zgargan yozuvlarni olib boradi: manzil qo'shish/olib tashlash, marosim qo'shish/olib tashlash, yangi minimal MTU yoki "so'nggi MTU e'lon qilgan tarmoq ketdi" belgisi.

`ClaimTable::sync_ctl` delta'ni sinxron qurilma idishiga qaytaradi; uchinchi parameter qurilma ochilgandagi MTU — so'nggi MTU e'lon qilgan tarmoq ketganda uning yordamida tiklanadi.

- Qaytarishdan oldin delta hali ham joriy jadvalga mos ekanligi tekshiriladi, ulashilgan MTU shu jumla. Jarayonda yangi talep delta hosil qilgan bo'lsa, eski delta `Superseded` qaytaradi va qurilmani eski holatga qaytarmaydi.
- Manzil va marosimlar avval joylashtiriladi, MTU oxirida yuboriladi; qurilma MTU'ni rad etgan taqdirda shu delta ichidagi manzil va marosimlar birga bekor qilinmaydi.
- Olib tashlash qo'shishdan oldin bajariladi, manzil ikki marta paydo bo'lmaydi; qurilma allaqachon mos yozuvlarni o'tkazib yuboradi, shuning uchun bir delta'ni qayta qaytarish idempotent.
- Manzil olib tashlanishda uni mahkamalagan marosimning afzal manbai to'lanadi, shuning uchun marosim snapshot manzil bosqichidan keyin o'qiladi va keyingi qo'shish shu qatorni qayta yozishi mumkin.

Har qanday qadam xatolik jadvalni tuzatish kerak ekanligini belgilaydi. Keyingi talep o'zgarishi joriy barcha yozuvlarni qayta hisobot qiladi va xato delta'da to'lib ketmagan olib tashlarni to'ldiradi; aks holda olib tashlangan tarmoq manzil yoki marosimlari qurilmada doimiy qoladi.

`ClaimTable::submit` asinxron `CtlSink` orqali yuboradi va bir xil yangilik tekshirish hamda xatoni hisobga olishdan foydalanadi. `MuxDelta::submit` jadvalga kirib bo'linadigan bo'sh yuborish kirish nuqtasi: u qurilma snapshotini solishtira olmaydi yoki delta hali ham joriy ekanligini tekshira olmaydi, faqat `ClaimTable` olib bo'linadigan joylar uchun mos.

### Qulfiz ajratish

`MuxRouter` oldi qism uzunligi bo'yicha hash idishlari tuzadi, eng uzundan qisqasiga so'rov yuboradi; bir oqim manzil manzil mos oldi qism ichida bo'lmasa, u mos tarmoqqa tegishli bo'lishi shart.

Yuborish va qabul qilish yo'llarida qulf olinmaydi, atomar o'zgaruvchanlar tegishilmaydi, paket-baho'luk heap ajratish qilinmaydi va o'rtacha vaqtinchi partiya orqali o'tilmaydi:

- `dispatch_rx` manzil bo'yicha tarmoq tanlaydi, manzil tegishlilikni tekshiradi, `PktMeta::net_id` yozadi, so'ng asl tartib bilan callback'ga topshiradi.
- `collect_tx` faqat manzil yuboruvchi tarmoqqa tegishli ekanligini tekshiradi. Virtual tarmoq qurilma idishini ushlab turuvchi bir xil jarayon kodi; manzil aldash bu qatlamda himoya qilinadigan chegara emas; faqat manzilni tekshirish tarmoqlarga link-local manzil qonuniy foydalanishiga ruxsat beradi.

`FlowCache` `itun_pkt::FlowKey` manzil jui kalit sifatida ishlatadi, `addr_hash` guruh tanlash uchun, 4-yollu guruh assotsiativ, doimiy yuqori chegara `FLOW_CACHE_LIMIT` (4096 yozuv), yozuvlar `FLOW_TTL_SEC` (180 soniya) davomida ishlatilmaganda muddati o'tadi. Tiplar `itun_pkt` tomonidan ta'riflanadi, `itun_mux` bir xil nomli tipni eksport qilmaydi. Butun jadvalni tozalash avlod raqami orqali doimiy vaqtda bajariladi, heap'ga tegilmaydi.

Oldi qism ro'yxati o'zgarmagan issiq yangilash (masalan, faqat MTU sozlash) oqim keshini saqlaydi; har qanday oldi qism o'zgarishi keshini tozalaydi, chunki keshdagi tarmoq uni mahkamalagan manzilga ega bo'lishni to'xtatgan bo'lishi mumkin.

### Façade

`Mux` bir vaqtning o'zida `ClaimTable` va `MuxRouter` ni tutadi. Bir talep o'zgarishi boshqaruv jadvalini, marosim oldi qismini va delta'ni birga yangilaydi, faqat jadvalni yangilab marosimni unutmab trafik olib tashlangan tarmoqqa davom etishini oldin oladi.

Ikki obyekt mustaqil ishlatish ham saqlanadi: turli yadrodan boshqaruv va ma'lumotlar qatlamini boshqarish kerak bo'lsa, `ClaimTable` va `MuxRouter` ni to'g'ridan-to'g'ri kombinatsiya qiling.

## Ishlatish

Quyidagi oqim `examples/claim_router.rs` bilan mos: ikkita mos kelmas oldi qism e'lon qilinadi, to'qrishtamas talep rad etilgani tekshiriladi, so'ng paketlar manzil oldi qismiga qarab mos tarmoqqa topshiriladi.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// IPv6/UDP paket quriladi; ajratish faqat manzilni o'qiydi, transport qatlami chekinimini tekshirmaydi.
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
    "net_a +{} manzil +{} marosim; net_b +{} manzil +{} marosim; amaldagi MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Bir manzil yoki marosim faqat bitta tarmoqqa tegishli; mos kelgan taleplar joylashtirishdan oldin rad etiladi.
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
    println!("marosim {net:?} ga, yuk {} bayt", pkt.payload().len());
  });
  Ok(())
}
```

Delta'ni qurilmaga joylashtirishda sinxron idish ishlatiling:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Uchinchi parameter qurilma ochilgandagi MTU; so'nggi MTU talepi ketganda uning yordamida tiklanadi.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfeys

### `ClaimTable::upsert`

Bir tarmoq to'liq talepini almashtirish va minimal delta qaytarish. Tekshiruv xatosida jadval ham, qurilma ham o'zgarmaydi.

### `ClaimTable::add_addr` / `del_addr`

Mavjud talep ustiga bir manzil qo'shish/olib tashlash va delta qaytarish. Manzil allaqachon talep ichida yoki mavjud bo'lmasa bo'sh delta qaytariladi, tizim chaqiruvi bo'lmaydi.

### `ClaimTable::add_route` / `del_route`

Mavjud talep ustiga bir marosim qo'shish/olib tashlash va delta qaytarish. Marosim avval tarmoq manzili bo'yicha normallashtiriladi, so'ng solishtirishda ishtirok etadi.

### `ClaimTable::remove`

Bir tarmoqni olib tashlash, u band qilgan barcha manzil va marosimlarni qaytarish.

### `ClaimTable::claim` / `effective_mtu`

Bir tarmoq joriy talepini va barcha ulangan tarmoqlar taleplarining minimal MTU'ni o'qish.

### `ClaimTable::sync_ctl`

Delta'ni `TunCtl` ga qaytarish. Avval yangilik tekshiriladi, xatoda tuzatish kerak holati yoziladi; MTU oxirida yuboriladi.

### `ClaimTable::submit`

Delta'ni `CtlSink` orqali asinxron yuborish; tekshirish va xatoni hisobga olish `sync_ctl` bilan bir xil.

### `MuxDelta::is_empty`

Delta'da hech qanday qurilma amaliyoti yo'qligini aniqlash.

### `MuxDelta::submit`

`ClaimTable` bo'lmaganda delta'ni to'g'ridan-to'g'ri yuborish: avval olib tashlash, so'ng qo'shish, oxirida MTU. Yangilikni tekshira olmaydi; takror yuborish faqat qurilma amaliyotlari idempotentligiga tayanadi。

### `MuxRouter::upsert`

Bir tarmoq band qilgan manzil oldi qismlarini o'rnatish yoki almashtirish. Oldi qism ro'yxati normallashtirilgandan keyin solishtiriladi; faqat ro'yxat o'zgarganda idishlar qayta quriladi va oqim keshi to'lanadi.

### `MuxRouter::remove`

Tarmoqni olib tashlash va mahkamalangan oqimlarni tozalash.

### `MuxRouter::dispatch_rx`

Manzil bo'yicha eng uzun oldi qism moslash, manzil tegishlilikni tekshirish, `net_id` yozilgandan keyin callback'ga topshirish. Mos kelmas yoki manzil shu tarmoqqa tegishli bo'lmasa paket tashlanadi.

### `MuxRouter::collect_tx`

Manzili `net` ga tegishli paketlarni tarmoq kartasi chiqish partiyasiga birlashtirish, `net_id` yozish; qolgan paketlar tashlanadi.

### `MuxRouter::flow_len`

Hozirgi mahkamalangan oqimlar sonini qaytarish, kesh tebranishini kuzatish uchun.

### `FlowCache::get` / `insert`

Ochiq kesh so'rov va yozish interfeyslari; kalit tipi `itun_pkt` dan:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Faqat manzil jui kalit; qolgan maydonlar itun_pkt ichki amalga oshirishi.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` vaqt belgisini yangilamaydi; `insert` guruh to'lganda muddati o'tgan yoki eng eski yozuvni yozib ustidan yozadi.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` talep jadvali va marosim oldi qismini birga yangilaydi; rad etilganda ikkala yarmi ham o'zgarmaydi.

## Bog'liqliklar

- [itun_trait](https://crates.io/crates/itun_trait): manzil, marosim, `TunCtl`, `CtlSink` va `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 tahlil, paket partiya va oqim kesh kaliti `FlowKey`.
- [ihash](https://crates.io/crates/ihash): oldi qism jadvali va oqim kesh hash.
- [coarsetime](https://crates.io/crates/coarsetime): oqim kesh uchun xira vaqt skali.

## Ishlash bahosi tafsilotlari

${ ./bench/detail.md }

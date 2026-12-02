# itun_mock

Privilejsiz ikki tomonlama virtual tarmoq adapteri emulyatori.

Xotirada ikkita virtual kanallarni biriktiradi — administrator huquqlari, yadro driveri yoki haqiqiy qurilmasiz to'liq paket qabul qilish, filtrlash, taqsimlash, orqali bosim va boshqaruv paneli jarayonlarini ishga tushiradi.

Birlik testlari, misollar va standart test to'plamlari uchun mos, Miri ostida ham ishlaydi.

## Asosiy imkoniyatlar

### Juft tug'unlar

`MockTunPair::new` `TunCfg` asosida ikki tug'un yaratadi. Har bir tug'un o'ziga xos boshqaruv paneli va `queue_cnt` ta navbatga ega; nom bo'sh bo'lsa, ikki tug'un `mock0` va `mock1` deb nomlanadi, nom sozlangan bo'lsa ikki tug'un bir nomni umumiy ishlatadi, chunki ular bir virtual kanalni tavsiflaydi.

Navbatlar `Rc<RefCell<..>>` asosida qurilgan, butun obyekt `!Send` belgiga ega, uni almashtiradigan bir xotli runtime bilan mos keladi, shuning uchun uni yaratgan xotda qolishi kerak.

### Ma'lumot paneli

Biromonga yuboriladigan paket avval o'sha tomonning o'z shovqin va MTU filtri orqadan o'tadi, so'ng IPv6 beshli tuplog'i bo'yicha hisoblash (hash) orqali qarama-qarshi tomondagi biror navbatga yetkaziladi, haqiqiy ko'p navqatli tarmoq adapterining RSS xatti-harakatini emulyatsiya qiladi.

Pool bloklar qarama-qarshi tomonlar orasida to'g'ridan-to'g'ri uzatiladi, qaytish faqat bitta ko'rsatkichni harakat qilib, yuklama baytlarini nusxalamaydi; blokning oxirgi egasi qo'yib yuborganda asl poolga qaytadi.

Har bir navbatda `QUEUE_CAP` (64) ta paketcha saqlanadi:

- `send_batch` faqat joy bo'lgan va tartib bo'yicha yo'naltirilgan oldingi qismni qabul qiladi; birinchi paket ham sig'masa 0 qaytadi, qolganlari to'plamda qoladi.
- `recv_batch` bo'sh navbatda qarama-qarshi tomon yozib o'tkazguncha kutadi (to'xtatiladi), orqali bosim va bekor qilish xavfsizligini tasdiqlash uchun ishlatilishi mumkin.

Qabul va yuborish ikkala tomonda ham shovqin va MTU oshgan filtri qo'llanadi; haqiqiy backend faqat qabul tomonida filtrlaydi, emulyator esa qattiqroq.

Paket qabul qilinganda yuboruvchi tomonning `PktMeta` (shu jumladan `net_id` va GSO deskriptori) to'g'ridan-to'g'ri qayta ishlatiladi, haqiqiy qurilmada deskriptorni qayta tuzish emulyatsiya qilinmaydi. Qurilmalararo metadatalarga tayanuvchi testlar faqat emulyator uchun amal qiladi.

Har bir tomondagi navbatlar soni `queue_cnt` ga aniq teng, shuning uchun ko'p navqatli taqsimol misollari faqat Linux uchun vakillik qiladi; macOS va Windows haqiqiy backendlari faqat bitta navbat ochadi.

### Boshqaruv paneli

`MockTunCtl` xotirada MTU, virtual IPv6 manzil va marshrut jadvalini saqlaydi, dinamik boshqaruv samaralini real vaqt rejimida qayta o'qib tasdiqlash mumkin. Semantika haqiqiy backend bilan mos:

- Bir manzil — bitta prefix, bir maqsad prefixi — bitta marshrut, o'chirish kimlik asosida amalga oshiriladi.
- Tarmoq ichki, keng yoyilgan (multicast), aniqlash va belgilanmagan manzillar `NotSupported` qaytaradi.
- Manzilni o'chirish mahkumlangan marshrutning asosiy manba qismini tozalaydi.
- `add_route` faqat metric farq qilsa satrni almashtiradi, Linux va Windows bilan mos; macOS eski satrni saqlaydi, metric o'zgartirish uchun `sync_route_li` orqali bitta o'chirish va bitta qo'shish kerak.
- `del_route` maqsad prefixi bo'yicha o'chiradi, macOS va Windows bilan mos; Linux maqsad va metric bo'yicha va faqat snapshot satrlarni o'chiradi.
- Prefixni o'zgartirish asosiy manba qismini tozalamaydi, macOS va Windows bilan mos; Linux esa tozalaydi.
- `norm_route` Linux bo'yicha metric `0` ni `1024` ga aylantiradi.

Emulyator Linux metric bukilish qoidasini qo'llaydi, bir xil deklaratsiya uchun uch backendda solishtirish uyg'unligini ta'minlaydi; `del_addr` mahkumlangan marshrutning asosiy manba qismini tozalaydi, Linux va macOS bilan mos. Qat'iy Linux marshrut o'chirish semantikasi kerak bo'lsa, mux testlaridagi qurilma o'rinbosarisidan foydalaning.

Ochildigida `vnet_hdr` ning 10 baytlik sarlavha zaxirasi va navbatlar sonining 256 yuqori chegarasi tekshiriladi, Linux bilan mos. `set_mtu` IPv6 minimal qiymatdan past yoki ochilganda MTU dan yuqori qiymatlarni rad etadi: qabul oyna ochilganda aniqlashtirilgan, haqiqiy qurilma kabi faqat qayta ochib kengaytirish mumkin.

## Ishlatish

Pastdagi oqim `examples/pair_echo.rs` bilan mos: bir tomondan manzil qo'shiladi, qarama-qarshi tomondan IPv6/UDP paket yuboriladi, qarama-qarshi tomonda qabul qilinadi va boshqaruv paneli qayta o'qiladi.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// IPv6/UDP paket yaratadi; emulyatsiya qurilmasi faqat IPv6 sarlavhasi bo'yicha filtrlash va taqsimlash qo'llaydi.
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

    // Qarama-qarshi tomon IPv6 beshli tuplog'i bo'yicha hisoblash orqali yetkazadi, bitta navbat bo'lsa albatta shu navbatga tushadi.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Yuborildi: {sent} paket, qabul qilindi: {got} paket, birinchi yuklama {} bayt",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={} manzil={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfeys

### `MockTunPair::new`

Sozlash bo'yicha ikki tug'un yaratiladi. Sozlash noto'g'ri bo'lsa, qabul geometriyasi pool blokka sig'masa, `vnet_hdr` sarlavha zaxirasi 10 baytdan kam bo'lsa, navbatlar soni 0 yoki 256 dan oshsa xato qaytadi, yarim yaratilgan obyekt qoldirilmaydi.

### `MockSide`

Biromondagi ikkita ochiq maydon: `ctl` — boshqaruv paneli, `queue_li` — `queue_idx` tartibida joylashgan navbatlar.

### `MockTunQueue::rx_len`

Bu navbatda hozir kutilayotgan paketlar sonini qaytadi. Test `recv_batch` to'xtashidan oldin navbat bo'sh emasligini tasdiqlashi mumkin.

### `QUEUE_CAP`

Bitta qabul navbatining sig'imi, o'zgarmas 64.

### `MockTunCtl`

`TunCtl` ni amalga oshiradi, `name`, `if_idx`, `mtu`, `set_mtu`, manzil va marshrutlarni qo'shish/o'chirish va o'qish, shuningdek `norm_route` ni ta'minlaydi. Qo'shish va o'chirish idempotent, `sync_addr_li` va `sync_route_li` maxsus holatlarsiz muvozanatga keladi.

## Bog'liqliklar

- [itun_trait](https://crates.io/crates/itun_trait): qurilma, navbatlar, boshqaruv paneli va virtual tarmoq shartnomalari.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool bloklar, IPv6 tahlil va shovqin filtri.
- [hio](https://atomgit.com/net3/hio): `sync` xususiyati orqali bir xotli o'g'irish (wake-up) primitivlari.

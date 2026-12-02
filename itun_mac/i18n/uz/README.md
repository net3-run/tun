# itun_mac

macOS `utun` uchun toʻplamli vektor qabul-yuborish va tabiiy BSD boshqaruv qismi.

XNU ning `recvmsg_x` / `sendmsg_x` yordamida bitta tizim chaqiruvda eng koʻp 64 ta maʼlumot paketini koʻchiradi, ikkita `iovec` orqali 4 baytli protokol oilasi sarlavhasini IPv6 yuklamasidan ajratadi; qabul yoʻlida yuklama koʻchirilmaydi va nolga toʻlqinmaydi.

Boshqaruv qismi toʻgʻridan-toʻgʻri BSD `ioctl` va `PF_ROUTE` marshrutlashtirish xabarlaridan foydalanadi, `ifconfig` yoki `route` jarayonlarini ishga turtmaydi.

## Ishlash samaradorligi baholash

${ ./bench.md }

## Asosiy imkoniyatlar

### Toʻplamli qabul-yuborish

Bitta `utun` boshqaruv soketi — bitta navbat demak, sozlangan navbatlar sonidan qatʻi nazar; koʻp yadroli yuk boʻlsa, yuqori qatlam bitta navbatda oqim shaxmati asosida tarqatadi.

`MacTunQueue` ochilganda xususiy `recvmsg_x` va `sendmsg_x` belgilarini aniqlaydi:

- Belgilar mavjud boʻlsa, bitta chaqiruvda eng koʻp 64 ta paket koʻchiriladi.
- Qumqoʻshiq belgilarni yashirsa, avtomatik ravishda har paket uchun bir marta `recvmsg` / `sendmsg` rejimiga qaytadi.

Qabul slotlari oldindan ajratilgan hovuz paketlariga ega; ikkinchi iovec toʻgʻridan-toʻgʻri paket yuklamasiga, birinchi esa 4 baytli protokol oilasi vaqtincha hududiga koʻrsatadi. Yadro yozib boʻlgach faqat haqiqiy uzunlikni tasdiqlaydi, nusxalamaydi va nolga toʻlqinmaydi.

Yuborishda har bir slotda IPv6 oilasi belgisi tiklanadi, soʻngra ikki qismli iovec bilan yuboriladi; bitta qabur davri bu vaqtincha slotlarni yozib chiqadi, shuning uchun har yuborishda ular qayta yoziladi.

Boʻsh navbat `hio` ning kqueue tayyorlik kutilishi orqali tusga tushadi; yangi olingan paket boʻlgan navbat bir necha darhol qayta urinishdan soʻng tusga tushadi. `hio` runtime mavjud boʻlmasa `NotSupported` qaytariladi.

Qabul sloti sigʻdira olishi mumkin boʻlgan kadr uzunligi hovuz bloki dan sarlavha va oxir oʻzlashtirishlari ayirilgach aniqlanadi, shuning uchun `mtu_bound` blok oʻlchamidan kichik boʻlishi mumkin; chegaradan oshgan kadr qabul qilinmaydi.

### Boshqaruv qismi

`MacTunCtl` interfeysning yoqilish–oʻchirilishini, MTU, IPv6 manzil va marshrutlarni boshqaradi:

- Interfeys belgilari va MTU `SIOCGIFFLAGS` / `SIOCSIFMTU` orqali amalga oshiriladi.
- Manzillar `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` orqali amalga oshiriladi; qoʻshilishda `IN6_IFF_NODAD` belgisi qoʻllanadi.
- Marshrutlar `PF_ROUTE` soketdagi `RTM_ADD` / `RTM_DELETE` orqali amalga oshiriladi.

Manzil prefiksini almashtirishda avval eski shakl oʻchiriladi, keyin yangisi qoʻshiladi, chunki Darwin ikkilamchi alias ni qabul qiladi, lekin eski maskani saqlab qoladi. Manzilni oʻchirish yadro marshrut qatorini oʻzgartirmaydi; faqat snapshotda uni mahkamalagan afzal manba tozalantiriladi: yadro shu qatorni saqlab qoladi va tizim boshqa manba manzilni tanlashiga ruxsat beradi, qayta yozish esa marshrutni oʻchirib yuborishi mumkin.

Manzil prefiksini almashtirishda uni mahkamalagan marshrut avval ushlab olinadi, manzil qayta oʻrnatilgach qayta tiklanadi:

- Oʻchirish muvaffaqiyatsiz boʻlsa: snapshot manbasiz shaklga oʻzgartiriladi.
- Oʻchirish muvaffaqiyatli, lekin manba bilan qayta qoʻshish muvaffaqiyatsiz boʻlsa: manzil oq adasi paydo boʻlmasligi uchun manbasiz marshrutni qayta qoʻshishga harakat qilinadi; faqat shu zaxira ham muvaffaqiyatsiz boʻlsa, shu yozuv snapshotdan olib tashlanadi.

Marshrut snapshotida har bir manzil prefiksi uchun faqat bitta yozuv saqlanadi, chunki marshrut soketi manzil va maska boʻyicha moslashadi. Qoʻshilishda `EEXIST` uchrashuv bu prefiks uchun allaqachon marshrut mavjudligini bildiradi, lekin u shu deal orqali oʻrnatilganligi kafolatlanmagan, shuning uchun snapshotga kiritilmaydi; oʻchirishda ham faqat snapshotda roʻyxatlangan manzillar yuboriladi, xostning oʻz marshrutlarini tasodifan oʻchirib yuborilishidan saqlanish uchun.

## Ishlatish

`utun` birlik nomini yadro taqsimlaydi, shuning uchun avval navbat ochilib nom olinadi, soʻngra nom, MTU va navbatim sigʻim yuqori chegarasi boshqaruv qismiga topshiriladi:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Boshqaruv qismi avval MTU ni qoʻllaydi va interfeysni ishga tushiradi.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Paketlarni qabul qilish va yuborish boshqa orqa qismlar bilan bir xil:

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

## Huquqlar

`utun` boshqaruv soketini yaratish, interfeys belgilarini va MTU ni oʻzgartirish, manzil va marshrutlarni qoʻshish–oʻchirish uchun root huquqi talab qilinadi.

Huquqlar yetarli boʻlmasa xato `TunError::PermissionDenied` ga olib kelinadi. crate oʻz-oʻzidan huquqlarni oshirmaydi; tizim xizmati sifatida ishlatish yoki huquqlarni oshirish kerak boʻlganda, `itun` ning `hot` xususiyati bilan [elev](https://crates.io/crates/elev) dan foydalanish mumkin.

## Interfeys

### `MacTunQueue::open`

`TunCfg` asosida bitta `utun` navbatini ochadi. Boʻsh nom yoki `utun` birlik nomini yadroga taqsimlash uchun beriladi, `utun<N>` esa aniq birlikni soʻraydi. Sozlamalar noyagon boʻlsa, paket geometriyasi hovuz blokiga sigʻmasa yoki soket sozlamalari muvaffaqiyatsiz boʻlsa xato qaytariladi; bufer moslash muvaffaqiyatsizligi ochilishga taʼsir qilmaydi.

### `MacTunQueue::name`

Yadro tomonidan taqsimlangan interfeys nomini qaytaradi.

### `MacTunQueue::mtu_bound`

Joriy hovuz bloki va oʻzlashtirishlarni hisobga olib qabul qilish mumkin boʻlgan maksimal MTU ni qaytaradi. Boshqaruv qismi qabul paytida kesiladigan MTU ni rad qilish uchun undan foydalanadi.

### `MacTunCtl::open`

Boshqaruv qismini ochadi, MTU ni qoʻllaydi va interfeysni ishga tushiradi. `max_mtu` odatda `queue.mtu_bound()` sifatida uzatiladi; MTU IPv6 minimal qiymatidan past boʻlsa `InvalidMtu`, yuqori chekaraning ustida boʻlsa `NoSpace` qaytariladi.

### `MacTunCtl` ning `TunCtl` amalga oshirishi

`name`, `if_idx`, `mtu`, `set_mtu`, manzil va marshrutlarni qoʻshish–oʻchirish hamda oʻqib chiqishni taqdim etadi. Manzil va marshrutlarni oʻchirish idempotentdir; marshrutlar manzil boʻyicha moslashadi.

## Bogʻliqliklar

- [itun_trait](https://crates.io/crates/itun_trait): navbat, boshqaruv qismi va manzil turlari.
- [itun_pkt](https://crates.io/crates/itun_pkt): hovuz, IPv6 tahlili, tekshiruv yigʻindisi va boʻlmaslash.
- [hio](https://atomgit.com/net3/hio): `watch` xususiyati orqali taklif qilinadigan kqueue tayyorlik kutilishi.
- [libc](https://crates.io/crates/libc): Darwin boshqaruv soketlari, ioctl va marshrutlashtirish xabarlar.

## Ishlash samaradorligi baholash tafsilotlari

${ ./bench/detail.md }

# itun_linux

Linux uchun ko‘p navbatli va offload orqali tezlashtirilgan native TUN backendi.

`IFF_MULTI_QUEUE` orqali har bir yadroga mustaqil navbat deskriptori biriktiriladi, `IFF_VNET_HDR` orqali paket sarlavhasining zaxira maydonida virtio offload sarlavhasi joyining o‘zida o‘qiladi va yoziladi, native `AF_NETLINK` orqali esa IPv6 manzillari va marshrutlar boshqariladi.

Linux’da har bir yadroga alohida biriktirilgan navbatlar, GSO/GRO offload va tizim chaqiruvlarining kam qo‘shimcha xarajatlarini talab qiladigan overlay tarmoqlari yoki forwarding dasturlarini yaratish uchun mos.

## Samaradorlik sinovlari

${ ./bench.md }

## Asosiy imkoniyatlar

### Qurilma va navbatlar

`LinuxTun::open` TUN interfeysini yaratadi, boshqaruv deskriptori va konfiguratsiyada ko‘rsatilgan sondagi ochilgan navbatlarni qaytaradi. Birinchi navbat interfeysni yaratadi va uning nomini yadro taqsimlaydi, qolgan navbatlar shu interfeysga qo‘shiladi; navbatlar soni 256 tadan oshmaydi.

`vnet_hdr` yoqilganda har bir navbat paket sarlavhasi zaxirasida 10 baytlik `virtio_net_hdr` ni o‘qiydi va yozadi, sarlavha zaxirasi kamida 10 bayt bo‘lishi shart.

Qurilma ochilganda offload imkoniyatlari kelishiladi:

- `TUN_F_CSUM`, `TUN_F_TSO6` va `TUN_F_USO6` so‘raladi.
- Eski yadrolar `TUN_F_USO6` ni rad etsa, faqat TCP offload rejimiga qaytadi va qurilma baribir normal ochiladi; `LinuxTunCtl::udp_gso` UDP segmentatsiya offload mavjudligini bildiradi.
- `vnet_hdr` o‘chirilganda qurilma darajasidagi offload maskasi nollanadi, bunda doimiy interfeys oldingi jarayon konfiguratsiyasini ishlatib qolmaydi.

Ochilganda `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` yordamida qurilma agregatsiyasining yuqori chegarasi “pul bloki − sarlavha zaxirasi − oxirgi zaxira” darajasiga tushiriladi, bu 64 KiB ga yaqin agregatsiyalangan paket o‘qilganda uni sig‘diradigan blok topilmasligining oldini oladi. Eski yadro bu atributni qabul qilmasa, u o‘tkazib yuboriladi; bunda faqat chegaraga juda yaqin bitta agregatsiya yo‘qoladi va ochilishga ta’sir qilmaydi.

### Paket qabul qilish

Navbat deskriptorlari `O_NONBLOCK` bilan ochiladi. Har bir qabul qilishda bitta bloklamaydigan o‘qish urinishi amalga oshiriladi; navbat bo‘sh bo‘lsa, deskriptor `hio` ning `wait_raw_fd` funksiyasiga topshiriladi, tayyor bo‘lgach yana o‘qiladi va bo‘sh aylanib so‘rov yuborilmaydi.

`vnet_hdr` yoqilganda ikki qismli `readv` ishlatiladi: birinchi qism to‘g‘ridan-to‘g‘ri paket sarlavhasi zaxirasiga o‘qiydi, ikkinchi qism qayta ishlatiladigan 64 KiB li to‘lib ketish buferiga ulanadi. Birinchi iovec ga sig‘maydigan GSO superpaketi uni sig‘diradigan pul blokiga faqat bir marta nusxalanadi, so‘ng odatdagidek topshiriladi.

Paket qabul qilingach:

- virtio sarlavhasi dekodlanadi va 10 baytli freym olib tashlanadi; tahlil qilib bo‘lmaydigan freymlar darhol tashlab yuboriladi.
- GSO deskriptoriga ega paketlar navbat geometriyasiga ko‘ra oddiy segmentlarga bo‘linadi, bo‘lish muvaffaqiyatsiz bo‘lsa, qo‘shilgan segmentlar orqaga qaytariladi.
- `needs_csum` belgilangan paketlarning nazorat summasi joyining o‘zida to‘ldiriladi va belgi tozalanadi.
- Maqsad manzili bo‘yicha link-local/multicast filtrlash amalga oshiriladi, so‘ng oqim xeshi hisoblanadi.

Yaqinda paket qabul qilgan navbat to‘xtatilishidan oldin yana bir necha marta darhol urinib ko‘radi, bu har bir partiyadagi bitta rejalashtirish borish-qaytishini kamaytiradi; bo‘sh navbatlar birinchi bo‘sh o‘qishdan keyin to‘xtatiladi.

`hio` runtime muhiti mavjud bo‘lmasa, navbat `NotSupported` qaytaradi va panic yuz bermaydi.

### Paket yuborish

`vnet_hdr` yoqilmagan bo‘lsa, avval `wire_ready` yordamida GSO paketlari va nazorat summasi to‘ldirilishi kerak bo‘lgan paketlar tarmoqqa to‘g‘ridan-to‘g‘ri yuboriladigan oddiy paketlarga o‘zgartiriladi.

`vnet_hdr` yoqilganda:

- Avval yadro rad etadigan yaroqsiz deskriptorlar chiqarib tashlanadi, shunda bitta paket butun yozish siklining muvaffaqiyatsizligiga sabab bo‘lmaydi.
- Partiyada kamida ikkita paket bo‘lsa, bir oqimdagi paketlar birlashtiriladi, kichik segmentlar superpaketga yig‘iladi va yadro ularni bir marta segmentlaydi.
- UDP ni birlashtirish faqat `TUN_F_USO6` muvaffaqiyatli kelishilgandan so‘ng yoqiladi.
- Har bir paket doimiy 10 baytlik scratch sarlavhasi bilan `writev` orqali yoziladi, asl paket o‘zgartirilmaydi.

Yuborishda `EAGAIN` uchrasa, yozishga tayyor bo‘lishini kutib, to‘xtatiladi. Qisqa yozish ba’zi baytlar allaqachon tarmoqqa chiqqanini bildiradi, bu paket xato bilan birga tashlab yuboriladi va qayta urinilmaydi.

### Boshqaruv tekisligi

`LinuxTunCtl` native `AF_NETLINK` orqali IPv6 manzillari va statik marshrutlarni qo‘shadi hamda o‘chiradi, `ip` yoki `ifconfig` chaqirmaydi.

- Manzil qo‘shilganda `IFA_F_NODAD` yoqiladi va dublikat manzilni aniqlash kechikishi o‘tkazib yuboriladi.
- Manzil va marshrut snapshotlari ochilganda, interfeys yoqilganda yoki to‘xtatilganda hamda prefiks to‘qnashuvlarida yangilanadi; oddiy qo‘shishlar yadro tasdig‘iga ko‘ra hisobga olinadi, manzil o‘chirilgandan so‘ng marshrut snapshoti qayta o‘qiladi, chunki yadro ayni paytda mahkamlangan marshrutlarning afzal manbasini ham bo‘shatadi.
- Bitta manzil uchun faqat bitta prefiks saqlanadi; shu manzilning boshqa prefiksi avval o‘chirilib, keyin qo‘shiladi, o‘chirish esa mahkamlangan marshrutlarning afzal manbasini tozalaydi.
- Metrika `0` yadroning standart ustuvorligi `1024` ga normallashtiriladi.
- Faqat snapshotda qayd etilgan marshrutlar o‘chiriladi; tizim yoki boshqa jarayonlar yaratgan bir xil maqsad manziliga ega marshrutlar tasodifan o‘chirilmaydi.
- Offload o‘chirilganda qurilma maskasi nollanadi.

## Foydalanish

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Manzillar va marshrutlar faqat interfeys up holatiga o‘tgandan so‘ng kuchga kiradi.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Yadro UDP segmentatsiya offloadini kelishmagan bo‘lsa, yuborish tomoni UDP datagrammalarini birlashtirmaydi.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Har bir navbat o‘z yadrosiga biriktirilishi kerak; bu yerda faqat bitta navbatdan paket qabul qilish chaqiruvi ko‘rsatilgan.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Boshqaruv tekisligida manzillar va marshrutlarni qo‘shish va o‘chirish:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Afzal manba shu interfeysda oldin e’lon qilingan manzil bo‘lishi shart.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Ruxsatlar

`/dev/net/tun` ni ochish, `TUNSETIFF`, interfeys MTU si va bayroqlarini o‘zgartirish hamda netlink orqali manzil va marshrutlarni qo‘shish-o‘chirish uchun `CAP_NET_ADMIN` talab qilinadi, odatda root sifatida ishga tushiriladi.

Ruxsat yetarli bo‘lmasa, operatsion tizim xatosi `TunError::PermissionDenied` ga moslanadi. crate imtiyozlarni o‘zi oshirmaydi; imtiyozlarni oshirish yoki servis sifatida ishga tushirish zarur bo‘lsa, `itun` ning `hot` xususiyati bilan [elev](https://crates.io/crates/elev) dan foydalanish mumkin.

## Interfeys

### `LinuxTun::open`

Qurilmani yaratadi va `(LinuxTunCtl, Vec<LinuxTunQueue>)` qaytaradi. Konfiguratsiya yaroqsiz bo‘lsa, navbatlar soni 256 tadan oshsa, sarlavha zaxirasi virtio sarlavhasiga sig‘masa, geometriya pul blokidan katta bo‘lsa yoki operatsion tizim chaqiruvi muvaffaqiyatsiz bo‘lsa, xato qaytaradi.

### `LinuxTunQueue`

`TunQueue<Batch = PktBatch>` ni implementatsiya qiladi, `queue_idx`, `recv_batch`, `send_batch` ni taqdim etadi. Har bir navbat alohida yadroga biriktirilishi kerak.

### `LinuxTunCtl::set_up`

`SIOCGIFFLAGS` / `SIOCSIFFLAGS` yordamida faqat `IFF_UP` almashtiriladi, qolgan bayroqlar saqlanadi va manzil hamda marshrut snapshotlari yangilanadi.

### `LinuxTunCtl::udp_gso`

Qurilma `TUN_F_USO6` ni qabul qilish-qilmasligini bildiradi. Yuborish tomoni UDP segmentlarini faqat natija true bo‘lgandagina birlashtiradi.

### `LinuxTunCtl` ning `TunCtl` implementatsiyasi

`name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route` ni taqdim etadi. MTU qurilma ochilgandagi qiymatdan yuqori bo‘la olmaydi; manzil va marshrutlarni o‘chirishda qurilma identifikatori bo‘yicha moslik tekshiriladi, mavjud bo‘lmagan elementni o‘chirish muvaffaqiyatli deb hisoblanadi.

## Bog‘liqliklar

- [itun_trait](https://crates.io/crates/itun_trait): navbatlar, boshqaruv tekisligi va manzil turlari.
- [itun_pkt](https://crates.io/crates/itun_pkt): pullar, IPv6 tahlili, nazorat summalari va GRO/GSO.
- [hio](https://atomgit.com/net3/hio): `watch` xususiyati taqdim etadigan fayl deskriptori tayyorligini kutish.
- [libc](https://crates.io/crates/libc): TUN ioctl va netlink tizim chaqiruvlari.

## Samaradorlik sinovlari tafsilotlari

${ ./bench/detail.md }

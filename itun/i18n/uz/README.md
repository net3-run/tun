# itun

[hio](https://atomgit.com/net3/hio) asosidagi ko'p platformali IPv6 virtual NIC facade kutubxonasi.

Business kodga Linux, macOS va Windows yadro interfeys farqlarini yashiradi; yadroga bog'langan qabul-yuborish aylanmasi, yadrolik paket hovuzi, runtime manzil va marsh boshqaruvi hamda bitta virtual NIC orqali ko'plab virtual tarmoqlarni taqsid qilish imkonini beradi.

Tarmoq, tunnell va transport protokollari implementatsiyalari faqat shu crate'ga tayanadi, platforma backend'ini to'g'ridan-to'g'ri tanlash shart emas.

## Performans baholashi

${ ./bench.md }

## Modul strukturası

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 qurilma boshqaruvi, dinamik manzil/marsh o'zgarishlari, `TunQueue` va `Vnet` asinxron shartnomasi.
- [itun_pkt](https://crates.io/crates/itun_pkt): Nollashsiz yadrolik `PktPool` (standart 128 bayt sarlavha rezervi va 32 bayt oxir rezervi), IPv6 tahlil filtri, RFC 1071 tekshiruv yig'indisi va GRO/GSO dvigateli.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` har yadro uchun mustaqil navbatlar, `IFF_VNET_HDR` TCP/UDP GSO/GRO yuklamasini qurilmaga tashlash, `AF_NETLINK` boshqaruvi va `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` bilan `recvmsg_x` / `sendmsg_x` orqali to'plamli vektorlashtirilgan qabul-yuborish va BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun umumiy xotira halqasi orqali IOCP kutish rejimida paket olish, IP Helper sozlamasi `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Ixtiyorlarsiz aniqli ikki tomonlama simulyatsion NIC.
- [itun_mux](https://crates.io/crates/itun_mux): Prefiks qatlami tekshiruv jadvali, minimal boshqaruv delta'si va yadrolik oqim keshi taqsimlashchisi (standart ravishda `mux` xususiyati bilan birga yoqiladi).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Platforalararo ixtiyor oshirish va tizim xizmatlari, dinamik kutubxona va ijaroExecutable fayl hot-upgrade nazorati hamda eski versiyalar asinxron tozalashi (`hot` xususiyati bilan birga yoqiladi).

Platforma backendlari kompilyatsiya davri aliaslari `PlatCtl`, `PlatQueue`, `open_plat` orqali tanlanadi; paket yo'li va boshqaruv yo'li ikkalasida ham `dyn` distributsiyasi yo'q.

## hio bilan bog'liqlik

Runtime, kanal va signal qayta ishloqi [hio](https://atomgit.com/net3/hio) da birlashtirildi, paket blok taqsimoti [hio_buf](https://crates.io/crates/hio_buf) da birlashtirildi.

Bu crate hio ning `chan` va `signal` xususiyatlarini ochadi:

- `CtlHandle` `hio::chan` ning qulfissiz MPMC kanali va bir martalik javob birliklaridan foydalanib, boshqaruv buyurumini ixtiyoriy yadrodan qurilma yadrosiga yetkazadi.
- `stop::ctrl_c` `hio::signal` ning bir martalik to'xtatish kuzatuvidan foydalanadi, jarayon signal backendi bilan bir xil latch'ni ulashadi.

Har bir platforma backend o'zida `watch` xususiyatini ochadi va `hio::watch::wait_raw_fd` orqali TUN deskriptori, boshqaruv soketi yoki Wintun hodisasi tayyorligini kutadi, bo'sh aylanish poll qilish qilmaydi.

Business kod faqat `itun` ga tayanadi, hio platforma driverlarini to'g'ridan-to'g'ri tanlash yoki sozlash talab qilinmaydi.

## Ishlatish usuli

`run_pinned` `&TunCfg` va "indeks bo'yicha virtual tarmoq yaratish" closure'ini qabul qiladi; `serve_local` ochilgan navbat, boshqaruv qatlami, paket hovuzi va bitta virtual tarmoqni qabul qiladi.

### `serve_local`

Joriy thread bir navbatni ixtiyoriy egallaydi, qabul-yuborish bir aylanmada almashinadi; bu yadro transferi, test yoki chaqiruvchi tomon threadlarni o'zi boshqaradigan holatlar uchun mos.

Boshqaruv kanali bir yadroda parallel ravishda hayot qozonadi, shuning uchun lokal yoki yadro orasida submit qilingan boshqaruv buyurumlari boshqaruv yadrosini uyg'otadi, taymerli poll qilishga tayanmaydi。

### `run_pinned`

`queue_cnt` bo'yicha yadroga bog'langan ishlov. Har bir yadro virtual tarmog'i closure tomonidan indeks bo'yicha yaratiladi; closure ikki marta chaqiriladi: qurilmani ochishdan oldin faqat `Vnet::spec` o'qiladi va sig'maydigan geometriya rad etiladi, so'ngra shu yadroda haqiqiy ishlaydigan instants yaratiladi. Konstruktorda ixtiyoriy resurslarni egallash mumkin emas, chunki probe instants darhol tashlab ketiladi.

Navbatlar soni va yadro soni mosligi:

- Backend qaytargan navbatlar soni yadro soniga teng bo'lsa, har bir yadro bir navbatni ixtiyoriy egallaydi va qurilmani to'g'ridan-to'g'ri hayot qozonadi.
- Backend faqat bitta navbat ochiq bo'lganda (`utun`, Wintun), 0-raqamli yadro qurilmani saqlaydi va oqim hash'i bo'yicha paketlarni qolgan yadro'larga fan-out qiladi.
- Navbatlar soni yadro sonidan farq qilsin yoki 1 bo'lmasa (0, yoki bir dan ortiq lekin yadro soniga teng bo'lmasa) backend qo'llab-quvvatlamaydi deb hisoblanadi va to'g'ridan-to'g'ri xatolik qaytariladi, qolgan navbatlarni bir nechta yadro'larga majburan bo'lishmasligi uchun.

Fan-out marsh ruti uchun bir tomonlama 5-elementli hash; bir xil ulanishning ikki yo'nalishi har xil yadro'larga tushadi, shuning uchun har oqim holati yo'nalish bo'yicha ajratilishi kerak.

Fan-out kanal to'lganda NIC paket yo'qotishiga ko'ra ishlaydi, boshqaruv yadrosi blok qilinmaydi. Chiqish javobi har batch uchun o'rtacha `64 - 64/(yadro_soni+1)` dan oshmaydi, o'z yadrosining chiqishiga joy qoldiradi.

To'g'ridan-to'g'ri ulanish, fan-out owner va ishchi yadro'larning chiqish kanallari paket qabul qilish/tushish bilan parallel poll qilinadi: `poll_tun_tx` uzoq vaqt `Pending` bo'lsa ham paket qabul qilish va to'xtatishga javob berish mumkin; u bekor qilinishi shart. `Ok(0)` qaytgach, keyingi paket qabuli, javob yoki tushish hodisasigacha qayta poll qilinmaydi.

### Geometriya tekshiruvi

Paket qabul buffer geometriyasi `TunCfg` tomonidan belgilanadi, `Vnet::spec` faqat kamroq so'rashi mumkin. Sarlavha rezervi, oxir rezervi yoki MTU sozlangan qiymatdan oshsa, `run_pinned` qurilmani ochishdan oldin shu tarmoqni rad etadi va va'da qilinganidan torroq bloklanishni bermaydi.

`serve_local` `TunCfg` ga erisha olmaydi, shu solishtirishni chaqiruvchi tomon o'zi bajaradi.

### To'xtatish va xatolilar

Har qanday yadro tugashi (xatolik yoki stop) qolgan yadro'larga to'xtatish hodisasini kengaytiradi, to'g'ridan-to'g'ri ulanish va fan-out xatti-harakati bir xil.

Barchasi tugagach, indeksi minimal bo'lgan xato yadrosining xatosi qaytariladi, vaqtda eng erta bo'lgan emas; `Closed` faqat zaxira hisoblanadi, real xatolik mavjud bo'lsa u qaytariladi.

`run_pinned` o'zida to'xtatish parametri yo'q, stop manbasi hech qachon yakunlanmaydi, shuning uchun faqat xatolik bilan tugashi mumkin. Toza to'xtatish kerak bo'lsa `run_pinned_with_stop` dan foydalaning; tugagach har yadro normal `on_detach` dan o'tadi va `Ok(())` qaytaradi.

## Yumshoq to'xtatish

`run_pinned_with_stop` to'xtatish fabrigasini qabul qiladi. Fabriga har yadro uchun bir marta chaqiriladi, lekin **istalgan** future yakunlanganda runner to'xtatish hodisasini qolgan yadro'larga kengaytiradi; `Notify::notify_one` ning saqlanadigan imioshi hali poll qilinmagan oyna uchun yetarli, lekin `notify_waiters` kutuvchi bo'lmasa hodisa yo'qoladi.

`itun::stop::ctrl_c` birinchi Ctrl+C da yakunlanadi, Unix da bir vaqtda `SIGTERM` ga javob beradi. U hio runtime ichida birinchi poll bo'lishi shart bo'lib signalni arm qiladi; signallarni arm qila olmaydigan backend future ni abadiy osilgan holatda qoldiradi, shunda qurilma ishlashda qoladi, signal infratuzilishi yetishmasa jim to'xtatishga aylantirilmaydi.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // Fabriga har yadro uchun bir marta chaqiriladi; istalgan future yakunlanganda barcha yadro'lars to'xtatiladi.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Boshqaruv qatlami faqat boshqaruv handle'ini tutgan yadroda mavjud. Shu yadro qolgan yadro'larning `on_detach` i tugaguncha buyruqlarni qayta ishlaydi; port yopilishini kutish 5 soniya cheklovi bilan, shuning uchun har yadro detach da manzil va marshlarni tozalay oladi. Lekin chaqiruv qaytishi hali ham har yadro future'ining yakunlanishiga bog'liq, tarmoq o'zi hech qachon qaytmasa majburan bekor qilinmaydi.

`serve_local` ham `stop` future'ni qabul qiladi. To'liq lokal simulyatsion to'xtatish namunasini `examples/ctrl_c.rs` da ko'ring.

Future kutmasdan render aylanishida poll qilish kerak bo'lsa, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) ning `CtrlC` latch'idan foydalaning:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio runtime ichida Ctrl+C va Unix SIGTERM ni arm qiladi.
  if !sig.watch_shutdown() {
    // Joriy thread hio runtime ichida emas, signal arm qilinmagan.
    return;
  }
  loop {
    // Bitta kadr render qilinadi; har kadrda faqat bitta atomar o'qish, future yaratilmaydi.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` va `hio_ctrl_c` bir xil signal backend'ini ulashadi. `watch` / `watch_shutdown` chaqirilmagan taqdarda, latch'ni tutish o'zi jarayon handler'ini o'rnatmaydi va global yon ta'sirlar yaratmaydi.

## Dinamik boshqaruv

Har bir kirish nuqtasi virtual tarmog'ga klonlanadigan `CtlHandle` beradi. Tarmoq postida joylashgan vazifalar qurilma ishlashi davomida virtual IPv6 manzillar va marshlarni qo'shish/olib tashlash yoki MTU'ni sozlash mumkin.

Handle bir buyruq submit qiladi va boshqaruv yadrosi uni qo'llaguncha kutadi: butun jarayon qulfissiz, buyruq o'zi ko'chiriladi, nusxalanmaydi, navbat faqat o'zini kengaytirishda ajratiladi.

- Tugagan ish uchun yaratilgan handle darhol `Closed` qaytaradi.
- Hali runner boshqaruv xizmatini tutmay turganda yaratilgan handle keyingi ishni kutadi, chunki faqat shunda boshqaruv yadrosi mavjud va buyruqlarni qayta ishlaydi.
- Boshqaruv xizmati ish tugashida joriy generationni yopadi va bo'sh yangi generation ochadi, shuning uchun race shartida kechib qolgan submit ham `Closed` oladi, abadiy javobsiz qolmasligi uchun.

## Ishlatish namunası

### Maxsus virtual tarmoq va dinamik boshqaruv

`Vnet` ni implement qilib, yadro'dan keladigan IPv6 paketlar bilan ishlash va `CtlSink` orqali runtime da manzillar, marshlarni qo'shish/olib tashlash yoki MTU'ni sozlash:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // Mount qilganda dastlabki virtual IPv6 manzil yoziladi.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Rezerv qilingan oxirga joyida enkapsulyatsiya belgisi qo'shiladi, yuk ma'lumotlarini ko'chirish shart emas.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Birinchi paketda manzillar, marshlar bir martalik qo'shiladi va MTU sozlanadi, keyingi batch'larda tizim chaqiruvlari takrorlanmaydi.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

To'liq ishlaydigan namunani `examples/echo_mock.rs` da ko'ring.

### Lokal ishlatish

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` `itun::mock` da joylashgan, crate ildizida qayta eksport qilinmagan; `CtlServer`, `serve_local`, `run_pinned_with_stop` esa to'g'ridan-to'g'ri `itun` ildizidan import qilinadi.

### Ko'plab virtual tarmoqlarning bitta NIC orqali taqsimoti

O'z-o'zidan yoqilgan `mux` modul `ClaimTable` orqali prefix qatlamlarini tekshiradi va minimal boshqaruv delta'sini yuboradi, `MuxRouter` orqali oqim keshi bo'yicha mos virtual tarmog'a taqsimlaydi:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // Uchinchi parameter qurilmaning o'z MTU'si: oxirgi MTU deklaratsiya qilgan tarmoq chiqqanda uni qayta tiklash uchun ishlatiladi.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

To'liq namunani `examples/mux_demo.rs` da ko'ring.

## Interfeys

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

Joriy yadroda bir navbat va bitta virtual tarmoqni hayot qozonadi. Avval `Vnet::spec` pool bloklari tomonidan tashilishini tekshiradi, so'ngra tarmoqni mount qiladi, qabul-yuborishni almashinadi, to'xtash yoki xatolikda `on_detach` ijro etiladi. Aylanma xatoligi birinchi bo'lib hisobot qilinadi, aks holda detach xatoligi hisobot qilinadi.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

`queue_cnt` bo'yicha yadroga bog'langan ishlov, har yadroga bitta virtual tarmoq. `Placement` CPU tanlaydi, default da fizik performance yadro'lariga ustuvor beriladi. To'xtatish manbasi bo'lmaganda faqat qurilma xatosi yoki fan-out ishchi yadrosi tugaganda qaytadi.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

`run_pinned` ga o'xshash, lekin har yadroga bitta to'xtatish future beriladi; istalgani yakunlanganda to'xtatish kengaytiriladi va `Ok(())` bilan tugaydi. Yadrolar soni, topologiya va geometriya qurilmani ochishdan oldin tekshiriladi.

### `CtlServer::new`

Ochilgan sinxron qurilma boshqaruv handle'ini wrap qiladi. Har bir qurilma yadrosida faqat bitta xizmat instants bo'lishi kerak.

### `CtlServer::handle`

Joriy boshqaruv generation'iga ishorat qo'yuvchi `CtlHandle` yaratiladi. Ish tugagach shu handle submit qilingan buyruq `Closed` qaytaradi; ish boshlanishidan oldin yaratilgan handle keyingi ishni kutadi.

### `CtlServer::ctl`

Xizmat tomonidan tutiladigan sinxron qurilma handle'ini borinib oladi; ish oldida sozlash yoki ish keyin o'qish uchun ishlatilishi mumkin.

### `CtlHandle`

`CtlSink` ni implement qiladi, `'static + Send + Sync + Clone`. `submit` `CtlCmd` ni qulfissiz navbatga yuboradi va boshqaruv yadrosi qo'llagach yakunlanadi; manzil, marsh va MTU uchun shortcut metodlar `CtlSink` tomonidan taqdim etiladi.

### `stop::ctrl_c`

Birinchi Ctrl+C ni kutadi, Unix da bir vaqtda `SIGTERM` ni ham kutadi. `run_pinned_with_stop` ning fabrigasi yoki `serve_local` ning stop future'i sifatida ishlatiladi. Signal backend bo'lmaganda abadiy osilgan holatda qoladi.

### `open_plat`

Maqsad platforma bo'yicha qurilmani ochadi va `(PlatCtl, Vec<PlatQueue>)` qaytaradi. Linux interfeysni up qiladi; macOS avval navbatni ochadi, so'ngra uning nomi orqali boshqaruv qatlami yaratadi; Windows Wintun adapter va sessiyani ochadi yoki yaratadi.

### `PlatCtl` / `PlatQueue`

Kompilyatsiya davrida tanlangan platforma boshqaruv handle'i va navbat turi: Linux uchun `LinuxTunCtl` / `LinuxTunQueue`, macOS uchun `MacTunCtl` / `MacTunQueue`, Windows uchun `WinTunCtl` / `WinTunQueue`. Ikkalasi mos ravishda `TunCtl` va `TunQueue<Batch = PktBatch>` ni implement qiladi.

### `Error`

Facade qatlami xatolari: `Tun(TunError)` shartnomani uzatish xatoligi, `Io(std::io::Error)` runtime yoki qurilma operatsion tizim xatoligi.

### `Result`

`Result<T>` - `std::result::Result<T, Error>` ning aliasi; `serve_local`, `run_pinned` va `run_pinned_with_stop` undan foydalanadi.

## Ixtiyoriy xususiyatlar

- `mux` (default): `itun_mux` ni `itun::mux` sifatida qayta eksport qiladi, bitta NIC orqali ko'plab virtual tarmoqlarni taqsid qiladi.
- `mock`: `itun_mock` ni `itun::mock` sifatida qayta eksport qiladi, ixtiyorlarsiz test qurilmasi taqdim etadi. `MockTunPair` faqat shu yerdan import qilinadi.
- `hot`: `elev` ni o'z holatida qayta eksport qiladi; `hotup` ni `itun::hot`, `hotup::abi` ni `itun::abi` sifatida qayta eksport qiladi - ixtiyor oshirish, tizim xizmatlari, dinamik kutubxona va ijaroExecutable fayl hot-upgrade uchun.
- `full`: `mux`, `hot` va `mock` ni bir vaqtda yoqadi.

## Performans baholash tafsilotlari

${ ./bench/detail.md }

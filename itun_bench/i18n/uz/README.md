# itun_bench

`itun` ning paket qayta ishlash va uchdan uchga samaradorlik me'yorlari to'plami.

O'tkazish qobiliyati, birlik bo'yicha P50/P99 kechikish, RSS, kontekst almashish hisoblari va deterministik chiqish barimotini yagona tartibda yig'iladi; maxsus huquqlarsiz xotira qurilmalarida ham, haqiqiy TUN qurilmalarida boshqa amalga oshirishlar bilan solishtirishda ham ishlash mumkin.

Bu ish maydonida ishlatiladigan, tashqariga nashr qilinmaydigan asbob; kirish nuqtasi — `examples/bench.rs` va ikkita `harness = false` bo'lgan `[[bench]]`.

## Samaradorlik baholash

${ ./bench.md }

## Asosiy foydalanish

```sh
# Ikkala to'plamni ishga tushirib, JSON formatida chiqarish
cargo run --profile bench --example bench -p itun_bench -- --json all

# Faqat paket qayta ishlashni o'lchash
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Haqiqiy TUN aloqasini qo'shish; /dev/net/tun, utun yoki Wintun ni ochish uchun maxsus huquqlar talab qilinadi
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Yoki yagona harnessni to'g'ridan-to'g'ri ishga tushirish mumkin:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## To'plamlar

### Paket qayta ishlash to'plami

Qurilmani ochmasdan, to'g'ridan-to'g'ri `itun_pkt` va `itun_mux` ning issik yo'llarini o'lchaydi.

| Ssenariy | Munda | Birlik |
| --- | --- | --- |
| `ipv6_parse` | Bitta o'lchamli IPv6 sarlavhasini tahlil qilib maqsad manzili bo'yicha filtrlash; yo'naltirish mumkin bo'lgan, tarmoq mahalliy va multikast paketlari aralashtirilgan | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP tekshiruv summasini qayta hisoblash | `pkt` |
| `gro_tcp` / `gro_udp` | Bir to'plamdagi bir oqim bo'linmalari qabul qilingan yig'indi | `batch` |
| `gso_tcp` / `gso_udp` | Bir superpaket yuborilgan bo'linma | `split` |
| `mux_cache_hit` | Oqim keshida topilgandan so'ng yo'naltirish | `batch` |
| `mux_lpm_miss` | Kesh tozalanib, eng uzun prefiks moslash orqali yo'l topiladi | `batch` |

### Uchdan uchga to'plami

Keltirib tashlangan ssenariy `serve_local` `MockTunPair` ustida to'liq aloqa siklini ishga tushiradi: qarama-qarshi tomon so'rovni yuboradi, virtual tarmoq manzil va portlarni almashtirib javobni qaytaradi, qarama-qarshi tomon javobni oladi. Bir marta borib qaytish qurilma tomonidan paket qabul qilish, filtrlash, xotira havuzi ajratish, tarmoq orqali taqsimot va qurilma orqali yuborishni o'z ichiga oladi.

`--real-tun` haqiqiy qurilmada xuddi shu aloqa siklini ishga tushiradigan `real_tun` ssenariyini qo'shadi:

- Linux: `itun+vnet_hdr` va `itun` — ikki xil sozlamasi.
- macOS: `utun` ustidagi `itun`.
- Windows: Wintun ustidagi `itun`.

`cmp` xususiyati yoqilganda, haqiqiy ssenariylar `tun-rs` solishtirish qatorini ham ishga tushiradi.

### O'lchash me'yori

Har bir ssenariy avval bir partiya ishlash hajmini kalibr qilinadi, bir namuna maqsadli o'rgakka yaqinlashtiriladi, so'ngra 31 ta namuna yig'iladi.

Ikkala to'plam ham qurilma tomonidan aslida tashib olinadigan yuk baytlari asosida statistika yuritadi, shuning uchun turli platformalardagi qatorlar to'g'ridan-to'g'ri solishtirilishi mumkin.

Har bir qator quyidagilarni hisobot qiladi:

- `p50_ns` / `p99_ns`: birlik ishlash uchun mediana va 99-fo'izlik vaqt.
- `mpps` / `throughput_gbps`: mediana namunasidagi paket soni va baytlar sonidan keltirib chiqariladi.
- `rss_kib`: jarayonning cho'qqi doimiy xotirasi.
- `sys_cnt` / `ctx_sw`: ixtiyoriy va ixtiyoriy bo'lmagan kontekst almashishlari; Windows'da mos hisoblagich yo'q, ikkala ustun doim nollik.
- `parity`: ushbu ssenariy chiqishining deterministik barimoti.

Ikkala uchdan uchga ssenariy barimoti ham qurilma tomonidan aslida qaytarilgan baytlardan olinadi, shuning uchun xato paket qaytarish barimotni o'zgartiradi, paket qaytarmasa, qator o'tkazib yuborilgan bo'ladi.

Maqsadli borib qaytish soniga yetmagan, qurilmani ochishda xatolik yoki o'lchashda xatolik bo'lgan qatorlar butunlay o'tkazib yuborilgan deb belgilanadi va hisobot barimoti solishtirishiga qatnashmaydi.

## Komanda qatori argumentlari

Ishga tushirish argumentlari `--` dan keyin joylashgan:

- Joylashuv argumentlari `pkt`, `tun`, `all`: to'plamni tanlash, keltirib tashlangan `all`.
- `--json`: standart chiqishga JSON hisobotini chiqaradi, ko'p tizimli yig'ish skripti uchun tahlil qilish.
- `--real-tun`: maxsus huquqlar talab qiluvchi haqiqiy qurilma ssenariyini qo'shadi.
- `--sec <soniya>`: bir namuna uchun maqsadli o'rgak, diapazoni `0.001` dan `1.0` gacha, keltirib tashlangan `0.05`.
- `--filter <qism>`: faqat ssenariy nomi yoki amalga oshirish nomi ushbu qismni o'z ichiga olgan qatorlarni saqlaydi.
- `--bench`: Cargo `harness = false` maqsadiga uzatiladigan belgi, dastur uni e'tiborsiz qoldiradi.

`--features cmp` — bu Cargo kompilyatsiya davri xususiyati, ishga tushirish argumenti emas; u `tun-rs` solishtirish amalga oshirishini ikkilik faylga kiritadi.

Noma'lum argumentlar standart xatoga chop etilgandan so'ng e'tiborsiz qoldiriladi, o'rajek skript o'z argumentlarini qo'shib uzoq davomli yig'ishni to'xtatmasligi mumkin.

## JSON hisoboti

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU modeli"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

Sonli maydonlar faqat o'rnini ko'rsatadi, o'lchash natijasi emas.

Maydonlar tavsifi:

- `parity`: faqat o'tkazib yuborilmagan qatorlarning `ssenariy/amalga oshirish:chiqish barimoti` ni qamrab oladi, tartibga solingandan keyin heklash, vaqt bilan bog'liq emas, shuning uchun turli tizimlar va turli yig'ilishlarda chiqish bir xil bo'lsa, bir xil qiymat olinadi.
- `meta`: operatsion tizim, arxitektura, mavjud parallel daraja va imkoni boricha aniqlangan CPU modeli.
- `unit`: bir vaqt o'lchov birliqida bajarilishlar soni, masalan, bir paket, bir partiya yoki bir bo'linish.
- `iter`: bir namunada bo'lgan birliklar soni.
- `skip`: bo'sh bo'lmasa, ushbu qator o'lchanmagan degani, qolgan sonli maydonlar nol.

O'tkazib yuborilgan qatorlar hisobot barimotiga kiritilmaydi: bitta huquq xatoligi yoki qurilma bandligi chiqishning aniq emasligi degani emas, yig'ish skripti qaysi ssenariylar o'tkazib yuborilgani va sababini alohida solishtiradi.

## Ko'p tizimli yig'ish

`bench/bench.js` `~/.config/action/bench.js` fayldagi hostlar roʻyxati asosida har bir hostni nativ kompilyatsiya qilib natijalarni yigʻadi, xom hisobotlarni `bench/data/<host>.json` fayliga yozadi, hostlar orasidagi soʻralarni tekshirib grafiklarni yuklaydi, hamda har bir baholanadigan crate uchun `i18n/zh/bench.md` va `bench/detail.md` fayllarida muxtasar va detallangan maʼlumotlarni render qiladi: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` hamda haqiqiy NIC qatorlariga mos `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # Ro'yxatdagi barcha tizimlar
./itun_bench/bench/bench.js --local         # Faqat mahalliy tizim
./itun_bench/bench/bench.js --host n1,winyx # Belgilangan tizimlar
./itun_bench/bench/bench.js --real-tun      # Haqiqiy qurilma qatorlarini qo'shadi va --features cmp dan foydalanadi
./itun_bench/bench/bench.js --render        # Yig'ish o'tkazilmaydi, keshga ko'ra qayta chiqaradi
./itun_bench/bench/bench.js --offline       # Mavjud SVG havolalarini saqlaydi, yuklamaydi
./itun_bench/bench/bench.js --timeout 1800  # Bir tizim uchun devor soati chegarasi, keltirib tashlangan 1800 soniya
```

Yig'ish vaqtinchalik katalog orqali yoziladi, shuning uchun tizim xatoligi yoki muddati o'tishi oldingi yaxshi natijani saqlab qoladi, yarim yozilgan fayl joriqi davrga aralashmaydi.

- Xato ko'rsatgan tizimlar joriqi birlashtirishdan chiqariladi, qolganlari tekshirish va chiqarishni davom ettiradi; faqat bitta ham qolmasa, butun davr to'xtatiladi.
- O'tkazib yuborilgan to'plami, hisobot barimoti, aloqa oilasi va haqiqiy qurilma oilasi umumiy qatorlar barimoti, shuningdek haqiqiy qurilma qatorlari ichki barimotini solishtiradi.
- `--render --offline` faqat keshdan o'qib jadval va grafiklarni qayta yaratadi.

## Haqiqiy qurilmalar va solishtirish

Haqiqiy ssenariylar `/dev/net/tun` (Linux), `utun` (macOS) yoki Wintun (Windows) ni ochish huquqini talab qiladi va tizim manzillari hamda yo'l boshqaruvi jadvalini o'zgartiradi. Ixtisoslashtirilgan tizimda yoki ajratilgan nomlar maydonida ishlatish tavsiya etiladi.

- Linux odatda `CAP_NET_ADMIN` ni talab qiladi, macOS uchun root kerak, Windows uchun administrator huquqlari kerak.
- Ruxsatsiz tizimlar haqiqiy qatorlarni o'tkazib yuborilgan deb belgilaydi, butun davrni to'xtatmaydi.
- Windows'da ikkala tomonda ham amalga oshirishlar `wintun.dll` ni o'zi tahlil qiladi; keltirib tashlanmagan joy kerak bo'lsa `ITUN_WINTUN_DLL` ni sozlang, yig'ish skripti uni uzoq masofadagi ish atrof-muhitiga uzatadi.

`tun-rs` solishtirish faqat `cmp` xususiyati yoqilganda mavjud. U xuddi shu IPv6 manzili, MTU va UDP aloqa oqimini ishlatadi, o'lchash me'yori `itun` qatorlariga mos keladi, shuning uchun bir xil tizimdagi qatorlar to'g'ridan-to'g'ri solishtirilishi mumkin.

Ushbu toʻplamning umumiy koʻrinishi hujjat boshidagi «Performans baholashi» boʻlimida, barcha ssenariylar va haqiqiy NIC tafsilotlari hujjat oxiridagi «Performans baholash tafsilotlari» boʻlimida keltirilgan; har bir crate ning mos boʻlimlari bir xil maʼlumotlar asosida generatsiya qilinadi.

## Testlar

Hisobotda eng ko'p jim xatolikka uchraydigan arifmetika `tests/` tomonidan qamrab olingan: P50/P99 interpolyatsiyasi, tezlik konversiyasi, shuningdek o'tkazib yuborilgan qatorlar hisobot barimotiga kiritilmaydigi. `test-util` xususiyati yoqilgandan keyin ishga tushiriladi:

```sh
cargo test -p itun_bench --features test-util
```

## Samaradorlik baholash tafsilotlari

${ ./bench/detail.md }

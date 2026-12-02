# itun_bench

`itun` paket emalı və uç-uca performans benchmark suiti.

Birləşdirilmiş şəkildə qıraqı, vahid P50/P99 gecikməsi, RSS, kontekst keçid sayları və deterministik çıxış barmaq izi toplayır; həm imtiyazsız yaddaş cihazlarında, həm də real TUN cihazlarında digər tətbiqlərlə müqayisə etmək olar.

Bu, iş sahəsində istifadə olunan, xaricə açıqlanmayan alətdir; giriş nöqtəsi `examples/bench.rs` və iki `harness = false` olan `[[bench]]`dir.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas istifadə

```sh
# İki suiti işlət və JSON çıxışı ilə ver
cargo run --profile bench --example bench -p itun_bench -- --json all

# Yalnız paket emalını ölç
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Real TUN loopback əlavə et; /dev/net/tun, utun və ya Wintun açıma imtiyazı tələb olunur
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Tək bir harness-i birbaşa da işlətmək olar:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suitlər

### Paket emalı suiti

Cihazı açmadan, birbaşa `itun_pkt` və `itun_mux` istilik yolunu ölçür.

| Ssenari | Məzmun | Vahid |
| --- | --- | --- |
| `ipv6_parse` | Sabit uzunluqlu IPv6 başlığını təhlil edir və məqsəd ünvanına görə filtrasiya edir; yönləndirilə bilən, sahə lokal və qrup ötürmə pakətləri qarışığı | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP yoxlama cəmi yenidən hesablanır | `pkt` |
| `gro_tcp` / `gro_udp` | Eyni axının bir partiya bölmələrinin qəbuledən tərəfdən birləşdirilməsi | `batch` |
| `gso_tcp` / `gso_udp` | Bir super-paketin göndərilən tərəfdən bölmələməsi | `split` |
| `mux_cache_hit` | Axın keş xitindən sonra yönləndirmə | `batch` |
| `mux_lpm_miss` | Keş təmizləndikdən sonra ən uzun prefiks uyğunluğu | `batch` |

### Uç-uca suit

Çatışan ssenari `serve_local`, `MockTunPair` üzərində tam loopback icra edir: rəqib tərəf sorğunu daxil edir, virtual şəbəkə ünvanları və portları dəyişdirib cavabı geri göndərir, rəqib tərəf cavabı istehlak edir. Bir RTT cihaz qəbiri, filtrasiya, hovuz paylanması, şəbəkə çatdırılması və cihaz göndərilişini əhatə edir.

`--real-tun` ssenari `real_tun` əlavə edir və real cihazda eyni loopback-i işlədir:

- Linux: `itun+vnet_hdr` və `itun` iki konfiqurasiyası.
- macOS: `utun` üzərindəki `itun`.
- Windows: Wintun üzərindəki `itun`.

`cmp` xüsusiyyəti əldə alındıqda, real ssenarilarda əlavə olaraq `tun-rs` müqayisə sətirləri də işlədir.

### Ölçmə metodu

Hər ssenari əvvəlcə bir partiya iş həcmi kalibrlayır, bir nümunəni hədəf pəncərəsinə yaxınlaşdırır, sonra 31 nümunə toplayır.

Hər iki suit cihazın faktik daşıdığı yüklərin bayt sayına görə istatistika toplayır, buna görə fərqli platformaların sətilləri birbaşa müqayisə oluna bilər.

Hər sətir hesabatı:

- `p50_ns` / `p99_ns`: Hər vahid işin median və 99 faillik çəkilişi.
- `mpps` / `throughput_gbps`: Median nümunənin paket sayından və bayt sayından törədilir.
- `rss_kib`: Prosesin pik daimi yaddaş.
- `sys_cnt` / `ctx_sw`: İradəli və iradəsiz kontekst keçidləri; Windows-da müvafiq sayğaclar yoxdur, hər iki sütun daim sıfırdır.
- `parity`: Bu ssenarinin çıxışının deterministik barmaq izi.

Hər iki uç-uca ssenarinin barmaq izləri cihazın faktik geri göndərdiyi baytlardan götürülür, buna görə səhv paket geri göndərilsə barmaq izi dəyişər, paket qaytarılmadansa sətir atlanır.

Hədəf RTT sayına çatmayan, cihazın açılamadığı və ya ölçmədə xətalar baş verdiyi sətirlər tam atlanır və hesabat barmaq izi müqayisəsinə qatışmır.

## Komut sətiri parametrləri

İş vaxtı parametrləri `--`-dən sonra yerləşir:

- Pozisiya parametrləri `pkt`, `tun`, `all`: suit seçimi, çatışan `all`.
- `--json`: Standart çıxışa JSON hesabatı çap edir, çoxməşin toplama skriptinin təhlili üçün.
- `--real-tun`: İmtiyaz tələb edən real cihaz ssenarilərini əlavə edir.
- `--sec <saniyə>`: Tək nümunənin hədəf pəncərəsi, diapazon `0.001` -dən `1.0` -a qədər, çatışan `0.05`.
- `--filter <alt-mətn>`: Yalnız ssenari adı və ya tətbiq adı bu alt-mətini ehtiva edən sətilləri saxlayır.
- `--bench`: Cargo `harness = false` hədəflərinə ötürdüyü işarə, proqram bunu nəzərə almır.

`--features cmp` Cargo kompilyasiya vaxtı xüsusiyyətidir, iş vaxtı parametrləri deyil; o, `tun-rs` müqayisə tətbiqini binara daxil edir.

Naməlum parametrlər standart xətəyə çap edilib nəzərə alınmır; sarğı skriptləri uzun toplaymanı dayandırmadan öz parametrlərini əlavə edə bilər.

## JSON hesabatı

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

Ədədi sahələr yalnız mövqeni göstərir, ölçmə nəticəsi deyil.

Sahələrin izahı:

- `parity`: Yalnız atlanmayan sətirlərin `ssenari/tətbiq:çıxış barmaq izi`-ni əhatə edir, sıralandıqdan sonra hash edilir, çəkilişlə əlaqəsizdir, buna görə fərqli məşinlərdə, fərqli qurulumlarda çıxış eyni olduqda eyni dəyər alınır.
- `meta`: Əməliyyat sistemi, arxitektura, əlçatan paralellik dərəcəsi və mümkün qədər aşkarlanmış CPU modeli.
- `unit`: Bir vaxtlama vahidinin icra olunma sayı, məsələn bir paket, bir partiya və ya bir bölmə.
- `iter`: Bir nümunənin ehtiva etdiyi vahid sayı.
- `skip`: Boş olmadıqda sətirin ölçülmədiyini bildirir, digər ədədi sahələr sıfırdır.

Atlanan sətirlər hesabat barmaq izinə daxil olunmur: bir imtiyaz xətasi və ya cihazın məşğuluğu çıxışın qeyri-deterministik olması demək deyil; toplama skripti hansı ssenarilərin atlandığını və səbəbini ayrıca müqayisə edir.

## Çoxməşin toplama

`bench/bench.js`, `~/.config/action/bench.js`-dəki host siyahısına əsasən, hər hostda növbə ilə orijinal kompiliya edərək məlumat toplayır, xam reportu `bench/data/<host>.json`-a yazır, hostlar arası parmak izlərini yoxlayaraq diaqramları yükləyir və qiymətləndirilən hər crate üçün `i18n/zh/bench.md` ilə `bench/detail.md` fayllarında xülasəni və təfərrüatları təqdim edir: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` və real şəbəkə adapteri sətirlərinə uyğun gələn `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # Siyahıdakı bütün məşinlər
./itun_bench/bench/bench.js --local         # Yalnız bu maşin
./itun_bench/bench/bench.js --host n1,winyx # Məşinləri təyin et
./itun_bench/bench/bench.js --real-tun      # Real cihaz sətirlərini əlavə et və --features cmp istifadə et
./itun_bench/bench/bench.js --render        # Toplama etmə, keşə əsasən yenidən render et
./itun_bench/bench/bench.js --offline       # Mövcud SVG bağlantılarını saxla, yükləmə
./itun_bench/bench/bench.js --timeout 1800  # Tək məşin üçün divar saatı limiti, çatışan 1800 saniyə
```

Toplama müvəqqəti qovuluğa yazılır, buna görə məşin xətasi və ya vaxt bitimi olduqda sonuncu uğurlu nəticə saxlanılır, yarımçıq yazılmış fayl bu mərhələyə qatışmır.

- Xəta məşinlər bu mərhələnin birləşməsindən çıxarılır, qalan məşinlər yoxlama və render davam etdirir; yalnız heç bir məşin qalmasa tam mərhələ dayandırılır.
- Atlanan toplanmasını, hesabat barmaq izini, loopback ailəsi ilə real cihaz ailəsinin ortaq sətirlərinin barmaq izlərini və real cihaz sətirlərinin daxili barmaq izlərini müqayisə edir.
- `--render --offline` yalnız keşi oxuyub cədvəlləri və diaqramları yenidən yaradır.

## Real cihaz və müqayisə

Real ssenarilər üçün `/dev/net/tun` (Linux), `utun` (macOS) və ya Wintun (Windows) açıma imtiyazı tələb olunur və sahibin ünvanları ilə marşrutizasiya cədvəlini dəyişdirir. Məqsədxoş məşində və ya ayrılmaşan ad fəzasında icra etmək tövsiyə olunur.

- Linux adətən `CAP_NET_ADMIN` tələb edir, macOS root, Windows isə administrator imtiyazı tələb edir.
- İcazəli olmayan məşinlər real sətirləri atlanır kimi işarə edir, bütün toplama mərhələsini dayandırmır.
- Windows-da hər iki tətbiq `wintun.dll`-i öz-özünə təhlil edir; çatışmayan mövqeyi lazım olduqda `ITUN_WINTUN_DLL` dəyərini təyin edin, toplama skripti onu uzaq işləmə mühitinə ötürər.

`tun-rs` müqayisəsi yalnız `cmp` xüsusiyyəti əldə alındıqda mövcuddur. Eyni IPv6 ünvanları, MTU və UDP loopback trafikindən istifadə edir, ölçmə metodu `itun` sətilləri ilə uyğundur, buna görə eyni məşindəki sətillər birbaşa müqayisə oluna bilər.

Bu dəstləmənin ümumi baxışı sənədin başındakı «Performans Qiymətləndirməsi» bölməsində, bütün ssenarilər və real şəbəkə adapteri təfərrüatları isə sənədin sonundakı «Performans Qiymətləndirməsi Təfərrüatları» bölməsində göstərilir; hər crate-ın müvafiq bölməsi eyni məlumat dövrü ilə generasiya olunur.

## Testlər

Hesabatlarda səssiz xətalar verməyə ən ehtimal olununan arifmetika `tests/` tərəfindən əhatə olunur: P50/P99 interpolyasiyası, sürət çevirmələri və atlanan sətirlərin hesabat barmaq izinə qatılmaması. `test-util` xüsusiyyətini əldə alıb işlət:

```sh
cargo test -p itun_bench --features test-util
```

## Performans qiymətləndirmə detalları

${ ./bench/detail.md }

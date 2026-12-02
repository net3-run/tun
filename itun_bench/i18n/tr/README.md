# itun_bench

`itun` paket işleme ve uçtan uca performans referans seti.

Veri aktarım hızı, birim başına P50/P99 gecikme, RSS, bağlam değiştirme sayaçları ve deterministik çıktı parmak izini toplu olarak toplar; ayrıcalıksız bellek içi cihazlarda çalıştırılabilir, gerçek TUN cihazlarında diğer uygulamalarla karşılaştırılabilir.

Bu, çalışma alanında kullanılan ve dışarıda yayınlanmayan bir araçtır; giriş noktası `examples/bench.rs` ve iki adet `harness = false` değerine sahip `[[bench]]` hedefidir.

## Performans Değerlendirmesi

${ ./bench.md }

## Temel Kullanım

```sh
# İki seti çalıştır ve JSON çıktısı üret
cargo run --profile bench --example bench -p itun_bench -- --json all

# Sadece paket işleme
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Gerçek TUN halkasını ekle; /dev/net/tun, utun veya Wintun açma izni gerekir
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Tek bir harness'i doğrudan da çalıştırabilirsiniz:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Setler

### Paket İşleme Seti

Cihaz açmadan `itun_pkt` ve `itun_mux` sıcak yollarını doğrudan ölçer.

| Senaryo | İçerik | Birim |
| --- | --- | --- |
| `ipv6_parse` | Sabit uzunluklu IPv6 başlığını ayrıştırır ve hedef adrese göre süzer; yönlenebilir, yerel bağlantı ve çok yayın paketlerini harmanlar | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP kontrol toplamını yeniden yazar | `pkt` |
| `gro_tcp` / `gro_udp` | Aynı akış bölümlerinin parti hâlinde alma (GRO) | `batch` |
| `gso_tcp` / `gso_udp` | Bir süper paketin gönderim bölümlenmesi | `split` |
| `mux_cache_hit` | Akış önbellek isabeti sonrası yönlendirme | `batch` |
| `mux_lpm_miss` | Önbellek temizlendikten sonra en uzun önek eşleştirme | `batch` |

### Uçtan Uca Seti

Varsayılan senaryo `serve_local`, `MockTunPair` üzerinde tam bir halka dolaşım çalıştırır: karşı taraf isteği enjekte eder, sanal ağ adres ve portları değiştirdikten sonra yanıtı geri gönderir, karşı taraf yanıtı tüketir. Tek bir gidip-gelme; cihaz paket alma, süzme, havuz ataması, ağ dağıtımı ve cihaz gönderimini kapsar.

`--real-tun`, `real_tun` senaryosunu ekler ve gerçek cihazda aynı halka dolaşımı çalıştırır:

- Linux: `itun+vnet_hdr` ve `itun` yapılandırmaları.
- macOS: `utun` üzerinde `itun`.
- Windows: Wintun üzerinde `itun`.

`cmp` özelliği etkinleştirildiğinde, gerçek senaryolar `tun-rs` karşılaştırma satırlarını da çalıştırır.

### Ölçüm Ölçütü

Her senaryo önce bir iş yükü partisini kalibre eder, bir örnek hedef pencereye yaklaşacak şekilde ayarlanır, ardından 31 örnek toplanır.

Her iki set de cihazın gerçekten taşıdığı yük baytlarına göre istatistik üretir, bu nedenle farklı platformlardaki satırlar doğrudan karşılaştırılabilir.

Her satır raporu:

- `p50_ns` / `p99_ns`: Birim işin medyan ve 99. yüzdelik süresi.
- `mpps` / `throughput_gbps`: Medyan örnekteki paket sayısından ve bayt sayısından türetilir.
- `rss_kib`: Süreç tepe daimi bellek.
- `sys_cnt` / `ctx_sw`: İsteğe bağlı ve isteğe bağlı olmayan bağlam geçişleri; Windows'ta eşdeğer sayaç yoktur, iki sütun her zaman sıfırdır.
- `parity`: Bu senaryonun çıktısının deterministik parmak izi.

Her iki uçtan uca senaryonun parmak izi de cihazın gerçekten geri gönderdiği baytlardan alınır; yanlış paket geri göndermek parmak izini değiştirir, paket geri göndermemek o satırı atlanmış yapar.

Hedef gidip-gelme sayısına ulaşamayan, cihaz açma başarısız olan veya ölçüm sırasında hata veren satırlar tamamen atlanmış olarak işaretlenir ve rapor parmak izi karşılaştırmasına dahil edilmez.

## Komut Satırı Parametreleri

Çalışma zamanı parametreleri `--` sonrası gelir:

- Konum parametreleri `pkt`, `tun`, `all`: Set seçimi, varsayılan `all`.
- `--json`: Standart çıkışa bir JSON raporu basar; çoklu ana bilgisayar toplama betikleri tarafından ayrıştırılır.
- `--real-tun`: Ayrıcalık gerektiren gerçek cihaz senaryolarını ekler.
- `--sec <sn>`: Tek örnek için hedef pencere, aralık `0.001` ila `1.0`, varsayılan `0.05`.
- `--filter <alt_dizgi>`: Yalnızca senaryo adı veya uygulama adı bu alt dizgiyi içeren satırları korur.
- `--bench`: Cargo'nun `harness = false` hedefine aktardığı işaret, program tarafından yok sayılır.

`--features cmp` bir Cargo derleme zamanı özelliğidir, çalışma zamanı parametresi değildir; `tun-rs` karşılaştırma uygulamasını ikiliye derler.

Bilinmeyen parametreler standart hataya yazılır ve yok sayılır; sarmal betik kendi parametrelerini ekleyebilir, uzun süreli toplama yarıda kesilmez.

## JSON Raporu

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

Sayısal alanlar yalnızca konumu gösterir, ölçüm sonucu değildir.

Alan açıklamaları:

- `parity`: Yalnızca atlanmamış satırların `senaryo/uygulama:çıktı_parmak_izi` değerlerini kapsar, sıralandıktan sonra özetlenir; süreden bağımsızdır, dolayısıyla farklı ana bilgisayarlar ve farklı derlemeler çıktılar aynıysa aynı değeri üretir.
- `meta`: İşletim sistemi, mimari, kullanılabilecek paralellik derecesi ve mümkün olduğunda tespit edilen CPU modeli.
- `unit`: Bir zamanlama biriminin çalıştırma sayısı, örneğin bir paket, bir parti veya bir bölümlenme.
- `iter`: Bir örnekteki birim sayısı.
- `skip`: Boş değilse o satır ölçülmemiş demektir, diğer sayısal alanlar sıfırdır.

Atlanmış satırlar rapor parmak izine dahil edilmez: tek bir yetki başarısızlığı veya cihaz meşguliyeti, çıktının belirsiz olduğu anlamına gelmez; toplama betiği atlanan senaryoları ve nedenlerini ayrı olarak karşılaştırır.

## Çoklu Ana Bilgisayar Toplama

`bench/bench.js`, `~/.config/action/bench.js` dosyasındaki ana bilgisayar listesine göre her ana bilgisayarda yerel derleme yapıp verileri toplar, ham raporu `bench/data/<ana_bilgisayar>.json` dosyasına yazar, ana bilgisayarlar arası parmak izini doğruladıktan sonra grafikleri yükler ve her değerlendirilen crate'in `i18n/zh/bench.md` ile `bench/detail.md` dosyalarına özet ve ayrıntıları işler: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` ve gerçek ağ arabirimi satırlarına karşılık gelen `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # listedeki tüm ana bilgisayarlar
./itun_bench/bench/bench.js --local         # yalnızca yerel makine
./itun_bench/bench/bench.js --host n1,winyx # belirli ana bilgisayarlar
./itun_bench/bench/bench.js --real-tun      # gerçek cihaz satırlarını ekle ve --features cmp kullan
./itun_bench/bench/bench.js --render        # toplama yapma, önbellekten yeniden oluştur
./itun_bench/bench/bench.js --offline       # mevcut SVG bağlantılarını koru, yükleme
./itun_bench/bench/bench.js --timeout 1800  # ana bilgisayar başına duvar saati sınırı, varsayılan 1800 sn
```

Toplama bir geçici dizin üzerinden yazar; bu sayede ana bilgisayar başarısız olduğunda veya zaman aşımında bir önceki iyi sonuç korunur ve yarıda kalmış dosyalar bu tura karışmaz.

- Başarısız ana bilgisayarlar bu turun birleştirilmesinden hariç tutulur, kalan ana bilgisayarlar doğrulama ve oluşturmaya devam eder; yalnızca hiç ana bilgisayar kalmazsa tüm tur durdurulur.
- Atlanmış kümesi, rapor parmak izi, halka dolaşım ailesi ile gerçek cihaz ailesi ortak satırlarının parmak izi ve gerçek cihaz satırlarının iç parmak izi karşılaştırılır.
- `--render --offline` yalnızca önbelleği okuyarak tabloları ve grafikleri yeniden oluşturur.

## Gerçek Cihaz ve Karşılaştırma

Gerçek senaryolar, `/dev/net/tun` (Linux), `utun` (macOS) veya Wintun (Windows) açma yetkisi gerektirir ve ana bilgisayarın adres ile yönlendirme tablosunu değiştirir. Adanan bir ana bilgisayarda veya izole bir ad alanında çalıştırılması önerilir.

- Linux genellikle `CAP_NET_ADMIN` gerektirir, macOS root, Windows yönetici yetkisi ister.
- Yetkisiz ana bilgisayarlar gerçek satırları atlanmış olarak işaretleir, tüm turun toplanmasını durdurmaz.
- Windows'ta her iki uygulama da `wintun.dll`'i kendisi ayrıştırır; varsayılan olmayan bir konum gerekiyorsa `ITUN_WINTUN_DLL` değişkenini ayarlayın, toplama betiği bunu uzak çalışma ortamına aktarır.

`tun-rs` karşılaştırması yalnızca `cmp` özelliği etkinleştirildiğinde mevcuttur. Aynı IPv6 adresleri, MTU ve UDP halka dolaşım trafiğini kullanır; ölçüm ölçütü `itun` satırlarıyla aynıdır, bu yüzden aynı ana bilgisayar üzerindeki satırlar doğrudan karşılaştırılabilir.

Bu paketin genel bakışı metnin başındaki "Performans Testi" bölümünde, tüm senaryolar ve gerçek ağ arabirimi ayrıntıları ise metnin sonundaki "Performans Testi Ayrıntıları" bölümünde yer alır; her crate'in ilgili bölümü aynı veri turundan üretilir.

## Test

Raporlarda en sessiz hata verebilecek aritmetik, `tests/` tarafından kapsanır: P50/P99 enterpolasyonu, oran dönüşümü ve atlanmış satırların rapor parmak izine dahil edilmemesi. `test-util` özelliği etkinleştirildikten sonra çalıştırın:

```sh
cargo test -p itun_bench --features test-util
```

## Performans Değerlendirmesi Ayrıntıları

${ ./bench/detail.md }

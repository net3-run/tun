# itun_bench

Suite benchmark kinerja pemrosesan paket dan end-to-end untuk `itun`.

Mengumpulkan secara terpadu throughput, latensi P50/P99 per satuan, RSS, penghitung pergantian konteks, dan sidik jari keluaran deterministik; dapat dijalankan pada perangkat memori tanpa privilese maupun pada perangkat TUN nyata untuk membandingkan dengan implementasi lain.

Ini adalah alat internal workspace yang tidak dipublikasikan; titik masuknya ada di `examples/bench.rs` dan dua `[[bench]]` dengan `harness = false`.

## Evaluasi Kinerja

${ ./bench.md }

## Pemakaian Dasar

```sh
# Jalankan dua suite dan keluarkan hasilnya sebagai JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Hanya uji pemrosesan paket
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Tambahkan loopback TUN nyata; memerlukan izin untuk membuka /dev/net/tun, utun, atau Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Anda juga dapat menjalankan harness tunggal secara langsung:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suite

### Suite Pemrosesan Paket

Tidak membuka perangkat, langsung mengukur jalur panas `itun_pkt` dan `itun_mux`.

| Skenario | Isi | Satuan |
| --- | --- | --- |
| `ipv6_parse` | Memarsing header IPv6 berukuran tetap dan memfilter berdasarkan alamat tujuan, mencampurkan paket yang dapat dirutekan, link-local, dan multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Menulis ulang checksum TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Agregasi penerimaan sekumpulan segmen dari satu alur | `batch` |
| `gso_tcp` / `gso_udp` | Pemecahan segmen pengiriman dari satu superpacket | `split` |
| `mux_cache_hit` | Pembagian alur setelah cache alur dikenai | `batch` |
| `mux_lpm_miss` | Setelah cache dikosongkan, menggunakan pencocokan prefix terpanjang | `batch` |

### Suite End-to-End

Skenario bawaan `serve_local` menjalankan loopback lengkap di atas `MockTunPair`: pihak lawan menyuntikkan permintaan, jaringan virtual menukar alamat dan port lalu mengirim balasan, pihak lawan mengonsumsi balasan. Satu round-trip mencakup penerimaan paket perangkat, pemfilteran, alokasi pool, distribusi jaringan, dan pengiriman perangkat.

`--real-tun` menambahkan skenario `real_tun`, menjalankan loopback yang sama di perangkat nyata:

- Linux: dua konfigurasi `itun+vnet_hdr` dan `itun`.
- macOS: `itun` di atas `utun`.
- Windows: `itun` di atas Wintun.

Setelah fitur `cmp` diaktifkan, skenario nyata juga akan menjalankan baris perbandingan `tun-rs`.

### Metrik Pengukuran

Setiap skenario terlebih dahulu mengkalibrasi sejumlah kerja agar satu sampel mendekati jendela target, lalu mengumpulkan 31 sampel.

Kedua suite menghitung berdasarkan byte beban yang benar-benar dipindahkan perangkat, sehingga baris dari platform berbeda dapat dibaca langsung berdampingan.

Setiap baris melaporkan:

- `p50_ns` / `p99_ns`: durasi median dan persentil ke-99 per satuan kerja.
- `mpps` / `throughput_gbps`: diturunkan dari jumlah paket dan byte pada sampel median.
- `rss_kib`: memori residu puncak proses.
- `sys_cnt` / `ctx_sw`: pergantian konteks sukarela dan tidak sukarela; Windows tidak memiliki penghitung yang sesuai, kedua kolom selalu nol.
- `parity`: sidik jari deterministik dari keluaran skenario tersebut.

Sidik jari kedua skenario end-to-end diambil dari byte yang benar-benar dikirim balik oleh perangkat, sehingga paket balasan yang salah akan mengubah sidik jari, dan tidak ada balasan akan membuat baris tersebut menjadi lompat.

Baris yang tidak mencapai jumlah round-trip target, gagal membuka perangkat, atau mengalami kesalahan saat pengukuran akan ditandai lompat secara keseluruhan dan tidak ikut dalam perbandingan sidik jari laporan.

## Argumen Baris Perintah

Argumen waktu berjalan berada setelah `--`:

- Argumen posisional `pkt`, `tun`, `all`: memilih suite, bawaan `all`.
- `--json`: mencetak laporan JSON ke stdout, untuk dianalisis oleh skrip pengumpulan multi-host.
- `--real-tun`: menambahkan skenario perangkat nyata yang memerlukan privilese.
- `--sec <detik>`: jendela target per sampel, rentang `0.001` hingga `1.0`, bawaan `0.05`.
- `--filter <substring>`: hanya menyimpan baris yang nama skenario atau nama implementasinya mengandung substring tersebut.
- `--bench`: penanda yang diberikan Cargo ke target `harness = false`, diabaikan oleh program.

`--features cmp` adalah fitur waktu kompilasi Cargo, bukan argumen waktu berjalan; fitur ini mengompilasi implementasi perbandingan `tun-rs` ke dalam biner.

Argumen yang tidak dikenal dicetak ke stderr lalu diabaikan, sehingga skrip pembungkus dapat menambah argumennya sendiri tanpa menghentikan pengumpulan berdurasi panjang.

## Laporan JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "Tipe CPU"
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

Bidang numerik hanya menunjukkan posisi, bukan hasil pengukuran.

Penjelasan bidang:

- `parity`: hanya mencakup `skenario/implementasi:sidik jari keluaran` dari baris yang tidak dilompati, di-hash setelah diurutkan, tidak terkait durasi, sehingga host berbeda, build berbeda, selama keluaran konsisten akan menghasilkan nilai yang sama.
- `meta`: sistem operasi, arsitektur, tingkat paralelisasi yang tersedia, dan tipe CPU yang terdeteksi secara best-effort.
- `unit`: jumlah eksekusi per satuan waktu, misalnya satu paket, satu batch, atau satu pemecahan segmen.
- `iter`: jumlah satuan yang terkandung dalam satu sampel.
- `skip`: non-kosong menandakan baris tersebut tidak diukur, bidang numerik lainnya bernilai nol.

Baris yang dilompati tidak masuk ke sidik jari laporan: satu kegagalan izin atau perangkat sibuk tidak berarti keluaran tidak pasti, skrip pengumpulan akan membandingkan secara terpisah skenario mana yang dilompati beserta alasannya.

## Pengumpulan Multi-Host

`bench/bench.js` berdasarkan daftar host dalam `~/.config/action/bench.js`, mengompilasi secara native dan mengumpulkan data satu per satu, menulis laporan mentah ke `bench/data/<host>.json`, memvalidasi sidik jari lintas host lalu mengunggah grafik, serta merender ringkasan dan detail di `i18n/zh/bench.md` dan `bench/detail.md` pada setiap crate yang dievaluasi: `itun`, `itun_pkt`, `itun_mux`, `itun_bench`, serta `itun_linux`, `itun_mac`, `itun_win` yang sesuai baris NIC fisik.

```sh
./itun_bench/bench/bench.js                 # semua host dalam daftar
./itun_bench/bench/bench.js --local         # hanya host lokal
./itun_bench/bench/bench.js --host n1,winyx # host tertentu
./itun_bench/bench/bench.js --real-tun      # tambahkan baris perangkat nyata, dan gunakan --features cmp
./itun_bench/bench/bench.js --render        # tidak mengumpulkan, render ulang dari cache
./itun_bench/bench/bench.js --offline       # pertahankan tautan SVG yang ada, tidak mengunggah
./itun_bench/bench/bench.js --timeout 1800  # batas wall-clock per host, bawaan 1800 detik
```

Pengumpulan ditulis melalui direktori staging, sehingga saat host gagal atau timeout, hasil baik sebelumnya dipertahankan dan file setengah ditulis tidak akan mencampurkan ke putaran ini.

- Host yang gagal dikecualikan dari penggabungan putaran ini, host lainnya melanjutkan validasi dan rendering; hanya jika tidak ada host tersisa yang membuat seluruh putaran dibatalkan.
- Membandingkan himpunan lompat, sidik jari laporan, sidik jari baris bersama antara keluarga loopback dan keluarga perangkat nyata, serta sidik jari internal baris perangkat nyata.
- `--render --offline` hanya membaca cache untuk meregenerasi tabel dan grafik.

## Perangkat Nyata dan Perbandingan

Skenario nyata memerlukan izin untuk membuka `/dev/net/tun` (Linux), `utun` (macOS), atau Wintun (Windows), dan akan mengubah tabel alamat serta rute host. Disarankan dijalankan di host khusus atau namespace terisolasi.

- Linux biasanya memerlukan `CAP_NET_ADMIN`, macOS memerlukan root, Windows memerlukan hak administrator.
- Host tanpa izin akan menandai baris nyata sebagai lompat, bukan membatalkan seluruh putaran pengumpulan.
- Implementasi di kedua sisi Windows masing-masing memuat `wintun.dll`; jika lokasi non-default diperlukan, setel `ITUN_WINTUN_DLL`, skrip pengumpulan akan meneruskannya ke lingkungan eksekusi jarak jauh.

Perbandingan `tun-rs` hanya ada saat fitur `cmp` diaktifkan. Ia menggunakan alamat IPv6, MTU, dan trafik loopback UDP yang sama, metrik pengukurannya konsisten dengan baris `itun`, sehingga baris di host yang sama dapat dibaca langsung berdampingan.

Ringkasan suite ini lihat di bagian "Uji Kinerja" di awal dokumen; seluruh skenario dan detail NIC fisik lihat di bagian "Detail Uji Kinerja" di akhir. Bagian yang bersesuaian di setiap crate dihasilkan dari data putaran yang sama.

## Pengujian

Aritmetika yang paling rentan kesalahan diam-diam di laporan dicover oleh `tests/`: interpolasi P50/P99, konversi laju, dan baris lompat tidak masuk ke sidik jari laporan. Jalankan setelah mengaktifkan fitur `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Detail Evaluasi Kinerja

${ ./bench/detail.md }

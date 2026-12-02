# itun_bench

Suite penjejakan prestasi pengendalian pakej dan hujung-ke-hujung untuk `itun`.

Mengumpul secara seragam metrik throughput, latensi P50/P99 per unit, RSS, kiraan tukar konteks, dan genggaman output deterministik; boleh dijalankan pada peranti memori tanpa keistimewaan, serta membandingkan implementasi lain pada peranti TUN sebenar.

Ini ialah alat yang digunakan dalam ruang kerja dan tidak diterbitkan secara luar; titik masuk ialah `examples/bench.rs` dan dua `[[bench]]` dengan `harness = false`.

## Penjejakan Prestasi

${ ./bench.md }

## Penggunaan Asas

```sh
# Jalankan dua suite dan output dalam JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Hanya uji pengendalian pakej
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Tambah gelung TUN sebenar; memerlukan keizinan untuk membuka /dev/net/tun, utun atau Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Anda juga boleh menjalankan satu harness secara terus:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suite

### Suite Pengendalian Pakej

Tanpa membuka peranti, terus mengukur laluan panas `itun_pkt` dan `itun_mux`.

| Senario | Kandungan | Unit |
| --- | --- | --- |
| `ipv6_parse` | Parse header IPv6 berpanjang tetap dan tapis mengikut alamat tujuan, dengan campuran pakej boleh laluan, pautan setempat dan multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Tulis semula checksum TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Pengagregatan penerimaan segmen aliran sama dalam satu batch | `batch` |
| `gso_tcp` / `gso_udp` | Pengsegeman penghantaran satu superpakej | `split` |
| `mux_cache_hit` | Pemisahan selepas kena cache aliran | `batch` |
| `mux_lpm_miss` | Selepas mengosongkan cache, gunakan padanan prefiks terpanjang | `batch` |

### Suite Hujung-ke-Hujung

Senario lalai `serve_local` menjalankan gelung penuh pada `MockTunPair`: pihak lawan menyuntik permintaan, rangkaian maya bertukar alamat dan port sebelum menghulurkan semula, pihak lawan memproses respons. Satu penghantaran-kepulangan merangkumi penerimaan pakej peranti, penapisan, penugasan kolam, pengagihan rangkaian dan penghantaran peranti.

`--real-tun` menambah senario `real_tun`, menjalankan gelung yang sama pada peranti sebenar:

- Linux: dua konfigurasi, `itun+vnet_hdr` dan `itun`.
- macOS: `itun` pada `utun`.
- Windows: `itun` pada Wintun.

Apabila ciri `cmp` diaktifkan, senario sebenar juga akan menjalankan baris pembanding `tun-rs`.

### Standard Pengukuran

Setiap senario dahulu mengkalibrasi satu batch beban kerja agar satu sampel menghampiri tetingkap sasaran, kemudian mengumpul 31 sampel.

Kedua-dua suite mengira berdasarkan bait beban yang sebenarnya dipindahkan oleh peranti, jadi baris antara platform berbeza boleh dibaca secara terus.

Setiap baris melaporkan:

- `p50_ns` / `p99_ns`: masa per unit kerja pada median dan peratusan ke-99.
- `mpps` / `throughput_gbps`: diterbitkan daripada bilangan pakej dan bait pada sampel median.
- `rss_kib`: memori kediam puncak proses.
- `sys_cnt` / `ctx_sw`: tukar konteks sukarela dan tidak sukarela; Windows tiada kiraan sepadan, dua lajur sentiasa sifar.
- `parity`: genggaman deterministik output senario tersebut.

Genggaman kedua-dua senario hujung-ke-hujung diambil daripada bait yang benar-benar dihulurkan oleh peranti; maka pakej silap akan mengubah genggaman, dan tiada pakej balik akan menjadikan baris tersebut dilangkau.

Baris yang tidak mencapai bilangan penghantaran-kepulangan sasaran, gagal membuka peranti, atau ralat semasa pengukuran, ditandakan sebaris sebagai dilangkau dan tidak mengambil bahagian dalam perbandingan genggaman laporan.

## Parameter Baris Perintah

Parameter masa pelaksanaan berada selepas `--`:

- Parameter kedudukan `pkt`, `tun`, `all`: memilih suite, lalai `all`.
- `--json`: mencetak satu laporan JSON ke output piawai, untuk skrip pengumpulan pelbagai hos.
- `--real-tun`: menambah senario peranti sebenar yang memerlukan keistimewaan.
- `--sec <saat>`: tetingkap sasaran bagi satu sampel, julat `0.001` hingga `1.0`, lalai `0.05`.
- `--filter <substring>`: hanya kekalkan baris yang nama senario atau nama implementasi mengandungi substring tersebut.
- `--bench`: tanda yang Cargo hantar ke target `harness = false`, diabaikan oleh program.

`--features cmp` ialah ciri masa kompilasi Cargo, bukan parameter masa pelaksanaan; ia memaut implementasi pembanding `tun-rs` ke dalam binari.

Parameter tidak dikenali dicetak ke ralat piawai kemudian diabaikan; skrip pembungkusan boleh menambah parameternya sendiri tanpa membatalkan pengumpulan jangka panjang.

## Laporan JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "Model CPU"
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

Medan nilai hanya menunjukkan kedudukan, bukan hasil pengukuran.

Penjelasan medan:

- `parity`: hanya merangkumi `senario/implementasi:genggaman_output` bagi baris yang tidak dilangkau, diheshkan selepas diisih, tiada kaitan dengan masa; maka hos berbeza dan binaan berbeza akan mendapat nilai yang sama selagi outputnya seragam.
- `meta`: sistem pengendali, seni bina, tingkat keparalelan yang tersedia, dan model CPU yang dikesan secara terbaik.
- `unit`: bilangan pelaksanaan per unit masa, contohnya satu pakej, satu batch, atau satu pengsegeman.
- `iter`: bilangan unit dalam satu sampel.
- `skip`: bukan kosong bermaksud baris tersebut tidak diukur, medan nilai lain sifar.

Baris dilangkau tidak masuk ke dalam genggaman laporan: kegagalan keizinan sekali atau peranti sibuk tidak bermakna output tidak pasti; skrip pengumpulan akan membandingkan senario mana yang dilangkau dan sebabnya secara berasingan.

## Pengumpulan Pelbagai Hos

`bench/bench.js` berdasarkan senarai host dalam `~/.config/action/bench.js`, melakukan pengkomilan natif dan pengumpulan secara berurutan untuk setiap host, menuliskan laporan mentah ke `bench/data/<host>.json`, mengesahkan cap jari rentang host sebelum memuat naik carta, dan merakan ringkasan serta butiran dalam `i18n/zh/bench.md` dan `bench/detail.md` bagi setiap crate yang dievaluasi: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` serta `itun_linux`, `itun_mac`, `itun_win` yang sepadan dengan baris NIC fizikal.

```sh
./itun_bench/bench/bench.js                 # semua hos dalam senarai
./itun_bench/bench/bench.js --local         # hos setempat sahaja
./itun_bench/bench/bench.js --host n1,winyx # hos tertentu
./itun_bench/bench/bench.js --real-tun      # tambah baris peranti sebenar, dan guna --features cmp
./itun_bench/bench/bench.js --render        # tidak mengumpul, render semula mengikut cache
./itun_bench/bench/bench.js --offline       # kekalkan pautan SVG sedia ada, tidak memuat naik
./itun_bench/bench/bench.js --timeout 1800  # had masa dinding per hos, lalai 1800 saat
```

Pengumpulan ditulis melalui direktori sementara, maka apabila hos gagal atau masa tamat, hasil baik dari pusingan sebelumnya dikekalkan; tidak akan mencampurkan fail separa ditulis ke pusingan ini.

- Hos yang gagal dibuang dari gabungan pusingan ini; hos lain terus mengesahkan dan merender; pusingan penuh hanya dihentikan jika tiada hos yang tinggal.
- Membandingkan set dilangkau, genggaman laporan, genggaman baris dikongsi antara keluarga gelung dan keluarga peranti sebenar, serta genggaman dalaman baris peranti sebenar.
- `--render --offline` hanya membaca cache dan menjana semula jadual serta carta.

## Peranti Sebenar dan Pembanding

Senario sebenar memerlukan keizinan untuk membuka `/dev/net/tun` (Linux), `utun` (macOS) atau Wintun (Windows), dan akan mengubah alamat serta jadual laluan hos. Disyorkan dijalankan pada hos khusus atau ruang nama terasing.

- Linux biasanya memerlukan `CAP_NET_ADMIN`, macOS memerlukan root, Windows memerlukan keizinan pentadbir.
- Hos tanpa keizinan akan menandakan baris sebenar sebagai dilangkau, bukan menghentikan keseluruhan pengumpulan.
- Kedua-dua implementasi di Windows menafsir `wintun.dll` secara sendiri; apabila lokasi selain lalai diperlukan, tetapkan `ITUN_WINTUN_DLL`; skrip pengumpulan akan menghantarkannya ke persekitaran pelaksanaan jarak jauh.

Pembanding `tun-rs` hanya wujud apabila ciri `cmp` diaktifkan. Ia menggunakan alamat IPv6, MTU dan trafik gelung UDP yang sama, standard pengukuran selaras dengan baris `itun`, maka baris pada hos yang sama boleh dibaca secara terus.

Ringkasan keseluruhan set ini boleh dilihat di bahagian「Pencubaan Prestasi」di awal teks; semua senario dan butiran NIC fizikal di bahagian「Butiran Pencubaan Prestasi」di hujung teks; setiap bahagian crate yang sepadan dijana daripada pusingan data yang sama.

## Ujian

Aritmetik yang paling kerap tersilap senyap dalam laporan dicakup oleh `tests/`: interpolasi P50/P99, penukaran kadar, dan baris dilangkau tidak mengambil bahagian dalam genggaman laporan. Jalankan selepas mengaktifkan ciri `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Butiran Penjejakan Prestasi

${ ./bench/detail.md }

# itun_pkt

Paket pool, penganalisis header, penyaring noise, checksum, dan mesin GRO/GSO untuk kartu virtual IPv6 murni.

Backend platform menggunakannya untuk menangani penerimaan dan pengiriman paket, jaringan virtual menggunakannya untuk implementasi encapsulation dan segmentasi; kedua sisi berbagi geometri buffer yang sama, menghindari perpindahan atau pengisian nol payload di jalur panas.

Memory pool single-core berbasis [hio_buf](https://crates.io/crates/hio_buf), dialokasikan per tier berdasarkan blok yang selaras halaman.

## Evaluasi Performa

${ ./bench.md }

## Kemampuan Inti

### Buffer Tanpa Pengisian Nol

`PktPool` mempersempit `hio_buf::BufPool` menjadi empat tier ukuran yang dibutuhkan paket; satu panggil `alloc_one` menyelesaikan alokasi.

`PktBuf` mencatat titik awal payload, panjang, dan interval terinisialisasi `init_lo..init_hi`. Blok baru tidak direset ke nol; hanya ketika API harus mengekspos byte yang belum diinisialisasi sebagai `&[u8]`, batas yang sesuai baru dilengkapi, sehingga jalur penerimaan paket sama sekali tidak menghasilkan traffic pengisian nol.

Cadangan header dan trailer keduanya berupa pergeseran pointer: edit `push_head` / `pull_head`, `push_tail` / `pull_tail` tidak memindahkan payload; `spare_head_mut` dan `spare_tail_mut` menuliskan langsung ke area cadangan sebelum commit.

Cadangan header default 128 byte, cadangan trailer 32 byte, satu batch pr-alokasi 64 slot. `block_byte` mengembalikan ukuran blok pool yang dicapai oleh geometri tertentu; `block_cap` mengembalikan kapasitas payload blok yang sama setelah dikurangi cadangan header dan trailer; `cfg_fits_block` memeriksa apakah geometri penerimaan paket muat di blok pool terbesar (termasuk header IPv6 tetap); `max_block_byte` memberikan batas atas blok pool.

### Analisis dan Penyaringan

`Ipv6View::parse` melakukan satu pemeriksaan batas terhadap header IPv6 tetap, lalu memotong view berdasarkan panjang payload yang dideklarasikan di header; mengembalikan `None` jika versi bukan 6 atau panjang yang dideklarasikan melebihi buffer.

`flow_hash` hanya meng-hash field yang tidak berubah per paket: flow label, alamat sumber/destinasi, next header, serta port TCP/UDP/SCTP yang langsung mengikuti header tetap. Panjang payload, traffic class, dan hop count tidak ikut serta, sehingga paket berukuran berbeda dari flow yang sama jatuh ke antrean yang sama.

Pembacaan port mensyaratkan header lapisan transmisi langsung mengikuti header tetap; jika ada header ekstensi, `src_port` dan `dst_port` mengembalikan `None` tanpa melakukan traversal header.

`should_keep` hanya menyaring berdasarkan alamat destinasi, karena alamat destinasi menentukan apakah paket dikirim ke host ini. `FilterCfg::strict` membuang `fe80::/10` dan `ff00::/8` sekaligus; paket non-IPv6 selalu dibuang.

### Identitas Flow

`FlowKey` adalah identitas flow yang digunakan bersama oleh GRO dan mux. `FlowKey::new(src, dst)` membangun kunci yang hanya berisi pasangan alamat dari dua alamat `u128`; `addr_hash` mengembalikan hash pasangan alamat, yang digunakan cache flow mux untuk memilih grup. Field-field ini bersifat internal dan tidak masuk ke antarmuka publik.

### Checksum

Implementasi checksum mengikuti RFC 1071, menjumlahkan kata 32-bit native-endian di 8 kanal akumulasi `u64` paralel, lalu melipatnya menjadi 16 bit, menghindari rantai dependensi panjang dan memudahkan vektorisasi otomatis.

- `inet_csum` mengakumulasikan segmen byte ke jumlah awal yang diberikan pemanggil.
- `ipv6_pseudo_sum` mengakumulasikan pseudo-header IPv6; `compute_partial_csum` mengembalikan jumlah parsial yang dapat langsung dilanjutkan oleh perangkat offload.
- `fill_l4_csum` menerima paket TCP/UDP dengan header IPv6 tetap, mengosongkan field checksum di tempat dan menulis nilai penuh; mengembalikan `false` tanpa mengubah paket jika header terpotong, field panjang kontradiktif, atau protokol tidak didukung.
- Jika hasil perhitungan adalah 0, tulis `0xffff` agar pihak lawan tidak menafsirkan field nol sebagai "checksum tidak diaktifkan".

### Agregasi Penerimaan

`GroTable::coalesce` menggabungkan segmen flow yang sama secara linier dalam satu batch berdasarkan tuple enam (termasuk `NetId`), menjaga urutan asli paket yang bertahan, dan mengembalikan jumlah yang digabungkan.

Hanya segmen TCP ACK yang membawa data yang digabungkan; handshake, koneksi terputus, dan segmen dengan flag lain tidak ikut. UDP secara default tidak digabungkan; `coalesce_with(batch, true)` mengaktifkannya, untuk jalur pengiriman yang sudah menegosiasikan offload segmentasi UDP.

Agregasi mematuhi batas panjang payload 16-bit IPv6 dan batas blok pool: saat melampaui, agregasi saat itu berakhir dan segmen berikutnya menjadi kepala agregasi baru. Setiap agregasi yang dimodifikasi hanya menghitung ulang checksum lapisan transmisi sekali di akhir batch; paket yang tidak dimodifikasi tetap mempertahankan checksum aslinya.

`UDP_GSO_SEG_MAX` adalah batas jumlah segmen yang diterima kernel dalam satu super-paket UDP GSO (kernel lama: 64); agregasi sisi pengiriman tidak boleh melampauinya.

### Segmentasi Pengiriman

`gso_split` memotong satu super-paket TCP/UDP berdasarkan `PktMeta::gso_size` dan menambahkannya ke batch keluaran; segmen terakhir mengambil byte sisa. Setiap segmen mewarisi `net_id` dan `flow_hash` dari paket sumber, serta membersihkan deskriptor GSO. `gso_split_with` memungkinkan spesifikasi cadangan header dan trailer per segmen, agar antrean dapat memenuhi komitmen geometrinya sendiri.

`GSO_SEG_MAX` membatasi jumlah segmen yang diurai sekali, mencegah `gso_size` yang sangat kecil membengkakkan satu paket menjadi puluhan ribu alokasi. Super-paket dengan payload nol tetap menghasilkan satu paket biasa. Segmen TCP mengincrement nomor urut, dan hanya segmen terakhir yang mempertahankan `FIN`/`PSH`; segmen pertama mempertahankan `CWR`.

Saat segmentasi gagal, segmen pemuka yang sudah ditambahkan ke batch keluaran masih ada; pemanggil harus roll back atau membuang batch tersebut, tidak boleh melepaskan produk setengah jadi.

`wire_ready` menulis ulang seluruh batch menjadi bentuk yang dapat langsung dikirim tanpa perangkat offload: super-paket digantikan segmen sesuai urutan asli, checksum yang menunggu dilengkapi di tempat. Paket yang tidak dapat ditulis ulang dihapus dari batch, bukan membuat seluruh putaran gagal, karena setiap paket yang tersisa harus dapat dilepas apa adanya. Jika batch tidak berisi paket offload, hanya sekali pemeriksaan deskriptor dilakukan, data tidak disentuh.

### Utilitas Pengujian

Fitur `test-util` menyediakan pembangun paket `udp6`, `udp6_flow`, `tcp6` dengan checksum yang benar, serta `echo_swap` yang menukar alamat dan port lalu menghitung ulang checksum, bersama untuk pengujian, contoh, dan suite benchmark.

## Penggunaan

Alur di bawah sesuai dengan `examples/pkt_pool.rs`: alokasikan satu paket dari pool, tulis payload IPv6/UDP, analisis header, lalu lengkapi checksum.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("bukan paket IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Field checksum awalnya nol, fill_l4_csum akan melengkapinya di tempat.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("gagal menghitung checksum".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Antarmuka

### `PktPool::alloc_one`

Pilih tier ukuran terkecil yang tersedia berdasarkan `headroom + tailroom + cap` lalu alokasikan satu paket kosong. Ketiganya nol, overflow penjumlahan, atau tidak ada tier yang muat, kembalikan `NoSpace`. Tier mungkin lebih besar dari permintaan; sisanya digabungkan ke cadangan trailer.

### `PktBuf::rx_buf_mut`

Kembalikan jendela dapat-tulis dari `head - prefix` hingga akhir blok; byte tetap dalam status "mungkin belum diinisialisasi". Backend menempatkan pointer baca kernel langsung ke jendela ini tanpa mengosongkan sebelumnya.

### `PktBuf::commit_rx`

Setelah panggil penerimaan kembali, commit `total` byte yang sebenarnya ditulis sebagai payload, dan geser titik awal maju `prefix`. Ini metode `unsafe`: saat mengembalikan `true`, kernel harus sudah menginisialisasi `total` byte pertama jendela tersebut.

### `PktBuf::put_payload`

Tambahkan segmen byte ke ujung payload, menulis langsung ke area target tanpa mengosongkan sebelumnya. Jika ruang tidak cukup, kembalikan `false`, paket tidak berubah.

### `PktBatch`

`new` pr-alokasi satu batch slot, `with_capacity` menyesuaikan kapasitas; `drain` dan `drain_prefix` mempertahankan vektor dasar dan mengosongkan elemen; `retain` mempertahankan di tempat paket yang memenuhi syarat. Batch juga mengimplementasikan `TunBatch`, sehingga `alloc_one` dapat langsung mengalokasikan dari pool yang dimiliki.

### `Ipv6View::parse`

Analisis header IPv6 tetap dan verifikasi panjang payload yang dideklarasikan. View yang dikembalikan meminjam prefix paket; baca/tulis berikutnya sebaiknya mengakhiri pinjaman sedini mungkin.

### `Ipv6View::should_keep`

Menentukan apakah dipertahankan berdasarkan alamat destinasi. Ekuivalen dengan `should_keep(pkt, cfg)` yang berdiri sendiri, yang hanya merupakan kombinasi analisis dan penentuan.

### `Ipv6View::flow_hash`

Mengembalikan hash flow, digunakan untuk memilih antrean dan menjaga afinitas flow. Header ekstensi tidak akan memicu error, hanya bagian port yang diperlakukan sebagai tidak dapat dibaca.

### `FlowKey`

Identitas flow yang digunakan bersama oleh GRO dan mux. `FlowKey::new(src, dst)` membangun kunci yang hanya berisi pasangan alamat dari dua alamat `u128`; `addr_hash` mengembalikan hash pasangan alamat, digunakan cache flow mux untuk pembucket-an. Field-field ini bersifat internal, bukan bagian dari antarmuka publik.

### `fill_l4_csum`

Lengkapi checksum untuk paket TCP/UDP dengan header IPv6 tetap. Hanya menerima header lapisan transmisi yang dapat didekodekan penuh oleh crate ini; protokol lain atau paket cacat mengembalikan `false`.

### `GroTable::coalesce`

Gabungkan di tempat dan kembalikan jumlah penggabungan. `coalesce_with(batch, udp)` mengontrol apakah UDP digabungkan atau tidak; jalur pengiriman yang belum menegosiasikan offload segmentasi UDP sebaiknya mengirim `false`.

### `gso_split` / `gso_split_with`

Potong super-paket berdasarkan deskriptor dan tambahkan ke batch keluaran. Default menggunakan cadangan 128/32 byte; gunakan `gso_split_with` jika antrean menjanjikan geometri lain.

### `GSO_SEG_MAX`

Batas atas jumlah segmen yang diurai dalam satu `gso_split`, ditetapkan 2048.

### `wire_ready`

Tulis ulang semua paket dalam batch yang memiliki GSO atau checksum menunggu dilengkapi menjadi paket biasa yang dapat langsung dilepas. Tanpa paket offload, overhead hanya sekali pemeriksaan deskriptor per paket.

### Fungsi Bantuan Checksum

- `inet_csum(data, initial)`: mengakumulasikan segmen byte mengikuti RFC 1071 ke jumlah awal 64-bit pemanggil.
- `csum_fold(acc)`: melipat akumulator 64-bit menjadi jumlah one's complement 16-bit.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: jumlah parsial pseudo-header IPv6.
- `compute_partial_csum(...)`: mengembalikan benih checksum yang dapat langsung dilanjutkan oleh perangkat offload.

### Konstanta Protokol

`IPV6_HDR_LEN` adalah 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` masing-masing 6, 17, 58, digunakan untuk pembangunan paket dan analisis.

### Fungsi Bantuan Geometri dan Penyerangan

- `block_byte(headroom, tailroom, mtu)`: mengembalikan jumlah byte blok pool yang dicapai oleh geometri tersebut; kembalikan `None` jika tidak muat.
- `block_cap(headroom, tailroom, mtu)`: mengembalikan kapasitas payload blok pool tersebut setelah dikurangi cadangan header dan trailer; kembalikan `None` jika tidak muat.
- `cfg_fits_block(headroom, tailroom, mtu)`: memeriksa apakah geometri penerimaan paket muat di blok pool terbesar, sudah memperhitungkan header IPv6 tetap.
- `max_block_byte()`: batas atas blok pool.
- `should_keep(pkt, cfg)`: analisis dan tentukan apakah sebuah paket harus dipertahankan; `FilterCfg::strict()` membuang alamat destinasi link-local dan multicast.

### Pembangun Paket Pengujian

Fitur `test-util` mengekspor `udp6`, `udp6_flow`, `tcp6`, dan `echo_swap`. Mereka menghasilkan paket dengan checksum yang benar, digunakan bersama oleh pengujian, contoh, dan suite benchmark, tidak masuk ke build rilis.

## Ketergantungan

- [itun_trait](https://crates.io/crates/itun_trait): kontrak paket dan batch, `PktMeta` dan `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pool blok selaras halaman dan tier ukuran.
- [ihash](https://crates.io/crates/ihash): hash flow.

## Rincian Evaluasi Performa

${ ./bench/detail.md }

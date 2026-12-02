# itun_trait

Lapisan kontrak data plane dan control plane untuk NIC virtual IPv6 murni.

Backend platform, mesin pemrosesan paket, dan jaringan virtual lapisan atas semuanya hanya bergantung pada tipe dan trait yang didefinisikan di sini, sehingga setiap lapisan cukup diimplementasikan sekali tanpa perlu mengetahui apakah lapisan dasarnya Linux TUN, macOS `utun`, Wintun, atau perangkat simulasi memori.

Crate ini tidak memiliki perangkat, buffer, atau runtime, dan tidak menentukan bagaimana jaringan virtual melakukan pengalamatan peer.

Semua metode asinkron mengembalikan `impl Future` polos dengan daftar tangkapan `use<..>` eksplisit, tanpa `dyn`, future ter-box, atau konstrain `Send`: runtime mengunci core per thread secara eksklusif, sehingga future dapat memegang pinjaman `!Send` sepanjang segmen.

## Kemampuan Inti

### Paket dan Batch Tanpa Salinan

`TunPkt` mengalokasikan ruang dapat-tulis sebelum dan sesudah payload: header enkapsulasi, nonce AEAD, dan tag autentikasi semua dibaca/ditulis in-place, byte payload tidak dipindahkan.

`TunBatch` membawa paket sesuai urutan kedatangan dan menggunakan ulang vektor dasarnya; jalur pengiriman memanggil `alloc_one` secara langsung untuk mengalokasikan dari pool milik batch, tanpa menyentuh pool itu sendiri.

### Antrean Asinkron

`TunQueue` menyediakan pengiriman dan penerimaan batch. Penerimaan menambahkan ke batch yang dilewatkan oleh pemanggil dan mengembalikan jumlah item baru; `Ok(0)` berarti tidak ada paket saat ini; pembatalan future penerima harus menjaga batch tetap utuh, karena runtime akan bersaing dengannya terhadap sinyal shutdown.

Pengiriman mengembalikan jumlah entri leading yang benar-benar dikonsumsi oleh perangkat; entri sisanya ditunda untuk putaran berikutnya. Backend dapat menggabungkan paket dari stream yang sama, sehingga jumlah ini mungkin lebih kecil dari jumlah paket yang dilewatkan. Kegagalan pengiriman mungkin sudah sebagian dikonsumsi; pemanggil hanya dapat membuang seluruh batch dan tidak boleh mengulang, untuk menghindari duplikasi di jaringan.

### Control Plane

`TunCtl` adalah handle sinkron pada core perangkat, `CtlSink` adalah port submit asinkron yang dapat dipegang oleh core apa pun, dan `CtlCmd` adalah kumpulan perintah bersama: tambah/hapus alamat, tambah/hapus rute, sinkronisasi tabel penuh, dan penyesuaian MTU.

- Satu alamat hanya mempertahankan satu prefix; penghapusan berlaku berdasarkan identitas alamat, dan jika entri tidak ada lagi dianggap berhasil.
- Satu prefix tujuan terkelola hanya mempertahankan satu rute; penghapusan berlaku berdasarkan identitas, dan jika tidak ada lagi dianggap berhasil.
- Baris yang dibuat oleh sistem sendiri tidak akan dihapus oleh penghapusan turunan snapshot; operasi tambah/hapus biasa juga tidak mengubah baris sistem.
- `sync_addr_li` dan `sync_route_li` adalah rekonsiliasi perangkat penuh: membandingkan berdasarkan alamat atau prefix tujuan, hanya mengirim selisih. Jika alamat yang sama muncul berulang, penulisan terakhir yang berlaku; mengubah prefix adalah satu hapus plus satu tambah.
- Perbandingan rute di kedua sisi melewati `norm_route`. Implementasi default memask prefix tujuan ke alamat jaringan dan melipat sumber unggulan yang tidak ditentukan menjadi `None`; Linux ayrıca melipat metric `0` menjadi prioritas default kernel `1024`, sehingga `metric: 0` di Linux berarti prioritas default, bukan wildcard. Implementasi harus idempotent dan memastikan `add_route`, `del_route`, `route_li` menggunakan bentuk yang sama.

### Snapshot Control Plane

`CtlCache` menyimpan alamat dan rute yang terpasang pada perangkat, sehingga `TunCtl::addr_li` dan `TunCtl::route_li` tidak perlu membaca kernel setiap kali.

Ia hanya memelihara snapshot dan aturan identitas; pemanggilan sistem, idempoten si errno, dan bentuk normalisasi per platform ditinggalkan di backend:

- Satu alamat hanya mempertahankan satu prefix; penghapusan berlaku berdasarkan identitas alamat, menghapus semua bentuk prefix untuk alamat tersebut.
- Sekara default satu prefix tujuan hanya mempertahankan satu rute; rute terkelola Linux dibedakan berdasarkan prefix tujuan plus metric, sedangkan macOS, Windows, dan perangkat simulasi deduplikasi berdasarkan prefix tujuan.
- Saat menimpa dengan tabel penuh kernel, hanya item duplikat penuh yang dihapus, sehingga rute multi-metric untuk tujuan yang sama di kernel masih terlihat sampai backend menghapus baris lama.
- Setelah alamat dihapus, rute yang mengikatnya hanya mengosongkan sumber unggulan; barisnya tetap dipertahankan.

### Siklus Hidup Jaringan Virtual

`Vnet` menetapkan empat tahap: attach, penerimaan paket, polling pengiriman, dan detach. Handle kontrol dilewatkan per panggilan, bukan disimpan di dalam jaringan, sehingga jaringan tidak dapat memegang handle yang melampaui masa hidup perangkat.

Reserved header, reserved tail, dan MTU yang dideklarasikan `VnetSpec` hanya boleh kurang dari atau sama dengan nilai konfigurasi `TunCfg`. Geometri buffer penerimaan ditentukan oleh perangkat; `run_pinned` akan menolak deklarasi yang lebih lebar sebelum membuka perangkat, `serve_local` tidak memiliki `TunCfg` untuk dibandingkan, sehingga menjadi tanggung jawab pemanggil.

### Deskripsi Paket dan Tipe Alamat

`PktMeta` tetap tidak melebihi 16 byte, membawa hash stream, `NetId`, ukuran segmen GSO, posisi checksum, dan status. Paket GSO memiliki tiga status: tanpa offload dan checksum lengkap, tanpa offload tetapi checksum belum diisi, dan dengan offload segmentasi; saat ada offload, slot checksum diturunkan dari tipe offload, `needs_csum` tidak lagi menjadi otoritatif.

`Ipv6Cidr` mempertahankan bit host saat konstruksi karena deklarasi alamat harus dikirim apa adanya ke kernel; hanya `network` dan `Ipv6Route::masked` yang menggunakan jaringan ter-mask sebagai identitas. `is_claimable` hanya memeriksa alamat, menolak alamat link-local, multicast, loopback, dan tidak ditentukan; panjang prefix diputuskan oleh pemanggil, backend secara seragam mengembalikan `NotSupported` untuk deklarasi tersebut.

`pref_src` dari `Ipv6Route` berlaku di Linux dan macOS; baris forward di Windows tidak memiliki field ini, hanya berpartisipasi dalam selisih cache; `metric` berlaku di Linux dan Windows, pesan rute macOS tidak memiliki field ini, juga hanya berpartisipasi dalam selisih cache.

Nilai default `TunCfg` sudah cukup untuk membuka NIC IPv6 single-queue: MTU 1500, reserved header 128 byte, reserved tail 32 byte, filter noise link-local dan multicast, `vnet_hdr` diaktifkan. Nama dibatasi maksimal 15 byte, karakter alfanumerik, `_`, `-`, `.`, dan tidak boleh diakhiri titik atau spasi.

## Implementasi Minimal

Implementasikan jaringan yang hanya mengosongkan batch penerimaan, dan deklarasikan satu alamat saat attach:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Tulis alamat IPv6 virtual saat attach; kegagalan akan mengakhiri eksekusi ini.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batch akan di-reuse; jika jaringan ingin menyimpan paket, salinlah sendiri ke luar.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Return 0 jika tidak ada paket untuk dikirim; jalur pengiriman menunggu event perangkat berikutnya untuk polling.
    Ok(0)
  }
}
```

## Antarmuka

### `Vnet`

Satu-satunya pintu masuk siklus hidup jaringan. `on_attach` dan `on_detach` default berhasil; `on_tun_rx` dan `poll_tun_tx` wajib diimplementasikan. Runtime akan mem-polling penerimaan paket dan `poll_tun_tx` secara konkuren; jika penerimaan selesai lebih dulu, future pengiriman dibuang, sehingga jaringan dapat meletakkan paket ke batch lebih awal, tetapi setiap paket yang sudah masuk batch harus bisa dikirim sendiri-sendiri.

### `VnetSpec`

Deklarasikan reserved header, reserved tail, dan panjang paket maksimum yang dibutuhkan jaringan. Nilai default sama dengan `TunCfg`.

### `TunQueue`

Antrean perangkat. `recv_batch` hanya boleh dibatalkan pada fase menunggu paket; `send_batch` tidak menjamin cancellation-safe, hanya dibuang saat perangkat dihapus.

### `TunCtl`

Handle kontrol sinkron. `apply_cmd` mendistribusikan `CtlCmd` ke metode spesifik; `sync_addr_li` dan `sync_route_li` menyediakan rekonsiliasi selisih minimal; `norm_route` mendefinisikan bentuk rute yang disimpan perangkat.

### `CtlSink`

Port submit kontrol asinkron. `submit` mengirim satu perintah dan selesai setelah perangkat menerapkannya; metode lainnya adalah pembungkus cepat untuk operasi `TunCtl` dengan nama sama. Sinkronisasi tabel penuh juga merekonsiliasi seluruh perangkat; saat banyak jaringan berbagi satu perangkat, gunakan tambah/hapus per entri.

### `CtlCache`

Snapshot alamat dan rute bersama backend. `addr_li` / `route_li` mengembalikan daftar read-only yang terurut dan deduplikasi; `replace_addr_li` / `replace_route_li` menimpa dengan tabel penuh kernel; `record_addr` / `forget_addr` memelihara satu prefix berdasarkan identitas alamat, `addr` mengambil bentuk pertama untuk alamat tersebut, `contains_addr` memeriksa apakah bentuk eksak ada; `record_route` / `forget_route` memelihara satu rute berdasarkan prefix tujuan, `record_route_at` / `forget_route_at` untuk Linux memelihara berdasarkan prefix tujuan plus metric; `route_other_metric` mencari baris lama dengan tujuan sama tetapi metric berbeda; `clear_pref_src` mengosongkan sumber unggulan rute terikat setelah alamat dihapus. Pemanggilan sistem dan penanganan errno tidak termasuk dalam tipe ini.

### `CtlCmd`

Enum perintah kontrol: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Antarmuka edit in-place untuk header dan tail paket tunggal. Setiap operasi berhasil atau paket tetap utuh: saat reserved tidak cukup, kembalikan `false` atau `None`, payload tidak akan dipotong.

### `TunBatch`

Kontainer batch terurut: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` digunakan untuk menghapus paket leading yang sudah diterima perangkat.

### `TunCfg`

Konfigurasi perangkat. `validate` memeriksa MTU minimum, jumlah antrean tidak nol, dan legalitas nama antarmuka sebelum membuka; platform tetap mungkin menolak nilai yang diterima tipe ini, dilaporkan oleh backend spesifik.

### `Ipv6Cidr`

Alamat plus panjang prefix. Mendukung `FromStr`: alamat polos diparsing sebagai `/128`, `addr/prefix` diparsing sebagai prefix yang sesuai; prefix melebihi 128 mengembalikan `InvalidCidr`. `is_claimable` menentukan apakah alamat dapat dideklarasikan.

### `Ipv6Route`

Prefix tujuan, sumber unggulan, dan metric. `masked` memask tujuan ke alamat jaringan dan melipat sumber unggulan yang tidak ditentukan menjadi `None`.

### `NetId`

Identitas jaringan virtual, masuk ke `PktMeta` bersama paket, memungkinkan demultiplexer membedakan jaringan tanpa parsing ulang payload.

### `TunError`

Kesalahan kontrak terpadu. Backend memetakan kegagalan sistem operasi ke varian semantik seperti `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; kesalahan yang tidak dapat diklasifikasikan tetap `Io`.

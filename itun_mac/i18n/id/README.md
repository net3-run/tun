# itun_mac

Pengiriman dan penerimaan vektor massal `utun` macOS dengan backend kontrol BSD native.

Menggunakan satu panggilan sistem `recvmsg_x` / `sendmsg_x` dari XNU untuk membawa hingga 64 paket data, dengan dua segmen `iovec` memisahkan header keluarga protokol 4 byte dan payload IPv6; jalur penerimaan tidak memindahkan maupun menolkan payload.

Bidang kontrol menggunakan secara langsung `ioctl` BSD dan pesan routing `PF_ROUTE`, tanpa menjalankan proses `ifconfig` atau `route`.

## Evaluasi kinerja

${ ./bench.md }

## Kemampuan inti

### Pengiriman dan penerimaan massal

Satu socket kontrol `utun` adalah satu antrean, berapa pun jumlah antrean yang dikonfigurasi; saat dibutuhkan multi-core, lapisan atas melakukan fan-out berbasis hash aliran pada antrean tunggal.

`MacTunQueue` mendeteksi simbol privat `recvmsg_x` dan `sendmsg_x` saat dibuka:

- Saat simbol tersedia, satu panggilan memindahkan hingga 64 paket.
- Saat sandbox menyembunyikan simbol, otomatis fallback menjadi `recvmsg` / `sendmsg` per paket.

Slot penerimaan pralokasi paket pool; iovec kedua langsung menunjuk ke payload paket, yang pertama menunjuk ke area scratch keluarga protokol 4 byte. Setelah kernel selesai menulis, hanya menyerahkan panjang aktual—tanpa menyalin maupun menolkan.

Pengiriman setiap slot memulihkan penanda keluarga IPv6, lalu mengirim dengan dua segmen iovec; satu putaran penerimaan akan menimpa slot scratch ini, sehingga setiap pengiriman menuliskan ulang.

Antrean kosong ditangguhkan melalui kqueue tunggu siap `hio`; antrean yang baru saja menerima paket melakukan beberapa kali retry langsung sebelum ditangguhkan. Tanpa runtime `hio` mengembalikan `NotSupported`.

Panjang bingkai yang dapat ditampung slot penerimaan ditentukan oleh blok pool dikurangi reservasi header dan trailer, sehingga `mtu_bound` mungkin lebih kecil dari ukuran blok; bingkai yang melebihi batas tidak akan diterima.

### Bidang kontrol

`MacTunCtl` mengelola aktif/nonaktif antarmuka, MTU, alamat IPv6 dan routing:

- Flag antarmuka dan MTU menggunakan `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Alamat menggunakan `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, saat ditambahkan dengan `IN6_IFF_NODAD`.
- Routing menggunakan `RTM_ADD` / `RTM_DELETE` pada socket `PF_ROUTE`.

Perubahan prefix alamat akan menghapus bentuk lama terlebih dahulu sebelum menambahkan, karena Darwin menerima alias sekunder tetapi mempertahankan mask lama. Penghapusan alamat tidak menulis ulang baris routing kernel, hanya membersihkan sumber preferen yang menguncinya dalam snapshot: kernel akan mempertahankan baris tersebut dan membiarkan sistem memilih alamat sumber lain; menulis ulang justru dapat menghapus routing.

Saat perubahan prefix alamat, routing yang menguncinya akan ditangkap terlebih dahulu, lalu dipasang ulang setelah alamat terpasang kembali:

- Penghapusan gagal: snapshot diubah menjadi bentuk tanpa sumber.
- Penghapusan berhasil tetapi pemasangan ulang dengan sumber gagal: upaya terbaik memasang kembali routing tanpa sumber untuk menghindari lubang hitam tujuan; hanya jika fallback ini pun gagal, baris tersebut dihapus dari snapshot.

Snapshot routing hanya menyimpan satu entri per prefix tujuan, karena socket routing mencocokkan berdasarkan tujuan plus mask. Penambahan yang menemukan `EEXIST` berarti routing yang ada telah memiliki prefix tersebut, tetapi tidak dijamin dipasang oleh handle ini, sehingga tidak dicatat dalam snapshot; penghapusan juga hanya mengirim tujuan yang tercatat dalam snapshot, menghindari penghapusan routing milik host.

## Penggunaan

Nama unit `utun` dialokasikan oleh kernel, jadi buka antrean terlebih dahulu untuk mendapatkan nama, lalu serahkan nama, MTU, dan batas atas yang dapat ditanggung antrean ke bidang kontrol:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Bidang kontrol menerapkan MTU terlebih dahulu dan mengaktifkan antarmuka.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Pengiriman dan penerimaan paket konsisten dengan backend lain:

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

## Izin akses

Pembuatan socket kontrol `utun`, modifikasi flag antarmuka dan MTU, serta penambahan/penghapusan alamat dan routing semuanya memerlukan izin root.

Saat izin tidak cukup, error dipetakan menjadi `TunError::PermissionDenied`. Crate tidak meningkatkan izin secara mandiri; jika perlu dijalankan sebagai layanan sistem atau meningkatkan izin, gunakan fitur `hot` dari `itun` bersama [elev](https://crates.io/crates/elev).

## Antarmuka

### `MacTunQueue::open`

Membuka antrean `utun` sesuai `TunCfg`. Nama kosong atau `utun` membiarkan kernel mengalokasikan unit, `utun<N>` meminta unit tertentu. Konfigurasi tidak valid, geometri penerimaan tidak muat di blok pool, atau kegagalan pengaturan socket akan mengembalikan error; kegagalan penyetelan buffer tidak memengaruhi pembukaan.

### `MacTunQueue::name`

Mengembalikan nama antarmuka yang dialokasikan kernel.

### `MacTunQueue::mtu_bound`

Mengembalikan MTU maksimum yang dapat diterima berdasarkan blok pool dan reservasi saat ini. Bidang kontrol menggunakannya untuk menolak MTU yang akan terpotong saat penerimaan.

### `MacTunCtl::open`

Membuka bidang kontrol, menerapkan MTU, dan mengaktifkan antarmuka. `max_mtu` biasanya diteruskan sebagai `queue.mtu_bound()`; MTU di bawah minimum IPv6 mengembalikan `InvalidMtu`, di atas batas atas mengembalikan `NoSpace`.

### Implementasi `TunCtl` dari `MacTunCtl`

Menyediakan `name`, `if_idx`, `mtu`, `set_mtu`, penambahan/penghapusan dan pembacaan ulang alamat serta routing. Penghapusan alamat dan routing keduanya idempoten; routing dicocokkan berdasarkan tujuan.

## Dependensi

- [itun_trait](https://crates.io/crates/itun_trait): antrean, bidang kontrol, dan tipe alamat.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, parsing IPv6, checksum, dan segmentasi.
- [hio](https://atomgit.com/net3/hio): kqueue tunggu siap yang disediakan oleh fitur `watch`.
- [libc](https://crates.io/crates/libc): socket kontrol Darwin, ioctl, dan pesan routing.

## Rincian evaluasi kinerja

${ ./bench/detail.md }

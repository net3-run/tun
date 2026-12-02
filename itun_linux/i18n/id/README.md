# itun_linux

Backend TUN multi-antrean native Linux dengan akselerasi offload.

Ikat deskriptor antrean independen ke setiap inti melalui `IFF_MULTI_QUEUE`, baca/tulis header offload virtio secara in-place di area cadangan header paket melalui `IFF_VNET_HDR`, dan kelola alamat serta rute IPv6 melalui `AF_NETLINK` native.

Cocok untuk membangun jaringan overlay atau program penerusan di Linux yang membutuhkan antrean eksklusif per inti, offload GSO/GRO, dan overhead panggilan sistem yang rendah.

## Evaluasi Performa

${ ./bench.md }

## Kemampuan Inti

### Perangkat dan Antrean

`LinuxTun::open` membuat satu antarmuka TUN, mengembalikan handle kontrol dan antrean yang dibuka sesuai jumlah konfigurasi. Antrean pertama bertanggung jawab membuat antarmuka dan nama dialokasikan oleh kernel, antrean lainnya dilampirkan ke antarmuka yang sama; batas maksimum jumlah antrean adalah 256.

Saat `vnet_hdr` diaktifkan, setiap antrean membaca/menulis `virtio_net_hdr` 10 byte di area cadangan header paket, cadangan header harus minimal 10 byte.

Kemampuan offload dinegosiasikan saat perangkat dibuka:

- Meminta `TUN_F_CSUM`, `TUN_F_TSO6`, dan `TUN_F_USO6`.
- Saat kernel lama menolak `TUN_F_USO6`, fallback ke offload TCP saja, perangkat tetap dapat dibuka normal; `LinuxTunCtl::udp_gso` melaporkan apakah offload segmentasi UDP tersedia.
- Saat `vnet_hdr` dimatikan, nolkan mask offload tingkat perangkat untuk menghindari antarmuka persisten mewarisi konfigurasi proses sebelumnya.

Saat membuka, gunakan `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` untuk menekan batas agregasi perangkat ke "blok pool − cadangan header − cadangan ekor", menghindari agregasi mendekati 64 KiB yang tidak memiliki wadah setelah dibaca. Jika kernel lama tidak menerima atribut tersebut, lewati, hanya kehilangan satu agregasi yang sangat dekat dengan batas atas, tidak memengaruhi pembukaan.

### Penerimaan Paket

Deskriptor antrean dibuka dengan `O_NONBLOCK`. Setiap penerimaan paket mencoba satu pembacaan non-blocking; antrean kosong menyerahkan deskriptor ke `wait_raw_fd` milik `hio`, baca lagi setelah siap, tanpa polling sia-sia.

Saat `vnet_hdr` diaktifkan, gunakan `readv` dua segmen: segmen pertama membaca langsung ke area cadangan header paket, segmen kedua menyambung ke buffer luapan 64 KiB yang dapat digunakan ulang. Paket super GSO yang melebihi iovec pertama hanya disalin sekali ke blok pool yang dapat menampungnya, lalu dikirimkan normal.

Setelah paket diterima:

- Dekode header virtio, lepaskan frame 10 byte; frame yang tidak dapat diurai langsung dibuang.
- Paket dengan deskriptor GSO dipecah menjadi segmen normal sesuai geometri antrean, jika pemecahan gagal, kembalikan segmen yang telah ditambahkan.
- Paket dengan `needs_csum` dilengkapi checksum-nya secara in-place dan tandanya dihapus.
- Lakukan penyaringan link-local/multicast berdasarkan alamat tujuan, lalu hitung hash aliran.

Antrean yang baru saja menerima paket melakukan beberapa percobaan ulang segera tambahan, lalu menangguhkan dan menunggu, untuk mengurangi satu kali perjalanan bolak-balik penjadwalan per batch; antrean yang menganggur menangguhkan setelah pembacaan kosong pertama.

Tanpa runtime `hio`, antrean mengembalikan `NotSupported`, tidak akan panic.

### Pengiriman Paket

Saat `vnet_hdr` tidak diaktifkan, gunakan dulu `wire_ready` untuk menulis ulang paket GSO dan paket yang menunggu pelengkapan checksum menjadi paket biasa yang dapat langsung dikirim.

Saat `vnet_hdr` diaktifkan:

- Pertama singkirkan deskriptor buruk yang akan ditolak kernel, hindari satu paket membuat seluruh putaran tulis gagal.
- Saat ada setidaknya dua paket dalam satu batch, lakukan penggabungan aliran yang sama, segmen kecil digabungkan menjadi paket super, disegmentasi oleh kernel dalam satu kali.
- Penggabungan UDP hanya diaktifkan setelah `TUN_F_USO6` berhasil dinegosiasikan.
- Setiap paket menggunakan header scratch 10 byte yang persisten untuk `writev`, tanpa memodifikasi paket asli.

Saat pengiriman menemui `EAGAIN`, tangguhkan dan tunggu siap tulis. Penulisan pendek menunjukkan sebagian byte sudah terkirim, paket tersebut dibuang bersama kesalahan, tidak akan dicoba ulang.

### Bidang Kontrol

`LinuxTunCtl` menambah/menghapus alamat IPv6 dan rute statis melalui `AF_NETLINK` native, tanpa memanggil `ip` atau `ifconfig`.

- Saat menyuntikkan alamat, aktifkan `IFA_F_NODAD`, lewati penundaan deteksi alamat duplikat.
- Snapshot alamat dan rute disegarkan saat membuka, mengaktifkan/menonaktifkan antarmuka, dan konflik prefiks; penambahan biasa dicatat sesuai konfirmasi kernel, snapshot rute dibaca ulang setelah menghapus alamat, karena kernel sekaligus melepas sumber preferensi yang tertambat pada rute.
- Satu alamat hanya mempertahankan satu prefiks; prefiks lain dari alamat yang sama akan dihapus lalu ditambahkan, penghapusan akan membersihkan sumber preferensi yang tertambat pada rute.
- Metric `0` dinormalisasi menjadi prioritas default kernel `1024`.
- Hanya menghapus rute yang tercatat dalam snapshot; rute dengan tujuan sama yang dibuat oleh sistem atau proses lain tidak akan terhapus secara keliru.
- Saat offload dimatikan, nolkan mask perangkat.

## Penggunaan

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Alamat dan rute baru berlaku setelah antarmuka dalam status up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kernel tidak menegosiasikan offload segmentasi UDP, sisi pengirim tidak akan menggabungkan datagram UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Setiap antrean harus diikat ke intinya sendiri; di sini hanya mendemonstrasikan pemanggilan penerimaan paket untuk satu antrean.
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

Bidang kontrol menambah/menghapus alamat dan rute:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Sumber preferensi harus berupa alamat yang telah dideklarasikan pada antarmuka ini.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Hak Akses

Membuka `/dev/net/tun`, `TUNSETIFF`, mengubah MTU dan flag antarmuka, menambah/menghapus alamat dan rute melalui netlink semuanya memerlukan `CAP_NET_ADMIN`, biasanya dijalankan sebagai root.

Saat hak akses tidak mencukupi, kesalahan sistem operasi dipetakan ke `TunError::PermissionDenied`. Crate tidak menaikkan hak akses sendiri; saat memerlukan eskalasi hak akses atau untuk dijalankan sebagai layanan, dapat menggunakan [elev](https://crates.io/crates/elev) dengan fitur `hot` dari `itun`.

## Antarmuka

### `LinuxTun::open`

Membuat perangkat dan mengembalikan `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Kesalahan dikembalikan saat konfigurasi tidak valid, jumlah antrean melebihi 256, cadangan header tidak dapat menampung header virtio, geometri melebihi blok pool, atau panggilan sistem operasi gagal.

### `LinuxTunQueue`

Mengimplementasikan `TunQueue<Batch = PktBatch>`, menyediakan `queue_idx`, `recv_batch`, `send_batch`. Setiap antrean harus diikat ke inti terpisah.

### `LinuxTunCtl::set_up`

Gunakan `SIOCGIFFLAGS` / `SIOCSIFFLAGS` hanya untuk mengubah `IFF_UP`, pertahankan flag lain, dan segarkan snapshot alamat dan rute.

### `LinuxTunCtl::udp_gso`

Melaporkan apakah perangkat menerima `TUN_F_USO6`. Sisi pengirim hanya menggabungkan segmen UDP jika benar.

### Implementasi `TunCtl` dari `LinuxTunCtl`

Menyediakan `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU tidak boleh lebih tinggi dari nilai saat pembukaan; penghapusan alamat dan rute dicocokkan berdasarkan identitas perangkat, yang sudah tidak ada dianggap berhasil.

## Dependensi

- [itun_trait](https://crates.io/crates/itun_trait)：tipe antrean, bidang kontrol, dan alamat.
- [itun_pkt](https://crates.io/crates/itun_pkt)：pool, penguraian IPv6, checksum, dan GRO/GSO.
- [hio](https://atomgit.com/net3/hio)：penantian kesiapan deskriptor file yang disediakan fitur `watch`.
- [libc](https://crates.io/crates/libc)：ioctl TUN dan panggilan sistem netlink.

## Rincian Evaluasi Performa

${ ./bench/detail.md }

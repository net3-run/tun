# itun

Perpustakaan façade NIC virtual IPv6 lintas platform berdasarkan [hio](https://atomgit.com/net3/hio).

Menyembunyikan perbedaan antarmuka kernel Linux, macOS, dan Windows dari kode bisnis, menyediakan loop TX/RX yang terikat ke core, pool paket single-core, pengendalian alamat dan routing saat runtime, serta kemampuan satu NIC virtual untuk menampung beberapa jaringan virtual.

Implementasi protokol jaringan, tunnel, dan transportasi cukup bergantung pada crate ini, tanpa perlu memilih backend platform secara langsung.

## Evaluasi Performa

${ ./bench.md }

## Struktur Modul

- [itun_trait](https://crates.io/crates/itun_trait): pengendalian perangkat IPv6, perubahan alamat/routing dinamis, kontrak asinkron `TunQueue` dan `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` zero-copy single-core (dengan cadangan header 128 byte dan cadangan trailer 32 byte secara default), parsing & filter IPv6, checksum RFC 1071, serta mesin GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): antrean independen per core via `IFF_MULTI_QUEUE`, offload GSO/GRO TCP/UDP melalui `IFF_VNET_HDR`, pengendalian `AF_NETLINK` dan `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` dengan `recvmsg_x` / `sendmsg_x` untuk TX/RX vektor batch serta `ioctl` / `PF_ROUTE` BSD.
- [itun_win](https://crates.io/crates/itun_win): cincin memori bersama Wintun yang terhubung ke IOCP untuk menunggu paket, konfigurasi IP Helper `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): NIC simulasi deterministik bidirectional tanpa privilege.
- [itun_mux](https://crates.io/crates/itun_mux): tabel validasi tumpang-tindih prefiks, delta kontrol minimal, dan penerus single-core berdasar cache aliran (aktif secara default dengan fitur `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): elevasi privilege lintas platform dan layanan sistem, supervisi hot-upgrade library dinamis dan file eksekutable serta reclamation asinkron versi lama (aktif dengan fitur `hot`).

Backend platform dipilih melalui alias waktu kompilasi `PlatCtl`, `PlatQueue`, dan `open_plat`; jalur paket maupun jalur kontrol tidak menggunakan dispatch `dyn`.

## Hubungan dengan hio

Runtime, saluran, dan penanganan sinyal sudah terpadu ke [hio](https://atomgit.com/net3/hio); alokasi blok paket terpadu ke [hio_buf](https://crates.io/crates/hio_buf).

Crate ini mengaktifkan fitur `chan` dan `signal` dari hio:

- `CtlHandle` menggunakan saluran MPMC tanpa lock dari `hio::chan` dan unit respons sekali, untuk mengirim perintah kontrol dari core apa pun ke core perangkat.
- `stop::ctrl_c` menggunakan observasi shutdown sekali dari `hio::signal`, berbagi latch yang sama dengan backend sinyal proses.

Masing-masing backend platform mengaktifkan fitur `watch`, menggunakan `hio::watch::wait_raw_fd` untuk menunggu deskriptor TUN, socket kontrol, atau event Wintun siap, tanpa busy polling.

Kode bisnis cukup bergantung pada `itun` saja, tanpa perlu memilih atau mengonfigurasi driver platform hio secara langsung.

## Cara Menjalankan

`run_pinned` menerima `&TunCfg` dan closure "membuat jaringan virtual berdasarkan indeks"; `serve_local` menerima antrean yang sudah dibuka, control plane, pool paket, dan satu jaringan virtual.

### `serve_local`

Thread saat ini mendominasi satu antrean; TX dan RX berinterleaved dalam satu siklus, cocok untuk forwarding single-core, pengujian, atau skenario di mana pemanggil mengelola sendiri thread-nya.

Saluran kontrol didorong secara konkuren di core yang sama, sehingga perintah kontrol yang dikirim lokal maupun lintas core dapat membangunkan core kontrol tanpa bergantung pada polling berkala.

### `run_pinned`

Beroperasi dengan core pinning berdasarkan `queue_cnt`. Jaringan virtual per core dibuat oleh closure berdasarkan indeks; closure dipanggil dua kali: sebelum membuka perangkat hanya membaca `Vnet::spec` untuk menolak geometri yang tidak muat, lalu membuat instance yang benar-benar berjalan di core tersebut. Konstruktor tidak boleh memegang sumber daya eksklusif, karena instance probe akan langsung dibuang.

Korespondensi jumlah antrean dengan jumlah core:

- Ketika jumlah antrean yang dikembalikan backend sama dengan jumlah core, setiap core memiliki satu antrean eksklusif dan langsung menggerakkan perangkat.
- Ketika backend hanya mengekspos satu antrean (`utun`, Wintun), core 0 memegang perangkat dan mem-fan-out paket ke core lainnya berdasarkan hash aliran.
- Jika jumlah antrean bukan jumlah core dan bukan 1 (0, atau lebih dari satu tapi tidak sama dengan jumlah core), hal ini dianggap tidak didukung backend dan langsung menghasilkan error, bukan memaksa memecah antrean sisa ke beberapa core.

Kunci routing fan-out adalah hash 5-tupel searah; dua arah koneksi yang sama akan mendarat di core berbeda, sehingga state per aliran harus dipisahkan per arah.

Ketika saluran jalur fan-out penuh, diperlakukan sebagai paket hilang di NIC tanpa memblokir core kontrol. Respons upstream per batch maksimal mengonsumsikan sekitar `64 - 64/(jumlah core+1)`, menyisakan ruang untuk keluaran core itu sendiri.

Keluaran untuk direct, owner fan-out, dan core kerja semuanya dipolling konkuren dengan penerimaan paket/downlink: `poll_tun_tx` yang `Pending` lama tetap bisa menerima paket dan merespons shutdown; harus dapat dibatalkan. Setelah mengembalikan `Ok(0)`, polling ulang baru terjadi saat penerimaan paket, respons, atau event downlink berikutnya.

### Validasi Geometri

Geometri buffer penerimaan ditentukan oleh `TunCfg`; `Vnet::spec` hanya boleh meminta lebih sedikit. Ketika cadangan header, cadangan trailer, atau MTU melebihi nilai konfigurasi, `run_pinned` menolak jaringan tersebut sebelum membuka perangkat, tidak akan memberikan blok yang lebih sempit dari yang dijanjikan.

`serve_local` tidak memiliki akses ke `TunCfg`; perbandingan ini menjadi tanggung jawab pemanggil.

### Shutdown dan Error

Jika core mana pun berakhir (error atau stop), broadcast stop dikirim ke core lainnya; perilaku direct dan fan-out konsisten.

Setelah semua selesai, error yang dikembalikan berasal dari core gagal dengan indeks terkecil, bukan yang paling dulu secara waktu; `Closed` hanya sebagai fallback, jika ada error nyata maka error itulah yang dikembalikan.

`run_pinned` sendiri tidak memiliki parameter stop; sumber stop tidak pernah selesai, sehingga hanya bisa berakhir dengan error. Untuk shutdown yang bersih gunakan `run_pinned_with_stop`; setelah selesai, setiap core menjalankan `on_detach` normal dan mengembalikan `Ok(())`.

## Shutdown Anggun

`run_pinned_with_stop` menerima sebuah factory stop. Factory dipanggil sekali per core, tetapi begitu **salah satu** future selesai, runner akan broadcast event stop ke core lainnya; izin tersimpan `Notify::notify_one` cukup untuk menutupi window "belum dipoll", sedangkan `notify_waiters` akan kehilangan event jika tidak ada yang menunggu.

`itun::stop::ctrl_c` selesai pada Ctrl+C pertama; di Unix juga merespons `SIGTERM`. Harus di-poll pertama kali dalam runtime hio untuk mengaktifkannya; backend yang tidak bisa mengaktifkan sinyal akan menggantung future secara permanen sehingga perangkat tetap berjalan, bukan menjadikan hilangnya fasilitas sinyal sebagai shutdown diam-diam.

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
  // Factory dipanggil sekali per core; jika salah satu future selesai, semua core akan dihentikan.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Control plane hanya ada di core yang memegang handle kontrol. Core tersebut terus memproses perintah sampai `on_detach` core lainnya selesai; penutupan port memiliki batas 5 detik, sehingga setiap core dapat membersihkan alamat dan routing saat detach. Namun, pengembalian pemanggilan tetap bergantung pada apakah future masing-masing core selesai; jika jaringan sendiri tidak pernah mengembalikan, tidak akan dibatalkan secara paksa.

`serve_local` juga menerima future `stop`. Contoh shutdown simulasi lokal lengkap tersedia di `examples/ctrl_c.rs`.

Jika perlu polling di loop render tanpa menunggu future, gunakan latch `CtrlC` dari [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Mengaktifkan Ctrl+C dan SIGTERM Unix di dalam runtime hio.
  if !sig.watch_shutdown() {
    // Thread saat ini tidak dalam runtime hio, sinyal belum diaktifkan.
    return;
  }
  loop {
    // Merender satu frame; setiap frame hanya melakukan satu pembacaan atomik, tidak membuat future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` dan `hio_ctrl_c` berbagi backend sinyal yang sama. Selama `watch` / `watch_shutdown` tidak dipanggil, memegang latch saja tidak menginstal handler proses dan tidak menimbulkan efek samping global.

## Kontrol Dinamis

Setiap entry point menyerahkan `CtlHandle` yang dapat diklon ke jaringan virtual. Tugas downstream dapat menambah/menghapus alamat dan routing IPv6 virtual selama perangkat berjalan, atau menyesuaikan MTU.

Handle mengirim satu perintah dan menunggu core kontrol menerapkannya: tanpa lock sepanjang proses, perintah itu sendiri dipindahkan bukan disalin, antrean hanya dialokasikan saat perlu diperluas.

- Handle yang dibuat untuk eksekusi yang sudah berakhir langsung mengembalikan `Closed`.
- Handle yang dibuat saat belum ada runner yang memegang layanan kontrol akan menunggu eksekusi berikutnya, karena itulah saat core kontrol ada dan memproses perintah.
- Layanan kontrol menutup generasi saat eksekusi berakhir dan membuka generasi baru yang kosong, sehingga submit yang terlambat dalam race juga mendapatkan `Closed`, bukan tanpa respons selamanya.

## Demonstrasi Penggunaan

### Jaringan Virtual Kustom dan Kontrol Dinamis

Implementasikan `Vnet` untuk memproses paket IPv6 dari kernel, dan melalui `CtlSink` menambah/menghapus alamat, routing, atau menyesuaikan MTU saat runtime:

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
    // Menulis alamat IPv6 virtual awal saat attach.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Menambahkan marker enkapsulasi di trailer cadangan secara in-place, tanpa memindahkan data payload.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Saat paket pertama, menambahkan alamat, routing, dan menyesuaikan MTU sekali; batch berikutnya tidak mengulang syscall.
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

Contoh runnable lengkap tersedia di `examples/echo_mock.rs`.

### Eksekusi Lokal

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

`MockTunPair` berada di `itun::mock`, tidak di-re-export dari root crate; `CtlServer`, `serve_local`, dan `run_pinned_with_stop` dapat diimpor langsung dari root `itun`.

### Pembagian Trafik untuk Banyak Jaringan Virtual Berbagi Satu NIC

Modul `mux` (aktif secara default) menggunakan `ClaimTable` untuk memvalidasi tumpang-tindih prefiks dan mendistribusikan delta kontrol minimal, melalui `MuxRouter` untuk mendistribusikan berdasarkan cache aliran ke jaringan virtual yang sesuai:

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
  // Parameter ketiga adalah MTU perangkat itu sendiri: digunakan untuk memulihkan saat jaringan terakhir yang menyatakan MTU pergi.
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

Contoh lengkap tersedia di `examples/mux_demo.rs`.

## Antarmuka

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

Menggerakkan satu antrean dan satu jaringan virtual di core saat ini. Pertama memvalidasi bahwa `Vnet::spec` dapat ditampung blok pool, lalu attach jaringan, interleaving TX/RX, dan menjalankan `on_detach` setelah stop atau error. Kegagalan loop diprioritaskan pelaporannya, jika tidak maka kegagalan detach yang dilaporkan.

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

Beroperasi dengan core pinning berdasarkan `queue_cnt`, satu jaringan virtual per core. `Placement` memilih CPU, secara default memprioritaskan core performa fisik. Tanpa sumber stop, hanya bisa mengembalikan saat error perangkat atau saat core kerja fan-out berakhir.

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

Sama dengan `run_pinned`, tetapi setiap core mendapatkan satu future stop; jika salah satu selesai, broadcast stop dilakukan dan berakhir dengan `Ok(())`. Jumlah core, topologi, dan geometri divalidasi sebelum membuka perangkat.

### `CtlServer::new`

Membungkus handle kontrol perangkat sinkron yang sudah dibuka. Setiap core perangkat hanya boleh memiliki satu instance layanan.

### `CtlServer::handle`

Membuat `CtlHandle` yang menunjuk ke generasi kontrol saat ini. Setelah eksekusi berakhir, handle ini mengembalikan `Closed` saat submit perintah; handle yang dibuat sebelum eksekusi dimulai akan menunggu eksekusi berikutnya.

### `CtlServer::ctl`

Meminjam handle perangkat sinkron yang dipegang layanan, dapat digunakan untuk konfigurasi sebelum eksekusi atau membaca kembali setelah eksekusi.

### `CtlHandle`

Mengimplementasikan `CtlSink`, `'static + Send + Sync + Clone`. `submit` menempatkan `CtlCmd` ke antrean tanpa lock dan selesai setelah diterapkan di core kontrol; metode shortcut untuk alamat, routing, dan MTU disediakan oleh `CtlSink`.

### `stop::ctrl_c`

Menunggu Ctrl+C pertama; di Unix juga menunggu `SIGTERM`. Digunakan sebagai factory untuk `run_pinned_with_stop` atau future stop untuk `serve_local`. Tanpa backend sinyal yang tersedia, akan menggantung permanen.

### `open_plat`

Membuka perangkat berdasarkan platform target dan mengembalikan `(PlatCtl, Vec<PlatQueue>)`. Linux akan meng-up antarmuka; macOS membuka antrean terlebih dahulu lalu membangun control plane dari namanya; Windows membuka atau membuat adapter dan sesi Wintun.

### `PlatCtl` / `PlatQueue`

Tipe handle kontrol dan antrean platform yang dipilih pada waktu kompilasi: Linux adalah `LinuxTunCtl` / `LinuxTunQueue`, macOS adalah `MacTunCtl` / `MacTunQueue`, Windows adalah `WinTunCtl` / `WinTunQueue`. Keduanya masing-masing mengimplementasikan `TunCtl` dan `TunQueue<Batch = PktBatch>`.

### `Error`

Error lapisan façade: `Tun(TunError)` meneruskan kegagalan kontrak, `Io(std::io::Error)` meneruskan kegagalan sistem operasi pada runtime atau perangkat.

### `Result`

`Result<T>` adalah alias untuk `std::result::Result<T, Error>`, digunakan oleh `serve_local`, `run_pinned`, dan `run_pinned_with_stop`.

## Fitur Opsional

- `mux` (default): me-re-export `itun_mux` sebagai `itun::mux`, memungkinkan satu NIC menampung banyak jaringan virtual.
- `mock`: me-re-export `itun_mock` sebagai `itun::mock`, menyediakan perangkat test tanpa privilege. `MockTunPair` hanya dapat diimpor dari sini.
- `hot`: me-re-export `elev` apa adanya; `hotup` di-re-export sebagai `itun::hot`, dan `hotup::abi` di-re-export sebagai `itun::abi`, untuk elevasi privilege, layanan sistem, hot-upgrade library dinamis dan file eksekutable.
- `full`: mengaktifkan `mux`, `hot`, dan `mock` secara bersamaan.

## Detail Evaluasi Performa

${ ./bench/detail.md }

# itun

Perpustakaan fasad kad rangkaian maya IPv6 rentas platform yang berasaskan [hio](https://atomgit.com/net3/hio).

Menyembunyikan perbezaan antaramuka kernel Linux, macOS, dan Windows daripada kod perniagaan; menyediakan gelung penghantaran/penerimaan terikat teras, kolam pakej teras tunggal, kawalan alamat dan laluan masa pelaksanaan, serta keupayaan satu kad rangkaian maya memuatkan beberapa rangkaian maya.

Pelaksanaan yang merangkumi protokol rangkaian, terowong, dan penghantaran hanya perlu bergantung pada crate ini, tanpa perlu memilih backend platform secara langsung.

## Penilaian Prestasi

${ ./bench.md }

## Struktur Modul

- [itun_trait](https://crates.io/crates/itun_trait): kawalan peranti IPv6, perubahan alamat/laluan dinamik, kontrak tidak segerak `TunQueue` dan `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` teras tunggal tulen sifar (reservasi kepala 128 bait dan reservasi ekor 32 bait secara lalai), penapisan/pengesanan IPv6, jumlah semak RFC 1071, dan enjin GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` gari bebas antara teras, offload GSO/GRO TCP/UDP `IFF_VNET_HDR`, kawalan `AF_NETLINK` dan `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` dengan penghantaran/penerimaan vektor batch `recvmsg_x` / `sendmsg_x` dan `ioctl` / `PF_ROUTE` BSD.
- [itun_win](https://crates.io/crates/itun_win): Gelung memori bersama Wintun dihubungkan ke IOCP untuk menunggu pakej, konfigurasi IP Helper `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Kad rangkaian maya dua hala deterministik tanpa keistimewaan.
- [itun_mux](https://crates.io/crates/itun_mux): Jadual pengesahan pertindihan awalan, inkremen kawalan minimum, dan pembahagi simpanan aliran teras tunggal (didayakan secara lalai bersama ciri `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Peningkatan keistimewaan rentas platform dan perkhidmatan sistem, penyeliaan pengemaskinian panas perpustakaan dinamik dan fail boleh laksana serta pembuangan versi lama secara tidak segerak (didayakan bersama ciri `hot`).

Backend platform dipilih melalui nama ali masa kompilasi `PlatCtl`, `PlatQueue`, `open_plat`; laluan pakej dan laluan kawalan kedua-duanya tiada pengedaran `dyn`.

## Hubungan dengan hio

Masa pelaksanaan, saluran, dan pemprosesan isyarat telah disatukan ke dalam [hio](https://atomgit.com/net3/hio); pengagihan blok pakej disatukan ke dalam [hio_buf](https://crates.io/crates/hio_buf).

Crate ini membuka ciri `chan` dan `signal` hio:

- `CtlHandle` menggunakan saluran MPMC bebas kunci `hio::chan` dan unit balasan sekali guna untuk menghantar arahan kawalan dari mana-mana teras ke teras peranti.
- `stop::ctrl_c` menggunakan pemerhatian penghentian sekali guna `hio::signal`, berkongsi latch yang sama dengan backend isyarat proses.

Setiap backend platform membuka ciri `watch` masing-masing, menggunakan `hio::watch::wait_raw_fd` untuk menunggu penderaan TUN, soket kawalan, atau peristiwa Wintun sedia, tanpa putaran kosong.

Kod perniagaan hanya bergantung pada `itun`, tiada perlu memilih atau mengkonfigurasi pemacu platform hio secara langsung.

## Cara Menjalankan

`run_pinned` menerima `&TunCfg` dan closure yang "membina rangkaian maya mengikut indeks"; `serve_local` menerima gari, satah kawalan, kolam pakej, dan rangkaian maya yang sudah dibuka.

### `serve_local`

Hala aliran semasa memiliki satu gari secara eksklusif; penghantaran dan penerimaan dipintal dalam pusingan yang sama, sesuai untuk penyampaian teras tunggal, ujian, atau senario di mana pemanggil menguruskan hala aliran sendiri.

Saluran kawalan didorong secara serentak pada teras yang sama, maka arahan kawalan yang dihantar secara lokal atau antara teras boleh membangunkan teras kawalan tanpa bergantung pada pengunduran berjadual.

### `run_pinned`

Dijalankan diikat teras mengikut `queue_cnt`. Rangkaian maya setiap teras dibina oleh closure mengikut indeks; closure dipanggil dua kali: sebelum membuka peranti, hanya `Vnet::spec` dibaca untuk menolak geometri yang tidak muat, kemudian contoh sebenar yang berjalan dicipta pada teras tersebut. Pembina fungsi tidak boleh mengambil sumber eksklusif kerana contoh peninjauan akan terus dibuang.

Pemetaan bilangan gari dengan bilangan teras:

- Apabila bilangan gari yang dikembalikan oleh backend sama dengan bilangan teras, setiap teras memiliki satu gari secara eksklusif dan mengendalikan peranti secara langsung.
- Apabila backend hanya mendedahkan satu gari (`utun`, Wintun), teras 0 memegang peranti dan menyebar pakej ke teras yang lain mengikut hash aliran.
- Apabila bilangan gari bukan bilangan teras dan bukan 1 (0, atau lebih daripada satu tetapi tidak sama dengan bilangan teras), ia dianggap tidak disokong oleh backend dan ralat dilaporkan terus, bukannya membahagikan gari baki ke beberapa teras secara paksa.

Kunci laluan penyebaran ialah hash lima-tupel unidirectional; kedua-dua arah sambungan yang sama akan jatuh ke teras berbeza, maka keadaan setiap aliran mesti dipisahkan mengikut arah.

Apabila saluran laluan penyebaran penuh, pakej dibuang mengikut dasar buang kad rangkaian, tanpa menyekat teras kawalan. Balasan uplink setiap batch menduduki lebih kurang `64 - 64/(bilangan_teras+1)`, melegakan ruang bagi laluan keluar teras sendiri.

Laluan keluar sambungan langsung, pemilik penyebaran, dan teras pekerja semua diundurkan secara serentak dengan penerimaan/laluan turun: apabila `poll_tun_tx` kekal `Pending` dalam masa lama, pakej masih boleh diterima dan penghentian masih dirujuk; ia mesti boleh dibatalkan. Selepas mengembalikan `Ok(0)`, tunggu peristiwa penerimaan, balasan, atau laluan turun seterusnya sebelum undur semula.

### Pengesahan Geometri

Geometri sandaran penerima ditentukan oleh `TunCfg`; `Vnet::spec` hanya boleh meminta lebih sedikit. Apabila reservasi kepala, reservasi ekor, atau MTU melebihi nilai yang dikonfigurasi, `run_pinned` menolak rangkaian tersebut sebelum membuka peranti, dan tidak akan memberikan blok yang lebih sempit daripada yang dijanjikan.

`serve_local` tidak dapat mengakses `TunCfg`; perbandingan ini adalah tanggungjawab pemanggil.

### Penghentian dan Ralat

Penamatan mana-mana teras (ralat atau stop) akan menyiarkan penghentian ke teras yang lain; tingkah laku sambungan langsung dan penyebaran adalah konsisten.

Selepas semua selesai, ralat teras gagal dengan indeks terkecil dikembalikan, bukan yang paling awal dari segi masa; `Closed` hanya sebagai cadangan akhir, dan ralat sebenar dikembalikan apabila wujud.

`run_pinned` sendiri tidak mempunyai parameter penghentian; sumber stop tidak akan pernah selesai, maka ia hanya boleh berakhir dengan ralat. Gunakan `run_pinned_with_stop` apabila penghentian bersih diperlukan; selepas berakhir, setiap teras melalui `on_detach` biasa dan mengembalikan `Ok(())`.

## Penghentian Lembut

`run_pinned_with_stop` menerima sebuah kilang penghentian. Kilang dipanggil sekali untuk setiap teras, tetapi sebaik sahaja **mana-mana** future selesai, pengendali akan menyiarkan peristiwa penghentian ke teras yang lain; kebenaran tersimpan `Notify::notify_one` mencukupi untuk merangkumi tetingkap "belum diundurkan", manakala `notify_waiters` akan kehilangan peristiwa apabila tiada penunggu.

`itun::stop::ctrl_c` selesai pada Ctrl+C pertama; pada Unix, ia juga merespon `SIGTERM`. Ia mesti dikukuhkan pada unduran pertama dalam masa pelaksanaan hio; backend yang tidak dapat mengukuhkan isyarat akan meninggalkan future tersangkut secara kekal, dengan itu mengekalkan peranti berjalan, bukannya menukar ketiadaan fasiliti isyarat menjadi penghentian senyap.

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
  // Kilang dipanggil sekali untuk setiap teras; mana-mana future yang selesai akan menghentikan semua teras.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Satah kawalan hanya wujud pada teras yang memegang pemegang kawalan. Teras tersebut akan terus memproses arahan sehingga `on_detach` teras yang lain selesai; menunggu penutupan port had 5 saat, maka setiap teras boleh membersihkan alamat dan laluan dalam detach. Walau bagaimanapun, pemulangan panggilan masih bergantung pada sama ada future setiap teras selesai; jika rangkaian sendiri tidak pernah kembali, ia tidak akan dibatalkan secara paksa.

`serve_local` juga menerima future `stop`. Lihat `examples/ctrl_c.rs` untuk contoh penghentian simulasi setempat yang lengkap.

Apabila perlu mengundurkan dalam gelung render tanpa menunggu future, gunakan latch `CtrlC` daripada [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Kukuhkan Ctrl+C dan Unix SIGTERM dalam masa pelaksanaan hio.
  if !sig.watch_shutdown() {
    // Hala aliran semasa tidak berada dalam masa pelaksanaan hio, isyarat belum dikukuhkan.
    return;
  }
  loop {
    // Render satu bingkai; hanya satu pembacaan atomik setiap bingkai, tiada future dicipta.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` dan `hio_ctrl_c` berkongsi backend isyarat yang sama. Selama `watch` / `watch_shutdown` tidak dipanggil, memegang latch itu sendiri tidak memasang pengendali proses, dan juga tidak menghasilkan kesan sampingan global.

## Kawalan Dinamik

Setiap titik masuk menyerahkan `CtlHandle` boleh klon kepada rangkaian maya. Tugas hiliran boleh menambah/menghapus alamat dan laluan IPv6 maya, atau menyesuaikan MTU, semasa peranti berjalan.

Pemegang menyerahkan satu arahan dan menunggu teras kawalan melaksanakannya: bebas kunci sepenuhnya, arahan itu sendiri dipindahkan bukannya disalin, dan gari hanya diagihkan apabila membesar.

- Pemegang yang dicipta untuk eksekusi yang sudah berakhir akan segera mengembalikan `Closed`.
- Pemegang yang dicipta ketika tiada pengendali yang memegang perkhidmatan kawalan lagi akan menunggu eksekusi seterusnya, kerana itulah saat teras kawalan wujud dan memproses arahan.
- Perkhidmatan kawalan menutup generasi semasa dan membuka generasi baru kosong apabila eksekusi berakhir, maka penghantaran lewat dalam perlumbangan juga mendapat `Closed`, bukan tiada respon selama-lamanya.

## Demonstrasi Penggunaan

### Rangkaian Maya Tersuai dan Kawalan Dinamik

Laksanakan `Vnet` untuk memproses pakej IPv6 daripada kernel, dan gunakan `CtlSink` untuk menambah/menghapus alamat, laluan, atau menyesuaikan MTU pada masa pelaksanaan:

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
    // Tulis alamat IPv6 maya awal semasa pemasangan.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Tambah penanda enkapsulasi di ekor tersimpan secara dalam tempat, tanpa perlu memindahkan data muatan.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Pada pakej pertama, tambah alamat, laluan, dan sesuaikan MTU sekali gus; batch seterusnya tidak mengulangi panggil sistem.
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

Lihat `examples/echo_mock.rs` untuk contoh lengkap yang boleh dilaksanakan.

### Pelaksanaan Setempat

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

`MockTunPair` berada di `itun::mock`, tidak dieksport semula pada punca crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` diimport terus dari punca `itun`.

### Pembahagian Berbilang Rangkaian Maya Berkongsi Satu Kad Rangkaian

Modul `mux` yang didayakan secara lalai menggunakan `ClaimTable` untuk mengesahkan pertindihan awalan dan mengedarkan inkremen kawalan minimum, merutekan melalui `MuxRouter` mengikut simpanan aliran ke rangkaian maya yang sepadan:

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
  // Parameter ketiga ialah MTU peranti itu sendiri: digunakan untuk memulihkan apabila rangkaian terakhir yang mengisytiharkan MTU keluar.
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

Lihat `examples/mux_demo.rs` untuk contoh lengkap.

## Antara Muka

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

Mengendurkan satu gari dan satu rangkaian maya pada teras semasa. Mula-mula sahkan bahawa `Vnet::spec` boleh dibawa oleh blok kolam, kemudian pasangkan rangkaian, pintal penghantaran/penerimaan, dan laksanakan `on_detach` selepas berhenti atau ralat. Kegagalan gelung dilaporkan terlebih dahulu; jika tidak, kegagalan nyahpasang dilaporkan.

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

Dijalankan diikat teras mengikut `queue_cnt`, satu rangkaian maya setiap teras. `Placement` memilih CPU, secara lalai mendahulukan teras prestasi fizikal. Tanpa sumber penghentian, ia hanya boleh kembali apabila ralat peranti atau teras pekerja penyebaran selesai.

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

Sama dengan `run_pinned`, tetapi setiap teras mendapat satu future penghentian; mana-mana yang selesai akan menyiarkan penghentian, dan berakhir dengan `Ok(())`. Bilangan teras, topologi, dan geometri semua diperiksa sebelum membuka peranti.

### `CtlServer::new`

Membungkusi pemegang kawalan peranti sinkron yang sudah dibuka. Setiap teras peranti hanya harus mempunyai satu contoh perkhidmatan.

### `CtlServer::handle`

Mencipta `CtlHandle` yang menunjuk ke generasi kawalan semasa. Selepas eksekusi berakhir, penyerahan arahan pemegang tersebut mengembalikan `Closed`; pemegang yang dicipta sebelum eksekusi menunggu eksekusi seterusnya.

### `CtlServer::ctl`

Meminjam pemegang peranti sinkron yang dipegang perkhidmatan, boleh digunakan untuk konfigurasi sebelum eksekusi atau pembacaan balik selepas eksekusi.

### `CtlHandle`

Melaksanakan `CtlSink`, `'static + Send + Sync + Clone`. `submit` menghantar `CtlCmd` ke gari bebas kunci dan selesai selepas teras kawalan melaksanakannya; kaedah pintas untuk alamat, laluan, dan MTU disediakan oleh `CtlSink`.

### `stop::ctrl_c`

Menunggu Ctrl+C pertama; pada Unix juga menunggu `SIGTERM`. Digunakan sebagai kilang bagi `run_pinned_with_stop` atau future penghentian bagi `serve_local`. Tersangkut secara kekal apabila tiada backend isyarat tersedia.

### `open_plat`

Membuka peranti pada platform sasaran dan mengembalikan `(PlatCtl, Vec<PlatQueue>)`. Linux akan menaikkan antaramuka; macOS membuka gari dahulu kemudian membina satah kawalan dari namanya; Windows membuka atau mencipta adapter dan sesi Wintun.

### `PlatCtl` / `PlatQueue`

Jenis pemegang kawalan dan gari platform yang dipilih pada masa kompilasi: Linux menggunakan `LinuxTunCtl` / `LinuxTunQueue`, macOS menggunakan `MacTunCtl` / `MacTunQueue`, Windows menggunakan `WinTunCtl` / `WinTunQueue`. Kedua-duanya masing-masing melaksanakan `TunCtl` dan `TunQueue<Batch = PktBatch>`.

### `Error`

Ralat lapisan fasad: `Tun(TunError)` meneruskan kegagalan kontrak, `Io(std::io::Error)` meneruskan kegagalan OS masa pelaksanaan atau peranti.

### `Result`

`Result<T>` ialah nama ali untuk `std::result::Result<T, Error>`, digunakan oleh `serve_local`, `run_pinned`, dan `run_pinned_with_stop`.

## Ciri Pilih

- `mux` (lalai): mengekspor semula `itun_mux` sebagai `itun::mux`, menggunakan satu kad rangkaian untuk memuatkan beberapa rangkaian maya.
- `mock`: mengekspor semula `itun_mock` sebagai `itun::mock`, menyediakan peranti ujian tanpa keistimewaan. `MockTunPair` hanya boleh diimport dari sini.
- `hot`: mengekspor semula `elev` secara apa adanya; mengekspor semula `hotup` sebagai `itun::hot`, dan `hotup::abi` sebagai `itun::abi`, untuk peningkatan keistimewaan, perkhidmatan sistem, dan pengemaskinian panas perpustakaan dinamik dan fail boleh laksana.
- `full`: mengaktifkan `mux`, `hot`, dan `mock` serentak.

## Butiran Penilaian Prestasi

${ ./bench/detail.md }

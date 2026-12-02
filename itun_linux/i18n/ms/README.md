# itun_linux

Backend TUN berbilang kuari asli Linux dengan pebebasan pantas.

Melalui `IFF_MULTI_QUEUE`, deskriptor kuari bebas diikat ke setiap teras; melalui `IFF_VNET_HDR`, kepala pebebasan virtio dibaca dan ditulis pada tempat di kawasan simpanan kepala pakej; dan melalui `AF_NETLINK` asli, alamat IPv6 serta laluan diurus.

Sesuai untuk program rangkaian laluan atau penghantaran pada Linux yang memerlukan kuari eksklusif per-teras, pebebasan GSO/GRO, dan perbelanjaan panggilan sistem yang rendah.

## Penilaian Prestasi

${ ./bench.md }

## Keupayaan Teras

### Peranti dan Kuari

`LinuxTun::open` mencipta satu antara muka TUN, mengembalikan pemegang kawalan dan kuari yang dibuka mengikut bilangan konfigurasi. Kuari pertama bertanggungjawab mencipta antara muka dan dialokasikan nama oleh teras, kuari lain dilampirkan ke antara muka yang sama; had bilangan kuari ialah 256.

Apabila `vnet_hdr` diaktifkan, setiap kuari membaca dan menulis 10 bait `virtio_net_hdr` di kawasan simpanan kepala pakej; simpanan kepala mestilah sekurang-kurangnya 10 bait.

Kemampuan pebebasan dirunding semasa peranti dibuka:

- Meminta `TUN_F_CSUM`, `TUN_F_TSO6`, dan `TUN_F_USO6`.
- Apabila teras lama menolak `TUN_F_USO6`, ia jatuh kembali kepada pebebasan TCP sahaja, peranti masih boleh dibuka secara normal; `LinuxTunCtl::udp_gso` melapor sama ada pebebasan segmen UDP tersedia.
- Apabila `vnet_hdr` dimatikan, topeng pebebasan peringkat peranti direset kepada sifar, mengelakkan antara muka kekal mengikut konfigurasi proses sebelumnya.

Semasa membuka, gunakan `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` untuk menekan had agregat peranti kepada "blok kolam − simpanan kepala − simpanan ekor", mengelakkan bacaan agregat yang hampir mencecah 64 KiB tiada pembawa. Apabila teras lama tidak menerima atribut ini, ia dilewati, hanya kehilangan satu agregat yang sangat hampir dengan had, tidak menjejaskan pembukaan.

### Penerimaan Pakej

Deskriptor kuari dibuka dengan `O_NONBLOCK`. Setiap penerimaan pakej cuba satu bacaan tidak berblok; kuari kosong menyerahkan deskriptor kepada `wait_raw_fd` dalam `hio`, membaca semula setelah sedia, tiada pusingan kosong.

Apabila `vnet_hdr` diaktifkan, dua segmen `readv` digunakan: segmen pertama membaca terus ke kawasan simpanan kepala pakej, segmen kedua disambungkan ke satu penimbal lebihan 64 KiB yang boleh digunakan semula. Superpakej GSO yang melebihi iovec pertama disalin sekali sahaja ke blok kolam yang muat, kemudian dihantar secara normal.

Selepas pakej diterima:

- Nyahkod kepala virtio, tanggalkan 10 bait rangka; rangka yang tidak dapat dibedah langsung dibuang.
- Pakej dengan deskriptor GSO dipecahkan menjadi segmen biasa mengikut geometri kuari; jika pecahan gagal, segmen yang ditambah akan ditarik balik.
- Pakej `needs_csum` dilengkapi jumlah semak pada tempatnya dan tanda dibersihkan.
- Penapisan setempat rangkaian/gugusan mengikut alamat tujuan, kemudian kira hash aliran.

Kuari yang baru sahaja menerima pakej akan melakukan beberapa cubaan segera tambahan sebelum ditangguhkan menunggu, untuk mengurangkan satu putaran jadual per kumpulan; kuari menganggung ditangguhkan selepas bacaan kosong pertama.

Tanpa runtime `hio`, kuari mengembalikan `NotSupported`, tidak akan panik.

### Penghantaran Pakej

Apabila `vnet_hdr` tidak diaktifkan, pakej GSO dan yang menunggu jumlah semak ditulis semula melalui `wire_ready` menjadi pakej biasa yang boleh dihantar terus.

Apabila `vnet_hdr` diaktifkan:

- Buang deskriptor rosak yang akan ditolak teras dahulu, mengelakkan satu pakej menyebabkan keseluruhan pusingan tulisan gagal.
- Apabila sekurang-kurangnya dua pakej dalam kumpulan, penyepaduan aliran sama dilakukan, segmen kecil digabungkan menjadi superpakej, dan dipecahkan sekali oleh teras.
- Penyepaduan UDP hanya diaktifkan selepas perundingan `TUN_F_USO6` berjaya.
- Setiap pakej menggunakan kepala skrol 10 bait yang kekal untuk `writev`, pakej asal tidak diubah suai.

Apabila penghantaran bertemu `EAGAIN`, ditangguhkan menunggu kesiapan penulisan. Tulisan pendek menunjukkan sebahagian bait telah dihantar, pakej tersebut dibuang bersama ralat, tiada cubaan semula.

### Bidang Kawalan

`LinuxTunCtl` menambah dan memadam alamat IPv6 serta laluan statik melalui `AF_NETLINK` asli, tanpa memanggil `ip` atau `ifconfig`.

- Semasa menyuntik alamat, `IFA_F_NODAD` diaktifkan untuk melangkau kelewatan pengesanan alamat berulang.
- Imbasan alamat dan laluan diperbaharui semasa membuka, mula/berhenti antara muka, dan pertembungan prefiks; penambahan biasa direkodkan mengikut pengesahan teras, selepas memadamkan alamat, imbasan laluan dibaca semula kerana teras akan melonggarkan sumber utama laluan yang terkunci serentak.
- Satu alamat hanya mengekalkan satu prefiks; prefiks lain untuk alamat yang sama akan dipadamkan dahulu kemudian ditambah semula; pemadaman akan membersihkan sumber utama laluan yang terkunci.
- Metrik `0` dinormalkan kepada keutamaan lalai teras `1024`.
- Hanya laluan yang direkodkan dalam imbasan akan dipadamkan; laluan tujuan sama yang dibina oleh sistem atau proses lain tidak akan dipadamkan secara salah.
- Apabila pebebasan dimatikan, topeng peranti direset kepada sifar.

## Penggunaan

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Alamat dan laluan hanya berkesan apabila antara muka berada dalam keadaan up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Teras tidak merundingkan pebebasan segmen UDP, sisi penghantaran tidak akan menyepadkan pakej UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Setiap kuari diikat ke terasnya sendiri; di sini hanya menunjukkan panggilan penerimaan pakej untuk satu kuari.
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

Bidang kawalan menambah dan memadam alamat serta laluan:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Sumber utama mestilah alamat yang telah diisytiharkan pada antara muka ini.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Keizinan

Membuka `/dev/net/tun`, `TUNSETIFF`, mengubah MTU dan tanda antara muka, serta menambah/memadam alamat dan laluan melalui netlink memerlukan `CAP_NET_ADMIN`, biasanya dijalankan sebagai root.

Apabila keizinan tidak mencukupi, ralat sistem operasi dipetakan kepada `TunError::PermissionDenied`. crate tidak akan menaikkan keizinan sendiri; apabila kenaikan keizinan atau perkhidmatan diperlukan, boleh digabungkan dengan ciri `hot` `itun` menggunakan [elev](https://crates.io/crates/elev).

## Antara Muka

### `LinuxTun::open`

Mencipta peranti dan mengembalikan `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Ralat dikembalikan apabila konfigurasi tidak sah, bilangan kuari melebihi 256, simpanan kepala tidak cukup untuk kepala virtio, geometri melebihi blok kolam, atau panggilan sistem operasi gagal.

### `LinuxTunQueue`

Mengimplementasikan `TunQueue<Batch = PktBatch>`, menyediakan `queue_idx`, `recv_batch`, `send_batch`. Setiap kuari diikat kepada teras bebasnya masing-masing.

### `LinuxTunCtl::set_up`

Memgunakan `SIOCGIFFLAGS` / `SIOCSIFFLAGS` untuk menukar `IFF_UP` sahaja, mengekalkan tanda lain, dan memperbaharui imbasan alamat serta laluan.

### `LinuxTunCtl::udp_gso`

Melapor sama ada peranti menerima `TUN_F_USO6`. Hanya jika benar, sisi penghantaran akan menyepadkan segmen UDP.

### Implementasi `TunCtl` bagi `LinuxTunCtl`

Menyediakan `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU tidak boleh melebihi nilai semasa dibuka; pemadaman alamat dan laluan padan mengikut identiti peranti, tidak wujud dianggap berjaya.

## Kegantungan

- [itun_trait](https://crates.io/crates/itun_trait): Kuari, bidang kawalan dan jenis alamat.
- [itun_pkt](https://crates.io/crates/itun_pkt): Kolam, pembahagian IPv6, jumlah semak dan GRO/GSO.
- [hio](https://atomgit.com/net3/hio): Penungguan kesediaan deskriptor fail yang disediakan oleh ciri `watch`.
- [libc](https://crates.io/crates/libc): Panggilan ioctl TUN dan panggilan sistem netlink.

## Butiran Penilaian Prestasi

${ ./bench/detail.md }

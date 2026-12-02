# itun_mac

macOS `utun` penghantaran dan penerimaan vektor batch serta backend kawalan BSD asli.

Melalui satu panggilan sistem tunggal `recvmsg_x` / `sendmsg_x` XNU untuk memindahkan sehingga 64 pakej data, dan menggunakan dua segmen `iovec` untuk memisahkan pengepala keluarga protokol 4 bait daripada muatan IPv6; laluan penerimaan tidak memindahkan atau menyahsifar muatan.

Satah kawalan menggunakan secara langsung `ioctl` BSD dan mesej routing `PF_ROUTE`, tanpa melancarkan proses `ifconfig` atau `route`.

## Penilaian Prestasi

${ ./bench.md }

## Keupayaan Teras

### Penghantaran dan Penerimaan Batch

Satu soket kawalan `utun` ialah satu barisan, tidak kira berapa bilangan barisan yang dikonfigurasikan; apabila teras berbilang diperlukan, lapisan atas melakukan fan-out hash aliran pada barisan tunggal tersebut.

`MacTunQueue` mengesan simbol privet `recvmsg_x` dan `sendmsg_x` ketika dibuka:

- Apabila simbol tersedia, satu panggilan memindahkan sehingga 64 pakej.
- Apabila sandbox menyembunyikan simbol, secara automatik kembali kepada satu `recvmsg` / `sendmsg` untuk setiap pakej.

Slot penerimaan prutugaskan pakej pool; iovec kedua terus menunjuk ke muatan pakej, yang pertama menunjuk ke kawasan scratch keluarga protokol 4 bait. Selepas kernel selesai menulis, hanya panjang sebenar yang diserahkan, tanpa salinan atau penyahsifaran.

Untuk setiap slot penghantaran, penanda keluarga IPv6 dipulihkan dahulu, kemudian menghantar menggunakan dua segmen iovec; satu pusingan penerimaan akan memadam slot scratch ini, jadi setiap penghantaran menulis semula.

Barisan kosong menggantung melalui tunggu siaga kqueue `hio`; barisan yang baru sahaja menerima pakej melakukan beberapa percubaan segera dahulu sebelum menggantung. Tanpa `hio` pada masa eksekusi, kembalikan `NotSupported`.

Panjang bingkai yang muat dalam slot penerimaan ditentukan oleh blok pool ditolak cadangan pengepala dan hujung, maka `mtu_bound` mungkin lebih kecil daripada saiz blok; bingkai yang melebihi had tidak akan diterima.

### Satah Kawalan

`MacTunCtl` menguruskan pengaktifan dan penghentian papas, MTU, alamat IPv6 dan laluan:

- Penanda papas dan MTU melalui `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Alamat melalui `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, dengan `IN6_IFF_NODAD` semasa penambahan.
- Laluan melalui `RTM_ADD` / `RTM_DELETE` pada soket `PF_ROUTE`.

Pertukaran awalan alamat akan memadam bentuk lama dahulu sebelum menambah, kerana Darwin menerima alias kedua tetapi mengekalkan topeng lama. Pemadaman alamat tidak menulis semula baris routing kernel, hanya membersihkan sumber pilihan yang mengikatnya dalam snapshot: kernel akan mengekalkan baris tersebut dan membiarkan sistem memilih alamat sumber lain; menulis semula sebaliknya mungkin memadam laluan.

Semasa pertukaran awalan alamat, laluan yang mengikatnya akan ditangkap dahulu, kemudian dipasang semula selepas alamat dipasang semula:

- Gagal memadam: snapshot diubah kepada bentuk tanpa sumber.
- Berjaya memadam tetapi gagal menambah semula dengan sumber: cuba menambah semula laluan tanpa sumber untuk mengelakkan lubang hitam destinasi; hanya jika penurunan ini juga gagal, baris tersebut dibuang daripada snapshot.

Snapshot routing mengekalkan satu baris sahaja untuk setiap awalan destinasi kerana soket routing dipadankan mengikut destinasi ditambah topeng. Penambahan yang menemui `EEXIST` bermakna laluan sedia ada mempunyai awalan tersebut, tetapi tidak dijamin dipasang oleh handle ini, maka tidak direkodkan dalam snapshot; pemadaman juga hanya menghantar destinasi yang direkodkan dalam snapshot, untuk mengelakkan pemadanan laluan milik host.

## Penggunaan

Nama unit `utun` dibahagikan oleh kernel, maka buka barisan dahulu untuk mendapat nama, kemudian serahkan nama, MTU dan had atas yang mampu ditanggung barisan kepada satah kawalan:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Satah kawalan dahulu terapkan MTU dan aktifkan papas.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Penerimaan dan penghantaran pakej selaras dengan backend lain:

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

## Kelayakan

Penciptaan soket kawalan `utun`, perubahan penanda papas dan MTU, serta penambahan dan pemadaman alamat dan laluan memerlukan kelayakan root.

Apabila kelayakan tidak mencukupi, ralat dipetakan kepada `TunError::PermissionDenied`. crate tidak meningkatkan kelayakan secara automatik; apabila perlu berjalan sebagai perkhidmatan sistem atau meningkatkan kelayakan, boleh digabungkan dengan ciri `hot` `itun` menggunakan [elev](https://crates.io/crates/elev).

## Papas

### `MacTunQueue::open`

Buka satu barisan `utun` mengikut `TunCfg`. Nama kosong atau `utun` membiarkan kernel membahagikan unit, `utun<N>` meminta unit yang dinyatakan. Ralat dikembalikan apabila konfigurasi tidak sah, geometri penerimaan pakej tidak muat dalam blok pool, atau tetapan soket gagal; kegagalan penalaan buffer tidak menjejaskan pembukaan.

### `MacTunQueue::name`

Kembalikan nama papas yang dibahagikan oleh kernel.

### `MacTunQueue::mtu_bound`

Kembalikan MTU maksimum yang boleh diterima berdasarkan blok pool dan cadangan semasa. Satah kawalan menggunakannya untuk menolak MTU yang akan dipotong semasa penerimaan.

### `MacTunCtl::open`

Buka satah kawalan, terapkan MTU dan aktifkan papas. `max_mtu` biasanya diserahkan sebagai `queue.mtu_bound()`; MTU di bawah nilai minimum IPv6 kembalikan `InvalidMtu`, melebihi had atas kembalikan `NoSpace`.

### Pelaksanaan `TunCtl` untuk `MacTunCtl`

Menyediakan `name`, `if_idx`, `mtu`, `set_mtu`, penambahan dan pemadaman alamat serta laluan, dan baca semula. Pemadaman alamat dan laluan adalah idempoten; laluan dipadankan mengikut destinasi.

## Kebergantungan

- [itun_trait](https://crates.io/crates/itun_trait): barisan, satah kawalan dan jenis alamat.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, analisa IPv6, jumlah semakan dan penyegmen.
- [hio](https://atomgit.com/net3/hio): tunggu siaga kqueue yang disediakan oleh ciri `watch`.
- [libc](https://crates.io/crates/libc): soket kawalan Darwin, ioctl dan mesej routing.

## Butiran Penilaian Prestasi

${ ./bench/detail.md }

# itun_win

Ring memori bersama Windows Wintun dan backend kontrol IP Helper.

Muat `wintun.dll` secara dinamis, hubungkan event baca ke mekanisme paket tunggu IOCP dari `hio`, dan lakukan satu penyalinan yang diperlukan antara ring bersama dan paket pool.

Bidang kontrol memanggil IP Helper berdasarkan LUID antarmuka, mengonfigurasi MTU, menonaktifkan deteksi alamat duplikat, dan mengelola alamat serta rute IPv6.

## Evaluasi performa

${ ./bench.md }

## Kemampuan inti

### Pengikatan dinamis Wintun

`Wintun` memuat pustaka dan menyelesaikan semua titik masuk saat pertama kali digunakan; hot path hanya memanggil pointer fungsi.

Urutan pemuatan default:

1. Jalur yang ditentukan oleh variabel lingkungan `ITUN_WINTUN_DLL`.
2. `wintun.dll` di direktori yang sama dengan file yang dapat dieksekusi.
3. Urutan pencarian default sistem.

Dua langkah pertama dijalankan lebih dahulu untuk mencegah entri `PATH` berbahaya membajak DLL melalui nama file tanpa jalur; jika pencarian default harus dihindari sepenuhnya, deployment harus menetapkan variabel lingkungan atau menempatkan DLL di samping file yang dapat dieksekusi.

Jika adaptor dengan nama sama sudah ada, buka langsung; jika tidak, buat. GUID adaptor diturunkan dari nama, sehingga identitasnya tetap stabil setelah reboot.

Wintun hanya memiliki satu pasang ring bersama per adaptor, jadi berapa pun nilai konfigurasi `queue_cnt`, hanya satu antrean yang dibuka; multicore disebar oleh lapisan atas berdasarkan hash aliran. Satu adaptor hanya mengizinkan satu sesi; jika adaptor dengan nama sama dibuka oleh proses lain, kembalikan `AlreadyExists`.

### Penerimaan paket

`WinTunQueue` mengambil paket dari ring penerima, mengurai dan memfilter IPv6 lalu menyalinnya ke paket pool, kemudian segera melepaskan slot ring.

Saat ring kosong, serahkan event read-wait sesi ke jembatan paket tunggu IOCP milik `hio`, tanpa menempati thread polling. Event sinkron tidak melaporkan hang-up atau error, jadi penantian dibatasi maksimal 1 detik; penerimaan paket berikutnya akan mengubah adaptor yang hilang menjadi `ERROR_HANDLE_EOF`, sehingga tidak menggantung selamanya.

Sekali penerimaan paket memproses maksimal 64 putaran untuk mencegah badai filter memenuhi seluruh inti; tunggu hanya jika belum mendapatkan paket pada putaran ini, dan jika sudah mendapatkan paket, segera kembalikan ke pemanggil.

### Pengiriman paket

Wintun tidak memiliki offload segmentasi atau checksum; sebelum mengirim, gunakan `wire_ready` untuk memecah paket super GSO menjadi segmen biasa dan melengkapi checksum.

Setelah itu, cadangkan slot ring pengiriman untuk setiap paket, salin payload, lalu kirim:

- Saat ring penuh, lepaskan hak eksekusi beberapa kali untuk memberi waktu thread adaptor mengosongkan.
- Jika masih penuh, simpan paket tersisa untuk putaran berikutnya dan kembalikan jumlah yang sudah terkirim.
- Paket dengan payload kosong langsung dianggap sudah dikonsumsi.

Saat gagal, paket awal yang sudah dikirim dibiarkan di luar batch, dan pemanggil membuang entri tersebut agar percobaan ulang tidak menduplikasi.

### Bidang kontrol

`WinTunCtl` dialamatkan berdasarkan LUID antarmuka; mengganti nama adaptor tidak akan mengalihkan perintah ke antarmuka lain.

Saat dibuka, tetapkan baris antarmuka sebagai:

- `DadTransmits = 0`; alamat baru tidak perlu menunggu deteksi alamat duplikat.
- Nonaktifkan iklan rute serta konfigurasi terkelola/stateful, untuk menghindari sistem menyuntikkan alamat yang nantinya akan dihapus oleh tunnel.
- `NlMtu` menggunakan nilai konfigurasi.

Snapshot alamat dan rute di-seed dari kernel saat dibuka, sehingga membuka kembali perangkat tetap idempoten:

- Saat menambahkan alamat, jika alamat sudah ada tetapi prefiksnya berbeda, baca baris yang ada dan perbarui ke prefiks baru.
- Menghapus alamat yang tidak ada dianggap berhasil.
- Rute dialamatkan berdasarkan antarmuka, prefiks tujuan, dan hop berikutnya; hanya pasang dan hapus baris on-link dengan `MIB_IPPROTO_NETMGMT`.
- Penghapusan rute hanya mengirim prefiks tujuan yang tercatat dalam snapshot, untuk menghindari penghapusan keliru baris yang dibuat oleh proses lain setelah `open`.
- Baris yang dibuat otomatis oleh sistem untuk alamat antarmuka tidak akan ditulis ulang atau dihapus.
- Baris forwarding Windows tidak memiliki bidang sumber pilihan; `pref_src` hanya berperan dalam diff cache; metric pada baris yang berkonflik akan ditulis kembali dengan nilai yang diminta.

## Penggunaan

Buka menggunakan urutan pencarian default:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Tentukan jalur DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Mengembalikan LibLoad jika jalur tidak ada atau pustaka gagal dimuat.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Penerimaan/pengiriman paket sama dengan backend lain:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Izin dan deployment

Membuat atau membuka adaptor Wintun, mengonfigurasi antarmuka, serta alamat/rute IP Helper semuanya memerlukan hak administrator.

`wintun.dll` harus disertakan bersama program; jika pemuatan gagal, kembalikan `Error::LibLoad`; jika titik masuk hilang, kembalikan `Error::Symbol`. Jika izin tidak mencukupi, status Win32 dipetakan ke `TunError::PermissionDenied`.

Crate tidak akan menaikkan hak akses sendiri, juga tidak akan mencopot paket driver: driver Wintun adalah sumber daya bersama tingkat mesin yang dikelola oleh pihak yang melakukan deployment.

## Antarmuka

### `itun_win::open`

Muat Wintun dari urutan pencarian default, buka atau buat adaptor, mulai sesi, dan kembalikan `(WinTunCtl, Vec<WinTunQueue>)`. Kembalikan error jika konfigurasi tidak valid, geometri tidak muat di blok pool, pemuatan pustaka gagal, atau panggilan Win32 gagal.

### `itun_win::open_with_dll`

Sama seperti `open`, tetapi memuat DLL dari jalur eksplisit; jika jalur tidak tersedia, kembalikan `LibLoad`.

### `DLL_ENV`

Nama variabel lingkungan yang menimpa jalur DLL, dengan nilai `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Mengimplementasikan `TunQueue<Batch = PktBatch>` dengan `queue_idx` selalu 0. Paket yang diterima disalin ke paket pool; paket yang dikirim dipecah lalu ditulis ke ring bersama.

### `WinTunCtl`

Mengimplementasikan `TunCtl` dengan menyediakan `name`, `if_idx`, `mtu`, `set_mtu`, penambahan/penghapusan dan pembacaan kembali alamat serta rute. MTU tidak boleh lebih tinggi dari nilai saat dibuka; menghapus alamat atau rute yang sudah tidak ada dianggap berhasil.

## Dependensi

- [itun_trait](https://crates.io/crates/itun_trait): tipe antrean, bidang kontrol, dan alamat.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, penguraian IPv6, dan segmentasi `wire_ready`.
- [hio](https://atomgit.com/net3/hio): jembatan paket tunggu IOCP yang disediakan oleh fitur `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): pemuatan Wintun dan panggilan IP Helper.

## Detail evaluasi performa

${ ./bench/detail.md }

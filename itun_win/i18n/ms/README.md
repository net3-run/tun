# itun_win

Backend kawalan Windows Wintun untuk gelang memori kongsi dan IP Helper.

Muatkan `wintun.dll` secara dinamik, sambungkan peristiwa baca ke mekanisme paket tunggu IOCP `hio`, dan buat satu salinan yang perlu antara gelang kongsi dengan paket kolam.

Satah kawalan memanggil IP Helper mengikut LUID antara muka, mengkonfigurasi MTU, mematikan pengesanan alamat pendua, dan mengurus alamat serta laluan IPv6.

## Penilaian prestasi

${ ./bench.md }

## Keupayaan teras

### Pengikatan dinamik Wintun

`Wintun` memuatkan pustaka dan menyelesaikan semua titik masuk pada penggunaan pertama; laluan panas hanya memanggil penunjuk fungsi.

Urutan pemuatan lalai:

1. Laluan yang ditentukan oleh pemboleh ubah persekitaran `ITUN_WINTUN_DLL`.
2. `wintun.dll` dalam direktori yang sama dengan fail boleh laku.
3. Urutan carian lalai sistem.

Dua langkah pertama didahulukan untuk mengelakkan entri `PATH` berniat jahat daripada merampas DLL melalui nama fail mentah; jika carian lalai perlu dielakkan sepenuhnya, penggelaran patut menetapkan pemboleh ubah persekitaran atau meletakkan DLL bersebelahan fail boleh laku.

Jika penyesuai dengan nama sama sudah wujud, buka terus; jika tidak, cipta; GUID penyesuai diterbitkan daripada nama, identiti kekal stabil selepas dimulakan semula.

Wintun hanya mempunyai sepasang gelang kongsi bagi setiap penyesuai, jadi berapa banyak pun `queue_cnt` dikonfigurasikan, hanya satu baris gilir dibuka; berbilang teras diagihkan oleh lapisan atas mengikut hash aliran. Satu penyesuai hanya membenarkan satu sesi; apabila penyesuai nama sama dibuka oleh proses lain, `AlreadyExists` dikembalikan.

### Penerimaan paket

`WinTunQueue` mengambil paket daripada gelang terima, menghurai dan menapis IPv6, kemudian menyalin ke paket kolam, dan segera melepaskan slot gelang.

Apabila gelang kosong, peristiwa read-wait sesi diserahkan kepada jambatan paket tunggu IOCP `hio`, tanpa menduduki benang pengundian. Peristiwa segerak tidak melaporkan putus sambungan atau ralat, jadi tunggu mempunyai had 1 saat; penerimaan paket seterusnya menukar penyesuai yang hilang kepada `ERROR_HANDLE_EOF`, tidak akan tergantung selama-lamanya.

Satu penerimaan paket memproses maksimum 64 pusingan untuk mengelakkan ribut penapisan menduduki keseluruhan teras; tunggu hanya apabila pusingan semasa belum memperoleh paket, dan segera kembalikan kepada pemanggil jika paket telah diperoleh.

### Penghantaran paket

Wintun tiada offload segmentasi atau checksum; sebelum menghantar, `wire_ready` digunakan untuk memecahkan paket super GSO kepada segmen biasa dan melengkapkan checksum.

Seterusnya, tempah slot gelang hantar untuk setiap paket, salin muatan dan serahkan:

- Apabila gelang penuh, lepaskan hak melaksana beberapa kali untuk memberi benang penyesuai masa mengosongkan.
- Jika masih penuh, simpan paket yang tinggal untuk pusingan seterusnya dan kembalikan bilangan yang telah dihantar.
- Paket dengan muatan kosong terus dianggap telah digunakan.

Apabila gagal, paket pendahulu yang telah diserahkan kekal di luar kelompok; pemanggil membuang entri ini untuk mengelakkan pendua akibat cubaan semula.

### Satah kawalan

`WinTunCtl` mengalamat mengikut LUID antara muka; penukaran nama penyesuai tidak akan mengubah hala arahan ke antara muka lain.

Semasa membuka, tetapkan baris antara muka sebagai:

- `DadTransmits = 0`; alamat baharu tidak perlu menunggu pengesanan alamat pendua.
- Matikan pengiklanan penghala serta konfigurasi terurus/berkeadaan, untuk mengelakkan sistem menyuntik alamat yang kemudiannya akan dipadamkan oleh terowong.
- `NlMtu` menggunakan nilai konfigurasi.

Syot kilat alamat dan laluan disemai daripada kernel semasa membuka, jadi membuka semula peranti kekal idempoten:

- Apabila menambah alamat, jika ia sudah wujud tetapi prefiksnya berbeza, baca baris sedia ada dan kemas kininya kepada prefiks baharu.
- Memadam alamat yang tidak wujud dianggap berjaya.
- Laluan dialamatkan mengikut antara muka, prefiks destinasi dan hop seterusnya; hanya baris on-link `MIB_IPPROTO_NETMGMT` dipasang dan dipadam.
- Pemadaman laluan hanya menghantar prefiks destinasi yang direkodkan dalam syot kilat, untuk mengelakkan pemadaman tersilap baris yang dibina oleh proses lain selepas `open`.
- Baris yang dibina secara automatik oleh sistem untuk alamat antara muka tidak akan ditulis semula atau dipadam.
- Baris penghantaran Windows tiada medan sumber pilihan; `pref_src` hanya terlibat dalam perbezaan cache; metrik pada baris bercanggah akan ditulis semula dengan nilai permintaan.

## Penggunaan

Buka mengikut urutan carian lalai:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Tentukan laluan DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Kembalikan LibLoad apabila laluan tidak wujud atau pustaka tidak dapat dimuatkan.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Penerimaan dan penghantaran paket adalah konsisten dengan backend lain:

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

## Kebenaran dan penggelaran

Mencipta atau membuka penyesuai Wintun, mengkonfigurasi antara muka serta alamat/laluan IP Helper semuanya memerlukan kebenaran pentadbir.

`wintun.dll` mesti dipasang bersama program; kegagalan memuatkan mengembalikan `Error::LibLoad`, kekurangan titik masuk mengembalikan `Error::Symbol`. Apabila kebenaran tidak mencukupi, status Win32 dipetakan kepada `TunError::PermissionDenied`.

crate tidak akan menaikkan hak sendiri, dan tidak akan menyahpasang pakej pemacu: pemacu Wintun ialah sumber kongsi peringkat mesin yang diuruskan oleh pihak penggelaran.

## Antara muka

### `itun_win::open`

Muatkan Wintun mengikut urutan carian lalai, buka atau cipta penyesuai, mulakan sesi dan kembalikan `(WinTunCtl, Vec<WinTunQueue>)`. Ralat dikembalikan apabila konfigurasi tidak sah, geometri tidak muat dalam blok kolam, pemuatan pustaka gagal atau panggilan Win32 gagal.

### `itun_win::open_with_dll`

Sama seperti `open`, tetapi memuatkan DLL daripada laluan eksplisit; apabila laluan tidak tersedia, `LibLoad` dikembalikan.

### `DLL_ENV`

Nama pemboleh ubah persekitaran yang mengatasi laluan DLL, nilainya `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Mengimplementasikan `TunQueue<Batch = PktBatch>`, `queue_idx` sentiasa 0. Penerimaan paket disalin ke paket kolam; penghantaran paket dipecahkan kemudian ditulis ke gelang kongsi.

### `WinTunCtl`

Mengimplementasikan `TunCtl`, menyediakan `name`, `if_idx`, `mtu`, `set_mtu`, penambahan/pemadaman serta bacaan semula alamat dan laluan. MTU tidak boleh lebih tinggi daripada nilai pembukaan; memadam alamat atau laluan yang tidak lagi wujud dianggap berjaya.

## Kebergantungan

- [itun_trait](https://crates.io/crates/itun_trait): jenis baris gilir, satah kawalan dan alamat.
- [itun_pkt](https://crates.io/crates/itun_pkt): kolam, penghuraian IPv6 dan segmentasi `wire_ready`.
- [hio](https://atomgit.com/net3/hio): jambatan paket tunggu IOCP yang disediakan oleh ciri `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): pemuatan Wintun dan panggilan IP Helper.

## Butiran penilaian prestasi

${ ./bench/detail.md }

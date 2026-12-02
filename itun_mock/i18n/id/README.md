# itun_mock

Simulator NIC virtual bidireksional tanpa privilese.

Menghubungkan dua tautan virtual di dalam memori; tanpa hak administrator, driver kernel, atau perangkat fisik, alur lengkap penerimaan paket, penyaringan, distribusi, backpressure, dan control plane dapat dijalankan.

Cocok untuk unit test, contoh, dan suite benchmark, dan dapat dijalankan di bawah Miri.

## Kemampuan Inti

### Endpoint Berpasangan

`MockTunPair::new` membangun kedua ujung berdasarkan `TunCfg`. Setiap ujung memiliki control plane dan `queue_cnt` antrean yang independen; jika nama kosong, kedua ujung diberi nama `mock0` dan `mock1` masing-masing; jika nama dikonfigurasi, kedua ujung berbagi nama yang sama karena mendeskripsikan tautan virtual yang sama.

Antrean berbasis `Rc<RefCell<..>>`; seluruh objek bersifat `!Send`, sesuai dengan runtime single-thread yang digantikannya, dan harus tetap berada di thread pembuatnya.

### Data Plane

Paket yang dikirim ke satu ujung terlebih dahulu melewati penyaringan noise dan MTU ujung tersebut, lalu di-hash berdasarkan 5-tuple IPv6 dan dikirim ke salah satu antrean di ujung seberang, mensimulasikan perilaku RSS NIC multi-antrean yang sebenarnya.

Blok pool ditransfer secara langsung antar ujung; perjalanan bolik-balik hanya memindahkan satu pointer tanpa menyalin byte payload; ketika pemegang terakhir dari blok dilepas, blok kembali ke pool asalnya.

Setiap antrean dapat menampung maksimal `QUEUE_CAP` (64) paket:

- `send_batch` hanya menerima prefix yang muat dan sudah di-route secara berurutan; jika paket pertama saja tidak muat, mengembalikan 0, dan sisanya tetap di batch.
- `recv_batch` bergantung pada antrean kosong hingga ujung seberang menulis dan membangunkan, sehingga dapat digunakan untuk memverifikasi backpressure dan keamanan pembatalan.

Sisi kirim dan sisi terima keduanya melakukan penyaringan noise dan overflow MTU; backend sebenarnya hanya menyaring di sisi terima, sedangkan mock lebih ketat.

Penerimaan paket langsung menggunakan ulang `PktMeta` dari pengirim, termasuk `net_id` dan deskriptor GSO, tanpa mensimulasikan rekonstruksi deskriptor oleh perangkat fisik. Test yang bergantung metadata lintas perangkat hanya berlaku untuk mock.

Jumlah antrean di tiap sisi sama persis dengan `queue_cnt`; karena itu, kasus distribusi antrean-multiple hanya mewakili Linux; backend sebenarnya untuk macOS dan Windows hanya membuka satu antrean.

### Control Plane

`MockTunCtl` memelihara MTU, alamat IPv6 virtual, dan tabel routing di dalam memori, dan dapat dibaca ulang secara real-time untuk memverifikasi efek kontrol dinamis. Semantik selaras dengan backend sebenarnya:

- Satu alamat satu prefix, satu prefix tujuan satu rute, penghapusan berlaku berdasarkan identitas.
- Alamat link-local, multicast, loopback, dan tidak ditentukan mengembalikan `NotSupported`.
- Penghapusan alamat akan membersihkan sumber utama dari rute yang di-pin.
- `add_route` hanya mengganti baris jika metric berbeda, selaras dengan Linux dan Windows; macOS mempertahankan baris lama, mengganti metric memerlukan satu hapus dan satu tambah melalui `sync_route_li`.
- `del_route` menghapus berdasarkan prefix tujuan, selaras dengan macOS dan Windows; Linux menghapus berdasarkan tujuan ditambah metric dan hanya menghapus baris snapshot.
- Perubahan prefix tidak membersihkan sumber utama, selaras dengan macOS dan Windows; Linux akan membersihkan.
- `norm_route` mengikuti aturan Linux dengan memetakan metric `0` menjadi `1024`.

Mock mengadopsi aturan pelipatan metric Linux sehingga deklarasi yang sama dapat dibandingkan secara konsisten di ketiga backend; `del_addr` akan membersihkan sumber utama dari rute yang di-pin, selaras dengan Linux dan macOS. Jika memerlukan semantik penghapusan rute Linux yang ketat, gunakan mock perangkat di test mux.

Saat diaktifkan, memvalidasi reserved 10 byte header `vnet_hdr` dan batas atas jumlah antrean 256, selaras dengan Linux. `set_mtu` menolak nilai di bawah minimum IPv6 atau di atas MTU saat aktif: jendela penerimaan sudah ditetapkan saat diaktifkan, dan seperti perangkat fisik, hanya dapat diperlebar dengan mengaktifkan ulang.

## Penggunaan

Alur di bawah konsisten dengan `examples/pair_echo.rs`: tambahkan alamat ke satu ujung, kirim satu paket IPv6/UDP dari ujung lain, lalu terima di ujung seberang dan baca ulang control plane.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Membangun sebuah paket IPv6/UDP; perangkat mock hanya menyaring dan mendistribusikan berdasarkan header IPv6.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // Ujung seberang mengirim berdasarkan hash 5-tuple IPv6; dengan antrean tunggal, paket pasti jatuh ke antrean ini.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Mengirim {sent} paket, menerima {got} paket, payload pertama {} byte",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, alamat={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Antarmuka

### `MockTunPair::new`

Membangun kedua ujung berdasarkan konfigurasi. Mengembalikan error jika konfigurasi tidak valid, geometri penerimaan tidak muat di blok pool, reserved header `vnet_hdr` kurang dari 10 byte, atau jumlah antrean 0 atau melebihi 256; tidak meninggalkan objek setengah jadi.

### `MockSide`

Dua field publik di satu ujung: `ctl` adalah control plane, `queue_li` adalah antrean yang diurutkan berdasarkan `queue_idx`.

### `MockTunQueue::rx_len`

Mengembalikan jumlah paket yang saat ini menunggu di antrean ini. Test dapat mengonfirmasi antrean tidak kosong sebelum `recv_batch` bergantung.

### `QUEUE_CAP`

Kapasitas satu antrean terima, tetap 64.

### `MockTunCtl`

Mengimplementasikan `TunCtl`, menyediakan `name`, `if_idx`, `mtu`, `set_mtu`, tambah/hapus dan baca ulang alamat serta rute, dan `norm_route`. Tambah dan hapus bersifat idempoten; `sync_addr_li` dan `sync_route_li` dapat konvergen tanpa kasus khusus.

## Dependensi

- [itun_trait](https://crates.io/crates/itun_trait): kontrak perangkat, antrean, control plane, dan jaringan virtual.
- [itun_pkt](https://crates.io/crates/itun_pkt): blok pool, parsing IPv6, dan penyaringan noise.
- [hio](https://atomgit.com/net3/hio): primitive wake-up single-thread yang disediakan oleh fitur `sync`.

# itun_mock

Emulator NIC maya dwiarah tanpa keistimewaan.

Menyambungkan dua pautan maya dalam memori, tanpa perlu keizinan pentadbir, pemacu teras atau peranti sebenar, untuk menjalankan proses penuh penerimaan pakej, penapisan, pengagihan, tekanan belakang dan satah kawalan.

Sesuai untuk ujian unit, contoh dan suite penanda aras, serta boleh dijalankan di bawah Miri.

## Keupayaan Teras

### Titik Hujung Berpasangan

`MockTunPair::new` membina dua hujung mengikut `TunCfg`. Setiap hujung mempunyai satah kawalan dan `queue_cnt` antrian yang berasingan; jika nama kosong, kedua-dua hujung dinamakan `mock0` dan `mock1` masing-masing; jika nama dikonfigurasikan, kedua-dua hujung berkongsi nama yang sama kerana ia menggambarkan satu pautan maya yang sama.

Antrian berasaskan `Rc<RefCell<..>>`, keseluruhan objek `!Send`, selari dengan runtime single-thread yang digantikannya, dan mesti kekal pada helai yang menciptakannya.

### Satah Data

Pakej yang dihantar ke satu hujung terlebih dahulu melalui penapisan hingar dan MTU hujung tersebut, kemudian dihantar ke satu antrian di hujung bertentangan berdasarkan hash lima tupel IPv6, mengimitasi kelakuan RSS pada NIC multi-antrian sebenar.

Blok kolam dipindahkan terus antara hujung bertentangan, perjalanan balik hanya memindahkan satu pointer, tanpa menyalin bait payload; apabila pemegang terakhir blok dilepaskan, ia kembali ke kolam asal.

Setiap antrian boleh menyimpan sehingga `QUEUE_CAP` (64) pakej:

- `send_batch` hanya menerima awalan yang muat dan telah dihalakan mengikut urutan; jika pakej pertama pun tidak muat, kembalikan 0, selebihnya kekal dalam batch.
- `recv_batch` menangguhkan pada antrian kosong sehingga hujung bertentangan menulis dan membangunkan, boleh digunakan untuk mengesahkan tekanan belakang dan keselamatan pembatalan.

Kedua-dua pihak penghantaran dan penerimaan melakukan penapisan hingar dan melebihi MTU; backend sebenar hanya menapis pada pihak penerimaan, mock lebih ketat.

Penerimaan pakej terus menggunakan semula `PktMeta` penghantar, termasuk `net_id` dan penerang GSO, tidak mengimitasi pembinaan semula penerang oleh peranti sebenar. Ujian yang bergantung pada metadata rentas-peranti hanya sah untuk mock.

Bilangan antrian setiap sisi sama ketat dengan `queue_cnt`, oleh itu kes pengagihan multi-antrian hanya mewakili Linux; backend sebenar macOS dan Windows hanya membuka satu antrian.

### Satah Kawalan

`MockTunCtl` mengekalkan MTU, alamat IPv6 maya dan jadual routing dalam memori, boleh dibaca semula secara masa nyata untuk mengesahkan kesan kawalan dinamik. Semantik selaras dengan backend sebenar:

- Satu alamat satu prefix, satu prefix destinasi satu laluan, penghapusan berkuat kuasa mengikut identiti.
- Alamat link-local, multicast, loopback dan alamat tidak ditetapkan mengembalikan `NotSupported`.
- Menghapus alamat akan membersihkan sumber utama laluan tersemat.
- `add_route` hanya menggantikan baris apabila metric berbeza, selaras dengan Linux dan Windows; macOS mengekalkan baris lama, perubahan metric memerlukan satu penghapusan ditambah satu penambahan melalui `sync_route_li`.
- `del_route` menghapus mengikut prefix destinasi, selaras dengan macOS dan Windows; Linux menghapus mengikut destinasi ditambah metric dan hanya menghapus baris snapshot.
- Pengubahsuaian prefix tidak membersihkan sumber utama, selaras dengan macOS dan Windows; Linux akan membersihkan.
- `norm_route` menukarkan metric `0` kepada `1024` mengikut Linux.

Mock menggunakan peraturan penukaran metric Linux, menjadikan deklarasi yang sama berbanding konsisten merentas tiga backend; `del_addr` akan membersihkan sumber utama laluan tersemat, selaras dengan Linux dan macOS. Apabila semantik penghapusan routing Linux yang ketat diperlukan, gunakan mock peranti dalam ujian mux.

Semasa dibuka, validasi 10 bait simpanan kepala `vnet_hdr` dan had atas bilangan antrian 256, selaras dengan Linux. `set_mtu` menolak nilai yang lebih rendah daripada minimum IPv6 atau lebih tinggi daripada MTU semasa dibuka: tetingkap penerimaan telah ditentukan semasa dibuka, sama seperti peranti sebenar, hanya boleh dibuka semula untuk meluaskan.

## Penggunaan

Aliran di bawah selaras dengan `examples/pair_echo.rs`: tambahkan alamat pada satu hujung, hantar satu pakej IPv6/UDP dari hujung lain, kemudian terima di hujung bertentangan dan baca semula satah kawalan.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Bina satu pakej IPv6/UDP; peranti mock hanya menapis dan mengagihkan mengikut header IPv6.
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

    // Hujung bertentangan menghantar berdasarkan hash lima tupel IPv6, dengan satu antrian, pasti jatuh pada antrian ini.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Hantar {sent} pakej, terima {got} pakej, payload pertama {} bait",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, alamat={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Antara Muka

### `MockTunPair::new`

Membina dua hujung mengikut konfigurasi. Jika konfigurasi tidak sah, geometri penerimaan tidak muat dalam blok kolam, simpanan kepala `vnet_hdr` kurang 10 bait, atau bilangan antrian 0 atau melebihi 256, kembalikan ralat tanpa meninggalkan objek separuh dibina.

### `MockSide`

Dua medan awam bagi satu hujung: `ctl` ialah satah kawalan, `queue_li` ialah antrian disusun mengikut `queue_idx`.

### `MockTunQueue::rx_len`

Mengembalikan bilangan pakej yang sedang menunggu dalam antrian ini. Ujian boleh mengesahkan antrian tidak kosong sebelum `recv_batch` menangguhkan.

### `QUEUE_CAP`

Kapasiti satu antrian penerimaan, tetap pada 64.

### `MockTunCtl`

Melaksanakan `TunCtl`, menyediakan `name`, `if_idx`, `mtu`, `set_mtu`, penambahan dan penghapusan alamat serta laluan dan baca semula, serta `norm_route`. Penambahan dan penghapusan semuanya idempoten, `sync_addr_li` dan `sync_route_li` boleh konvergen tanpa kes luar biasa.

## Kebergantungan

- [itun_trait](https://crates.io/crates/itun_trait): kontrak peranti, antrian, satah kawalan dan rangkaian maya.
- [itun_pkt](https://crates.io/crates/itun_pkt): blok kolam, parsing IPv6 dan penapisan hingar.
- [hio](https://atomgit.com/net3/hio): amatur bangun single-thread yang disediakan oleh ciri `sync`.

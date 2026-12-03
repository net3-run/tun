# itun_mux

Memungkinkan beberapa jaringan virtual independen menggunakan kembali perangkat TUN yang sama.

Bidang kendali terlebih dahulu membuktikan bahwa alamat dan prefiks rute setiap jaringan tidak saling tumpang tindih, lalu memadatkan setiap perubahan menjadi delta minimal; bidang data memisahkan aliran berdasarkan pencocokan prefiks terpanjang alamat tujuan, dan menggunakan cache aliran terbatas untuk menetapkan aliran yang telah tervalidasi ke jaringan yang sesuai.

Cocok untuk skenario menjalankan beberapa jaringan overlay pada host yang sama, tetapi menginginkan semua lalu lintas berbagi satu antarmuka jaringan virtual dan satu set loop kirim/terima yang di-pin ke inti CPU.

## Evaluasi Kinerja

${ ./bench.md }

## Kemampuan Inti

### Deklarasi Saling Eksklusif

`MuxClaim` menjelaskan alamat lokal, rute, dan MTU yang akan digunakan oleh suatu jaringan. Daftar di kedua sisi diproses sebagai himpunan: diurutkan, dihapus duplikatnya, lalu dibandingkan; urutan yang diberikan pemanggil tidak memengaruhi delta.

Dalam deklarasi yang sama, untuk alamat yang sama hanya prefiks terlebar yang dipertahankan, dan untuk prefiks tujuan yang sama hanya metrik terendah yang dipertahankan; ini selaras dengan entri yang akhirnya dipertahankan oleh kernel.

`ClaimTable::upsert` melakukan semua validasi terlebih dahulu, lalu menerapkan semuanya sekaligus:

- Alamat harus dapat dideklarasikan; alamat link-local, multicast, loopback, dan unspecified mengembalikan `NotSupported`.
- Sumber pilihan rute harus termasuk alamat jaringan ini, jika tidak mengembalikan `Conflict`. Kernel akan melepaskan sumber pilihan rute saat alamat hilang; jika jaringan lain menghapus alamat tersebut, deklarasi ini akan secara permanen mendahului kondisi perangkat, dan tidak ada delta berikutnya yang dapat memperbaikinya.
- Deklarasi baru tidak boleh tumpang tindih dengan alamat atau prefiks rute jaringan lain, jika tidak mengembalikan `Conflict`; deklarasi yang ditolak tidak akan diterapkan sebagian.

Perubahan prefiks alamat akan ditulis ulang bersama rute yang mem-pin-nya, sehingga sumber pilihan pulih setelah alamat dipasang kembali; saat alamat dihapus secara permanen, rute yang mem-pin alamat tersebut di jaringan itu akan menghapus sumber pilihannya.

### Delta Minimal dan Perbaikan Kegagalan

`MuxDelta` hanya membawa entri yang benar-benar berubah: penambahan/penghapusan alamat, penambahan/penghapusan rute, MTU minimum baru, atau penanda “jaringan terakhir yang mendeklarasikan MTU telah pergi”.

`ClaimTable::sync_ctl` memutar ulang delta ke handle perangkat sinkron; parameter ketiga adalah MTU saat perangkat dibuka: MTU tersebut dipakai untuk memulihkan ketika jaringan terakhir yang mendeklarasikan MTU pergi.

- Sebelum pemutaran ulang, validasi bahwa delta masih sesuai dengan tabel saat ini, termasuk MTU bersama. Jika selama periode itu deklarasi baru menghasilkan delta, delta lama mengembalikan `Superseded` dan tidak akan mengembalikan perangkat ke keadaan lama.
- Alamat dan rute diterapkan terlebih dahulu, MTU dikirim terakhir; saat perangkat menolak suatu MTU, alamat dan rute dalam delta yang sama tidak ikut tertahan.
- Penghapusan dilakukan sebelum penambahan, sehingga alamat tidak sempat muncul dua kali; entri yang sudah cocok di perangkat dilewati, sehingga memutar ulang delta yang sama bersifat idempoten.
- Penghapusan alamat akan menghapus sumber pilihan rute yang mem-pin-nya, jadi snapshot rute dibaca setelah fase alamat, agar penambahan berikutnya dapat menulis ulang baris tersebut.

Kegagalan pada langkah mana pun akan menandai tabel sebagai perlu diperbaiki. Perubahan deklarasi berikutnya akan melaporkan ulang semua entri saat ini dan menyelesaikan penghapusan yang belum selesai dari delta yang gagal; jika tidak, alamat atau rute dari jaringan yang sudah dilepas akan tertinggal secara permanen di perangkat.

`ClaimTable::submit` mengirimkan melalui `CtlSink` asinkron, menggunakan kembali validasi kesegaran dan pencatatan kegagalan yang sama. `MuxDelta::submit` adalah pintu masuk pengiriman mentah tanpa tabel yang tersedia: ia tidak dapat membandingkan snapshot perangkat atau memvalidasi apakah delta masih mutakhir, dan hanya cocok untuk tempat yang tidak memiliki akses ke `ClaimTable`.

### Pemisahan Aliran Tanpa Kunci

`MuxRouter` membangun bucket hash berdasarkan panjang prefiks, lalu mencari dari prefiks terpanjang ke terpendek; jika alamat sumber aliran yang sama tidak berada dalam prefiks tujuan, alamat itu juga harus termasuk jaringan yang cocok.

Jalur kirim dan terima tidak mengambil kunci, tidak menyentuh variabel atomik, tidak melakukan alokasi heap per paket, dan tidak melewati batch penampung perantara:

- `dispatch_rx` memilih jaringan berdasarkan alamat tujuan, memvalidasi kepemilikan alamat sumber, menulis `PktMeta::net_id`, lalu meneruskannya ke callback dalam urutan semula.
- `collect_tx` hanya memvalidasi bahwa alamat tujuan termasuk jaringan pengirim. Jaringan virtual adalah kode dalam proses yang sama yang memegang handle perangkat, sehingga pemalsuan alamat sumber bukan batas yang dapat dijaga lapisan ini; hanya memeriksa tujuan juga memungkinkan jaringan menggunakan alamat sumber link-local secara sah.

`FlowCache` menggunakan pasangan alamat `itun_pkt::FlowKey` sebagai kunci, memilih set dengan `addr_hash`, memakai asosiatif set 4 arah, dengan batas tetap `FLOW_CACHE_LIMIT` (4096 entri); entri kedaluwarsa setelah tidak digunakan selama `FLOW_TTL_SEC` (180 detik). Tipe ini didefinisikan oleh `itun_pkt`; `itun_mux` tidak lagi mengekspor tipe dengan nama yang sama. Pengosongan seluruh tabel diselesaikan dalam waktu konstan melalui nomor generasi, tanpa menyentuh heap.

Hot reload yang tidak mengubah daftar prefiks (misalnya hanya menyesuaikan MTU) mempertahankan cache aliran; perubahan prefiks apa pun akan mengosongkan cache, karena jaringan dalam cache mungkin tidak lagi memiliki alamat tujuan yang mem-pin-nya.

### Fasad

`Mux` memegang `ClaimTable` dan `MuxRouter` sekaligus. Satu perubahan deklarasi akan memperbarui tabel kontrol, prefiks rute, dan delta secara bersamaan, sehingga menghindari hanya memperbarui tabel tetapi lupa rute, yang menyebabkan lalu lintas tetap dikirim ke jaringan yang sudah dilepas.

Kedua objek juga tetap dapat digunakan secara independen: saat bidang kendali dan bidang data perlu dijalankan dari inti berbeda, cukup kombinasikan `ClaimTable` dan `MuxRouter` secara langsung.

## Penggunaan

Alur berikut sama dengan `examples/claim_router.rs`: deklarasikan dua prefiks yang tidak tumpang tindih, validasi bahwa deklarasi yang berkonflik ditolak, lalu teruskan paket ke jaringan yang sesuai berdasarkan prefiks tujuan.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Membangun paket IPv6/UDP; pemisahan aliran hanya membaca alamat, tidak memvalidasi checksum lapisan transport.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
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

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} alamat +{} rute; net_b +{} alamat +{} rute; MTU berlaku={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Satu alamat atau rute hanya boleh dimiliki satu jaringan; deklarasi yang tumpang tindih ditolak sebelum diterapkan.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Rute ke {net:?}, payload {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Saat menerapkan delta ke perangkat, gunakan handle sinkron:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Parameter ketiga adalah MTU saat perangkat dibuka; dipakai untuk memulihkan saat deklarasi MTU terakhir pergi.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Antarmuka

### `ClaimTable::upsert`

Mengganti deklarasi lengkap suatu jaringan dan mengembalikan delta minimal. Jika validasi gagal, tabel dan perangkat tidak berubah.

### `ClaimTable::add_addr` / `del_addr`

Menambah atau menghapus satu alamat pada deklarasi yang ada dan mengembalikan delta. Jika alamat sudah ada dalam deklarasi atau sudah tidak ada, mengembalikan delta kosong tanpa menghasilkan panggilan sistem.

### `ClaimTable::add_route` / `del_route`

Menambah atau menghapus satu rute pada deklarasi yang ada dan mengembalikan delta. Rute dinormalisasi berdasarkan alamat jaringan terlebih dahulu sebelum dibandingkan.

### `ClaimTable::remove`

Melepas suatu jaringan dan mengembalikan semua alamat dan rute yang dibebaskannya.

### `ClaimTable::claim` / `effective_mtu`

Membaca deklarasi terkini suatu jaringan, serta MTU minimum dari semua deklarasi jaringan yang terpasang.

### `ClaimTable::sync_ctl`

Memutar ulang delta ke `TunCtl`. Periksa kesegaran terlebih dahulu; jika gagal, catat status perlu diperbaiki; MTU dikirim terakhir.

### `ClaimTable::submit`

Mengirim delta secara asinkron melalui `CtlSink`; validasi dan pencatatan kegagalan sama dengan `sync_ctl`.

### `MuxDelta::is_empty`

Menentukan apakah delta tidak memuat operasi perangkat apa pun.

### `MuxDelta::submit`

Mengirim delta secara langsung saat tidak ada `ClaimTable`: hapus dulu, tambahkan, lalu MTU. Kesegaran tidak dapat divalidasi; pengiriman ulang hanya mengandalkan sifat idempoten operasi perangkat untuk konvergen.

### `MuxRouter::upsert`

Memasang atau mengganti prefiks tujuan yang dimiliki suatu jaringan. Daftar prefiks dinormalisasi terlebih dahulu sebelum dibandingkan; bucket hanya dibangun ulang dan cache aliran dikosongkan jika daftar berubah.

### `MuxRouter::remove`

Melepas jaringan dan mengosongkan aliran yang di-pin.

### `MuxRouter::dispatch_rx`

Mencocokkan prefiks terpanjang alamat tujuan, memvalidasi kepemilikan alamat sumber, menulis `net_id`, lalu meneruskan ke callback. Paket yang tidak cocok atau yang alamat sumbernya bukan milik jaringan tersebut akan dibuang.

### `MuxRouter::collect_tx`

Menggabungkan paket yang alamat tujuannya termasuk `net` ke batch keluaran antarmuka jaringan dan menulis `net_id`; paket lainnya dibuang.

### `MuxRouter::flow_len`

Mengembalikan jumlah aliran yang saat ini di-pin, untuk mengamati fluktuasi cache.

### `FlowCache::get` / `insert`

Antarmuka publik untuk kueri dan penulisan cache, dengan tipe kunci berasal dari `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Kunci yang hanya berisi pasangan alamat; bidang lainnya adalah implementasi internal itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` tidak menyegarkan timestamp; `insert` menimpa entri kedaluwarsa atau entri tertua saat set penuh.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` memperbarui tabel deklarasi dan prefiks rute secara bersamaan; jika ditolak, kedua bagian tidak berubah.

## Dependensi

- [itun_trait](https://crates.io/crates/itun_trait): alamat, rute, `TunCtl`, `CtlSink`, dan `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): parsing IPv6, batch paket, dan kunci cache aliran `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash tabel prefiks dan cache aliran.
- [coarsetime](https://crates.io/crates/coarsetime): jam berbutir kasar untuk cache aliran.

## Rincian Evaluasi Kinerja

${ ./bench/detail.md }

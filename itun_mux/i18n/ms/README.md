# itun_mux

Membenarkan beberapa rangkaian maya bebas untuk menggunakan semula satu peranti TUN yang sama.

Satah kawalan terlebih dahulu membuktikan alamat dan prefiks laluan setiap rangkaian tidak bertindih, kemudian mampatkan setiap perubahan menjadi increment minimum; satah data mencabangkan mengikut padanan prefiks terpanjang alamat tujuan dan menggunakan cache aliran berbatas untuk mengikat aliran yang telah disahkan kepada rangkaian yang sepadan.

Sesuai untuk senario menjalankan beberapa rangkaian overlay pada hos yang sama sambil berkongsi satu kad rangkaian maya dan satu set gelung hantar terima terikat teras untuk semua trafik.

## Penilaian Prestasi

${ ./bench.md }

## Keupayaan Teras

### Pernyataan Mutually Exclusive

`MuxClaim` menerangkan alamat tempatan, laluan, dan MTU yang akan diduduki oleh satu rangkaian. Kedua-dua senarai diproses sebagai set: disusun, digabungkan duplikat, kemudian dibandingkan; urutan yang diberikan oleh pempanggil tidak mempengaruhi increment.

Dalam satu pernyataan yang sama, hanya prefiks terlebag bagi alamat yang sama dipertahankan, dan hanya metrik terendah bagi prefiks tujuan yang sama dipertahankan; ini sepadan dengan entri yang akhirnya dipertahankan oleh teras.

`ClaimTable::upsert` melakukan semua pengesahan terlebih dahulu, kemudian menyerahkan secara sekali:

- Alamat mesti boleh dinyatakan; alamat tempatan pautan, multicast, loopback, dan tidak dispesifikasikan mengembalikan `NotSupported`.
- Sumber utama laluan mesti tergolong dalam alamat rangkaian ini, sebaliknya mengembalikan `Conflict`. Teras akan melonggarkan sumber utama laluan apabila alamat hilang; pembuangan alamat tersebut oleh rangkaian lain akan menjadikan pernyataan ini sentiasa mendahului peranti, dan tiada increment susulan yang dapat membaikinya.
- Pernyataan baharu tidak boleh bertindih dengan alamat dan prefiks laluan rangkaian lain, sebaliknya mengembalikan `Conflict`; pernyataan yang ditolak tidak akan dihantar separuh jalan.

Pertukaran prefiks alamat akan menulis semula bersama laluan yang diikat kepadanya, supaya sumber utama pulih selepas alamat dipasang semula; apabila alamat dibuang secara kekal, laluan rangkaian tersebut yang diikat kepadanya akan mengosongkan sumber utama.

### Increment Minimum dan Pemulihan Kegagalan

`MuxDelta` hanya membawa entri yang benar-benar berubah: penambahan/pengurangan alamat, penambahan/pengurangan laluan, MTU minimum baharu, atau penanda "rangkaian terakhir yang menyatakan MTU telah keluar".

`ClaimTable::sync_ctl` memulakan semula increment pada pemegang peranti sinkron; parameter ketiga ialah MTU semasa peranti dibuka: digunakan untuk memulihkan apabila rangkaian terakhir yang menyatakan MTU keluar.

- Sebelum memulakan semula, increment disahkan masih sepadan dengan jadual semasa, termasuk MTU dikongsi. Sekiranya pernyataan baharu telah menghasilkan increment dalam tempoh tersebut, increment lama mengembalikan `Superseded`, dan tidak akan menolak peranti kembali ke keadaan lama.
- Alamat dan laluan dilaksanakan dahulu, MTU dihantar terakhir; apabila peranti menolak sesuatu MTU, alamat dan laluan dalam increment yang sama tidak terjejas.
- Penghapusan didahulukan daripada penambahan, supaya alamat tidak muncul dua kali buat sementara; entri yang sudah dipadankan oleh peranti dilewati, oleh itu memulakan semula increment yang sama adalah idempoten.
- Penghapusan alamat akan mengosongkan sumber utama laluan yang diikat, maka snapshot laluan dibaca selepas fasa alamat, supaya penambahan susulan boleh menulis semula baris tersebut.

Kegagalan pada mana-mana langkah akan menanda jadual sebagai perlu pemulihan. Perubahan pernyataan seterusnya akan menghantar semula semua entri semasa dan melengkapkan penghapusan yang belum selesai daripada increment yang gagal; jika tidak, alamat atau laluan rangkaian yang telah dikeluarkan akan kekal di peranti secara kekal.

`ClaimTable::submit` menghantar melalui `CtlSink` secara async, menggunakan semula set pengesahan kesegaran dan akaun kegagalan yang sama. `MuxDelta::submit` ialah laluan hantaran terdedah tanpa jadual: ia tidak dapat membandingkan snapshot peranti atau mengesahkan increment masih semasa, hanya sesuai untuk lokasi yang tidak dapat mengakses `ClaimTable`.

### Pengagihan Trafik Tanpa Kunci

`MuxRouter` membina bucket hash mengikut panjang prefiks, memintanya dari prefiks terpanjang ke terpendek; bagi satu aliran, alamat sumber jika tidak berada dalam prefiks tujuan, mestilah tergolong dalam rangkaian yang dipadankan.

Lintasan hantar dan terima tidak mengambil kunci, tidak menyentuh pemboleh ubah atomik, tidak melakukan alokasi heap per-pakej, dan tidak melalui batch sementara perantara:

- `dispatch_rx` memilih rangkaian mengikut alamat tujuan, mengesahkan pemilikan alamat sumber, menulis `PktMeta::net_id`, kemudian menyerahkan kepada callback mengikut urutan asal.
- `collect_tx` hanya mengesahkan alamat tujuan tergolong dalam rangkaian penghantar. Rangkaian maya ialah kod proses yang sama yang memegang pemegang peranti, penipuan alamat sumber bukan sempadan yang boleh dijaga pada lapisan ini; semakan tujuan sahaja juga membolehkan rangkaian menggunakan alamat sumber tempatan pautan secara sah.

`FlowCache` menggunakan pasangan alamat `itun_pkt::FlowKey` sebagai kunci, menggunakan `addr_hash` untuk memilih kumpulan, menggunakan seteru 4-laluan set-associative, had tetap `FLOW_CACHE_LIMIT` (4096 entri), entri tamat tempoh selepas `FLOW_TTL_SEC` (180 saat) tidak digunakan. Jenis ditakrifkan oleh `itun_pkt`, `itun_mux` tidak lagi mengeksport jenis dengan nama sama. Pengosongan seluruh jadual selesai dalam masa pemalar melalui nombor generasi, tidak menyentuh heap.

Kemas kini hot tanpa perubahan senarai prefiks (contohnya hanya melaraskan MTU) mengekalkan cache aliran; sebarang perubahan prefiks akan mengosongkan cache, kerana rangkaian dalam cache mungkin sudah tidak memiliki alamat tujuan yang diikat kepadanya.

### Facade

`Mux` memegang `ClaimTable` dan `MuxRouter` serentak. Satu perubahan pernyataan akan mengemas kini jadual kawalan, prefiks laluan dan increment serentak, elak hanya mengemas kini jadual tetapi lupa laluan, menyebabkan trafik terus dihantar kepada rangkaian yang telah dikeluarkan.

Kedua-dua objek masih boleh digunakan secara bebas: apabila perlu memacu satah kawalan dan satah data dari teras yang berbeza, gabungkan `ClaimTable` dan `MuxRouter` secara langsung.

## Penggunaan

Aliran di bawah sepadan dengan `examples/claim_router.rs`: nyatakan dua prefiks yang tidak bertindih, sahkan pernyataan konflik ditolak, kemudian hantar pakej mengikut prefiks tujuan kepada rangkaian yang sepadan.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Membina satu pakej IPv6/UDP; pengagihan hanya membaca alamat, tidak mengesahkan checksum lapisan pemindahan.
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
    "net_a +{} alamat +{} laluan；net_b +{} alamat +{} laluan；MTU berkesan={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Satu alamat atau laluan hanya boleh tergolong dalam satu rangkaian, pernyataan bertindih ditolak sebelum dilaksanakan.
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
    println!("Laluan ke {net:?}, muatan {} bait", pkt.payload().len());
  });
  Ok(())
}
```

Apabila menghantar increment kepada peranti, gunakan pemegang sinkron:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Parameter ketiga ialah MTU semasa peranti dibuka, digunakan untuk memulihkan apabila pernyataan MTU terakhir keluar.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Antara Muka

### `ClaimTable::upsert`

Menggantikan pernyataan lengkap suatu rangkaian dan mengembalikan increment minimum. Apabila pengesahan gagal, jadual dan peranti tidak berubah.

### `ClaimTable::add_addr` / `del_addr`

Menambah atau membuang satu alamat pada pernyataan sedia ada dan mengembalikan increment. Apabila alamat sudah dalam pernyataan atau sudah tidak wujud, increment kosong dikembalikan, tiada panggilan sistem dijana.

### `ClaimTable::add_route` / `del_route`

Menambah atau membuang satu laluan pada pernyataan sedia ada dan mengembalikan increment. Laluan dinormalkan mengikut alamat rangkaian dahulu, kemudian terlibat dalam perbandingan.

### `ClaimTable::remove`

Mengeluarkan satu rangkaian, mengembalikan semua alamat dan laluan yang dibebaskan.

### `ClaimTable::claim` / `effective_mtu`

Membaca pernyataan semasa suatu rangkaian, dan MTU minimum daripada semua pernyataan rangkaian yang dipasang.

### `ClaimTable::sync_ctl`

Memulakan semula increment pada `TunCtl`. Semak kesegaran dahulu, rekod keadaan perlu pemulihan apabila gagal; MTU dihantar terakhir.

### `ClaimTable::submit`

Menghantar increment melalui `CtlSink` secara async, pengesahan dan akaun kegagalan sama dengan `sync_ctl`.

### `MuxDelta::is_empty`

Menentukan sama ada increment tidak mengandungi sebarang operasi peranti.

### `MuxDelta::submit`

Menghantar increment secara langsung tanpa `ClaimTable`: hapus dahulu, tambah kemudian, MTU terakhir. Tidak dapat mengesahkan kesegaran, penghantaran berulang hanya bergantung pada keidempoten operasi peranti untuk konvergensi.

### `MuxRouter::upsert`

Memasang atau menggantikan prefiks tujuan yang dimiliki oleh suatu rangkaian. Senarai prefiks dinormalkan kemudian dibandingkan; hanya perubahan senarai akan membina semula bucket dan mengosongkan cache aliran.

### `MuxRouter::remove`

Mengeluarkan rangkaian dan mengosongkan aliran yang diikat.

### `MuxRouter::dispatch_rx`

Padanan prefiks terpanjang alamat tujuan, sahkan pemilikan alamat sumber, tulis `net_id` kemudian serahkan kepada callback. Pakej yang tidak sepadan atau sumber tidak tergolong dalam rangkaian tersebut dibuang.

### `MuxRouter::collect_tx`

Gabungkan pakej yang alamat tujuannya tergolong dalam `net` ke batch output kad rangkaian, tulis `net_id`; pakej lain dibuang.

### `MuxRouter::flow_len`

Mengembalikan bilangan aliran yang diikat semasa, untuk memerhati kegelisahan cache.

### `FlowCache::get` / `insert`

Antara muka carian dan tulisan cache yang terbuka, jenis kunci daripada `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Kunci hanya mengandungi pasangan alamat; medan lain adalah implementasi dalaman itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` tidak membaiki cap masa, `insert` menggantikan entri tamat tempoh atau entri paling lama apabila kumpulan penuh.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` mengemas kini jadual pernyataan dan prefiks laluan serentak; apabila ditolak, kedua-dua bahagian tidak berubah.

## Ketergantungan

- [itun_trait](https://crates.io/crates/itun_trait): alamat, laluan, `TunCtl`, `CtlSink` dan `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): analisis IPv6, batch pakej dan kunci cache aliran `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash jadual prefiks dan cache aliran.
- [coarsetime](https://crates.io/crates/coarsetime): jam butiran kasar untuk cache aliran.

## Butiran Penilaian Prestasi

${ ./bench/detail.md }

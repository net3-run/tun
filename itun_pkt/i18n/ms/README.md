# itun_pkt

Enjin pak, tafsiran header, penapisan hingar, checksum dan GRO/GSO untuk kad rangkaian maya IPv6 tulen.

Backend platform menggunakannya untuk mengendalikan penerimaan dan penghantaran pak, rangkaian maya menggunakannya untuk melaksanakan pengpakkisan dan penyegmen; kedua-dua pihak berkongsi geometri buffer yang sama, mengelakkan pemindahan atau pengosongan muatan pada laluan panas.

Pool memori teras tunggal berdasarkan [hio_buf](https://crates.io/crates/hio_buf), dibahagikan mengikut gred blok selaran palar.

## Penilaian Prestasi

${ ./bench.md }

## Keupayaan Teras

### Buffer Sifar-Kosong

`PktPool` mempersempit `hio_buf::BufPool` kepada empat gred saiz yang diperlukan oleh pak, melengkapkan permohonan dalam satu `alloc_one`.

`PktBuf` merekodkan titik permulaan muatan, panjang dan julat telah diinisialisasi `init_lo..init_hi`. Blok baharu tidak dikosongkan, hanya apabila API mesti mendedahkan bait belum diinisialisasi sebagai `&[u8]` sempadan yang berkenaan dilengkapi, maka laluan penerimaan pak boleh sama sekali tidak menghasilkan aliran pengosongan.

Rizab kepala dan ekor adalah offset pointer: penyuntingan `push_head` / `pull_head`, `push_tail` / `pull_tail` tidak memindahkan muatan, `spare_head_mut` dan `spare_tail_mut` menulis terus ke kawasan rizab sebelum dihantar.

Rizab kepala lalai 128 bait, rizab ekor 32 bait, satu kumpulan pramengagihkan 64 slot. `block_byte` mengembalikan saiz blok pool yang dicapai oleh geometri diberi, `block_cap` mengembalikan keupayaan muatan blok yang sama setelah ditolak rizab kepala-ekor, `cfg_fits_block` menilai sama ada geometri penerimaan muat dalam blok pool maksimum (termasuk header IPv6 panjang tetap), `max_block_byte` memberikan had atas blok pool.

### Tafsiran dan Penapisan

`Ipv6View::parse` melakukan semakan sempadan sekali pada header IPv6 panjang tetap, dan memotong pandangan mengikut panjang muatan yang diisytiharkan dalam header; apabila versi bukan 6 atau panjang diisytihar melebihi buffer, mengembalikan `None`.

`flow_hash` hanya menghash medan yang tidak berubah mengikut pak individu: label aliran, alamat sumber/tujuan, header seterusnya, dan port TCP/UDP/SCTP yang mengikuti terus header panjang tetap. Panjang muatan, kelas aliran dan bilangan lompatan tidak disertakan, maka pek data berbeza saiz dalam aliran yang sama masuk ke gbari yang sama.

Pembacaan port memerlukan header lapisan penulisan mengikuti terus header panjang tetap; dengan header lanjutan, `src_port` dan `dst_port` mengembalikan `None`, tiada pelayaran header.

`should_keep` menapis berdasarkan alamat tujuan sahaja, kerana alamat tujuan menentukan sama ada pak dihantar ke mesin ini. `FilterCfg::strict` membuang `fe80::/10` dan `ff00::/8` serentak; pak bukan IPv6 sentiasa dibuang.

### Identiti Aliran

`FlowKey` ialah identiti aliran yang dikongsi antara GRO dan mux. `FlowKey::new(src, dst)` membina kunci yang hanya mengandungi pasangan alamat menggunakan dua alamat `u128`, `addr_hash` mengembalikan hash pasangan alamat, kach aliran mux menggunakannya untuk memilih kumpulan. Medan ini merupakan pelaksanaan dalaman, tidak masuk dalam antaramuka awam.

### Checksum

Pelaksanaan checksum mengikut RFC 1071 mengira jumlah menggunakan perkataan 32 bit dalam susunan enjin asli di 8 saluran `u64` sejajar, kemudian dilipat kepada 16 bit, mengelakkan rantai kebergantungan panjang dan memudahkan vektoran automatik.

- `inet_csum` menambah sebahagian bait ke jumlah awal yang diberikan oleh pemanggil.
- `ipv6_pseudo_sum` menambah pseudo-header IPv6; `compute_partial_csum` mengembalikan jumlah separa yang boleh terus dikira oleh peranti offload.
- `fill_l4_csum` menerima pak TCP/UDP IPv6 panjang tetap, mengosongkan medan checksum di tempat dan menulis nilai penuh; jika header terpotong, medan panjang bercanggah atau protokol tidak disokong, mengembalikan `false` dan tidak mengubah pak.
- Apabila hasil pengiraan ialah 0, tulis `0xffff`, mengelakkan pihak lawan mentafsir medan sifar sebagai "checksum tidak diaktifkan".

### Penggabungan Penerimaan

`GroTable::coalesce` menggabungkan segmen aliran yang sama secara linear mengikut enam-tuple (termasuk `NetId`) dalam satu kumpulan, mengekalkan urutan asal pak yang masih hidup dan mengembalikan bilangan yang telah digabungkan.

Hanya segmen TCP ACK dengan data digabungkan; jabat tangan, pemutusan rangkaian dan segmen dengan bendera lain tidak disertakan. UDP lalai tidak digabungkan, `coalesce_with(batch, true)` mengaktifkannya, untuk laluan penghantaran yang telah menegosiasi offload penyegmen UDP.

Penggabungan mematuhi had panjang muatan 16 bit IPv6 dan had blok pool: apabila melebihi had, penggabungan semasa berakhir, segmen seterusnya menjadi kepala penggabungan baharu. Setiap penggabungan yang diubah hanya mengira semula checksum lapisan penulisan sekali pada akhir kumpulan, pak yang tidak diubah mengekalkan checksum asal.

`UDP_GSO_SEG_MAX` ialah had segmen yang diterima oleh teras dalam satu super-pak UDP GSO (teras lama ialah 64), penggabungan sisi penghantaran tidak harus melampauinya.

### Penyegmen Penghantaran

`gso_split` memotong satu super-pak TCP/UDP mengikut `PktMeta::gso_size` dan menambah ke kumpulan output, segmen terakhir mengambil bait baki; setiap segmen mewarisi `net_id` dan `flow_hash` pak sumber dan membersihkan deskriptor GSO. `gso_split_with` membenarkan menetapkan rizab kepala-ekor setiap segmen, untuk gbari melaksanakan komitmen geometri miliknya.

`GSO_SEG_MAX` mengehadkan bilangan segmen yang dibuka dalam satu kali, mengelakkan `gso_size` yang sangat kecil mengembangkan satu pak menjadi berpuluh ribu agihan. Super-pak muatan sifar masih menghasilkan satu pak biasa. Segmen TCP akan meningkatkan nombor jajar dan hanya menyimpan `FIN`/`PSH` pada segmen terakhir; segmen pertama menyimpan `CWR`.

Apabila penyegmen gagal, segmen terdahulu yang telah ditambah ke kumpulan output masih wujud, pemanggil mesti mengembalikan atau membuang kumpulan itu, tidak boleh mengeluarkan barang separuh siap.

`wire_ready` menulis semula keseluruhan kumpulan kepada bentuk yang boleh dihantar terus tanpa peranti offload: super-pak diganti dengan segmen mengikut urutan asal, checksum yang perlu dilengkapi selesai di tempat. Pak yang tidak boleh ditulis semula dibuang dari kumpulan, bukannya membiarkan seluruh pusingan gagal, kerana setiap pak yang tinggal mesti boleh dikeluarkan apa adanya. Apabila tiada pak offload dalam kumpulan, hanya satu semakan deskriptor dilakukan, tidak menyentuh data.

### Alat Ujian

Ciri `test-util` menyediakan pembina pak `udp6`, `udp6_flow`, `tcp6` dengan checksum yang betul, serta `echo_swap` yang menukar alamat dan port serta mengira semula checksum, untuk dikongsi oleh ujian, contoh dan sukit penanda aras.

## Penggunaan

Aliran di bawah sepadan dengan `examples/pkt_pool.rs`: mengagihkan satu pak dari pool, menulis muatan IPv6/UDP, menafsir header, kemudian melengkapkan checksum.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("Bukan pak IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Medan checksum asalnya sifar, fill_l4_csum akan melengkapkannya di tempat.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Pangiraan checksum gagal".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Antaramuka

### `PktPool::alloc_one`

Memilih gred saiz terkecil yang tersedia mengikut `headroom + tailroom + cap` dan mengagihkan satu pak kosong. Apabila kesemuanya sifar, pelimpahan penambahan atau tiada gred yang muat, mengembalikan `NoSpace`. Gred saiz mungkin lebih besar daripada permintaan, baki digabungkan ke rizab ekor.

### `PktBuf::rx_buf_mut`

Mengembalikan tetingkap boleh tulis dari `head - prefix` ke hujung blok, bait mengekalkan status "mungkin belum diinisialisasi". Backend meletakkan pointer baca teras terus ke tetingkap ini, tanpa mengosongkan dahulu.

### `PktBuf::commit_rx`

Selepas panggilan penerimaan kembali, menghantar `total` bait yang sebenarnya ditulis sebagai muatan dan menggerakkan titik permulaan ke hadapan `prefix`. Ini adalah kaedah `unsafe`: apabila mengembalikan `true`, teras mesti sudah menginisialisasi `total` bait pertama tetingkap tersebut.

### `PktBuf::put_payload`

Menambahkan sebahagian bait ke hujung muatan, menulis terus ke kawasan sasaran tanpa mengosongkan terlebih dahulu. Ruang tidak mencukupi mengembalikan `false`, pak tidak berubah.

### `PktBatch`

`new` pramengagihkan satu kumpulan slot, `with_capacity` menetapkan keupayaan sendiri; `drain` dan `drain_prefix` mengekalkan vektor asas dan mengosongkan elemen; `retain` mengekalkan pak yang memenuhi syarat di tempat. Kumpulan juga melaksanakan `TunBatch`, maka `alloc_one` boleh mengagihkan terus dari pool induknya.

### `Ipv6View::parse`

Menafsir header IPv6 panjang tetap dan mengesahkan panjang muatan yang diisytiharkan. Pandangan yang dikembalikan meminjam prifiks pak, baca/tulis seterusnya patut mengakhiri pinjaman secepat mungkin.

### `Ipv6View::should_keep`

Menilai sama ada dipertahankan berdasarkan alamat tujuan. Setara dengan `should_keep(pkt, cfg)` bebas, yang terakhir hanyalah gabungan tafsiran dan penilaian.

### `Ipv6View::flow_hash`

Mengembalikan hash aliran, untuk memilih gbari dan mengekalkan keakraban aliran. Header lanjutan tidak menghasilkan ralat, hanya bahagian port dianggap tidak boleh dibaca.

### `FlowKey`

Identiti aliran yang dikongsi antara GRO dan mux. `FlowKey::new(src, dst)` membina kunci yang hanya mengandungi pasangan alamat menggunakan dua alamat `u128`, `addr_hash` mengembalikan hash pasangan alamat, untuk kach aliran mux mengelompokkan ke dalam bucket. Medan ini merupakan pelaksanaan dalaman, tidak termasuk dalam antaramuka awam.

### `fill_l4_csum`

Melengkapkan checksum untuk pak TCP/UDP IPv6 panjang tetap. Hanya menerima header lapisan penulisan yang dapat dikesodokkan sepenuhnya oleh crate ini; protokol lain atau pak cacat bentuk mengembalikan `false`.

### `GroTable::coalesce`

Menggabungkan di tempat dan mengembalikan bilangan gabungan. `coalesce_with(batch, udp)` mengawal sama ada UDP digabungkan; laluan penghantaran yang belum menegosiasi offload penyegmen UDP patut menghantar `false`.

### `gso_split` / `gso_split_with`

Memotong super-pak mengikut deskriptor dan menambah ke kumpulan output. Lalai menggunakan rizab 128/32 bait; apabila gbari berjanji geometri lain, gunakan `gso_split_with`.

### `GSO_SEG_MAX`

Had segmen yang dibuka dalam satu `gso_split`, ditetapkan 2048.

### `wire_ready`

Menulis semula semua pak dalam kumpulan yang mempunyai GSO atau checksum yang perlu dilengkapi kepada pak biasa yang boleh dikeluarkan terus. Apabila tiada pak offload, kos hanya satu semakan deskriptor per pak.

### Fungsi Pembantu Checksum

- `inet_csum(data, initial)`: menambah sebahagian bait mengikut RFC 1071 ke jumlah awal 64 bit pemanggil.
- `csum_fold(acc)`: melipat pengumpul 64 bit kepada jumlah pelengkap satu 16 bit.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: jumlah separa pseudo-header IPv6.
- `compute_partial_csum(...)`: mengembalikan benih checksum yang boleh terus dikira oleh peranti offload.

### Pemalar Protokol

`IPV6_HDR_LEN` ialah 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` masing-masing 6, 17, 58, untuk digunakan dalam pembinaan pak dan penilaian tafsiran.

### Fungsi Pembantu Geometri dan Penapisan

- `block_byte(headroom, tailroom, mtu)`: mengembalikan bilangan bait blok pool yang dicapai oleh geometri tersebut, `None` apabila tidak muat.
- `block_cap(headroom, tailroom, mtu)`: mengembalikan keupayaan muatan blok pool tersebut setelah ditolak rizab kepala-ekor, `None` apabila tidak muat.
- `cfg_fits_block(headroom, tailroom, mtu)`: menilai sama ada geometri penerimaan muat dalam blok pool maksimum, termasuk header IPv6 panjang tetap.
- `max_block_byte()`: had atas blok pool.
- `should_keep(pkt, cfg)`: menafsir dan menilai sama ada satu pak patut dipertahankan; `FilterCfg::strict()` membuang alamat tujuan setempat rantaian dan siaran kelompok.

### Pembina Pak Ujian

Ciri `test-util` mengekspor `udp6`, `udp6_flow`, `tcp6` dan `echo_swap`. Ia menghasilkan pak dengan checksum yang betul, untuk digunakan semula dalam ujian, contoh dan sukit penanda aras, tidak termasuk dalam binaan pelancaran.

## Ketergantungan

- [itun_trait](https://crates.io/crates/itun_trait): kontrak pak dan kumpulan, `PktMeta` dan `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pool blok selaras palar dan pembahagian gred saiz.
- [ihash](https://crates.io/crates/ihash): hash aliran.

## Butiran Penilaian Prestasi

${ ./bench/detail.md }

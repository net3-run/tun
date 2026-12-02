# itun_trait

Lapisan kontrak satah data dan satah kawalan untuk antara muka rangkaian maya IPv6 tulen.

Backend platform, enjin pemprosesan paket dan rangkaian maya lapisan atas hanya bergantung pada jenis dan trait yang ditakrifkan di sini. Oleh itu, setiap lapisan hanya perlu dilaksanakan sekali, tanpa perlu mengetahui sama ada lapisan bawahnya ialah Linux TUN, macOS `utun`, Wintun atau peranti simulasi dalam ingatan.

Crate ini tidak memegang peranti, penimbal atau runtime, dan tidak menetapkan cara rangkaian maya menentukan alamat rakan setara.

Semua kaedah asinkron mengembalikan `impl Future` bogel dengan senarai tangkapan `use<..>` eksplisit, tanpa `dyn`, future berkotak atau kekangan `Send`: runtime memperuntukkan teras secara eksklusif mengikut thread, dan future boleh mengekalkan pinjaman `!Send` sepanjang tempohnya.

## Keupayaan teras

### Paket dan batch sifar salinan

`TunPkt` memperuntukkan ruang boleh tulis sebelum dan selepas muatan: pengepala enkapsulasi, nonce AEAD dan tag pengesahan semuanya dibaca dan ditulis di tempatnya, tanpa memindahkan bait muatan.

`TunBatch` membawa paket mengikut tertib ketibaan dan menggunakan semula vektor asasnya; laluan hantar memanggil `alloc_one` secara langsung untuk mendapatkan peruntukan daripada pool yang memiliki batch, tanpa menyentuh pool itu sendiri.

### Baris gilir asinkron

`TunQueue` menyediakan penghantaran dan penerimaan secara batch. Penerimaan menambahkan paket pada batch yang diberikan oleh pemanggil dan mengembalikan bilangan paket baharu dalam panggilan tersebut; `Ok(0)` bermaksud tiada paket pada masa ini. Membatalkan future penerimaan mesti membiarkan batch seperti asal, kerana runtime akan memperlombakannya dengan isyarat penutupan.

Penghantaran mengembalikan bilangan entri di bahagian hadapan yang benar-benar digunakan oleh peranti, manakala entri selebihnya dikekalkan untuk pusingan berikutnya. Backend boleh menggabungkan paket daripada aliran yang sama, jadi bilangan ini mungkin lebih kecil daripada bilangan paket yang diberikan. Kegagalan penghantaran mungkin berlaku selepas sebahagian paket digunakan; pemanggil hanya boleh membuang keseluruhan batch dan tidak boleh mencuba semula, bagi mengelakkan paket dihantar ke rangkaian lebih daripada sekali.

### Satah kawalan

`TunCtl` ialah pemegang segerak pada teras peranti, `CtlSink` ialah antara muka penyerahan asinkron yang boleh dipegang oleh mana-mana teras, dan `CtlCmd` ialah set arahan yang dikongsi oleh kedua-duanya: menambah atau membuang alamat, menambah atau membuang laluan, menyegerakkan keseluruhan jadual dan melaraskan MTU.

- Setiap alamat hanya mengekalkan satu bentuk awalan; pembuangan berkuat kuasa berdasarkan identiti alamat, dan jika entri sudah tiada, operasi dianggap berjaya.
- Setiap awalan destinasi terurus hanya mengekalkan satu laluan; pembuangan berkuat kuasa berdasarkan identiti, dan jika laluan sudah tiada, operasi juga dianggap berjaya.
- Baris yang diwujudkan sendiri oleh sistem tidak akan dibuang oleh pembuangan yang diterbitkan daripada snapshot; penambahan dan pembuangan biasa juga tidak mengubah baris sistem.
- `sync_addr_li` dan `sync_route_li` ialah rekonsiliasi seluruh mesin: perbandingan dibuat berdasarkan alamat atau awalan destinasi, dan hanya perbezaan yang dikeluarkan. Jika alamat yang sama muncul berulang kali, bentuk penulisan terakhir akan digunakan; menukar awalan bermakna satu pembuangan diikuti satu penambahan.
- `norm_route` digunakan pada kedua-dua belah perbandingan laluan. Pelaksanaan lalai menopengkan awalan destinasi kepada alamat rangkaian dan menukar sumber pilihan yang tidak ditentukan kepada `None`; Linux turut menukar metric `0` kepada keutamaan lalai kernel `1024`, jadi `metric: 0` pada Linux bermaksud keutamaan lalai, bukan kad bebas. Pelaksanaan mesti idempoten dan memastikan `add_route`, `del_route` serta `route_li` menggunakan bentuk yang sama.

### Snapshot satah kawalan

`CtlCache` menyimpan alamat dan laluan yang telah dipasang pada sesebuah peranti, supaya `TunCtl::addr_li` dan `TunCtl::route_li` tidak perlu membaca kernel setiap kali.

Ia hanya mengekalkan snapshot dan peraturan identiti; panggilan sistem, idempotensi berkaitan errno dan bentuk penormalan bagi setiap platform diserahkan kepada backend:

- Setiap alamat hanya mengekalkan satu bentuk awalan; pembuangan berkuat kuasa berdasarkan identiti alamat dan membuang semua bentuk awalan bagi alamat tersebut.
- Secara lalai, setiap awalan destinasi hanya mengekalkan satu laluan; laluan terurus Linux dibezakan mengikut awalan destinasi dan metric, manakala macOS, Windows dan peranti simulasi menyahpendua mengikut awalan destinasi.
- Apabila keseluruhan jadual kernel digunakan untuk menimpa snapshot, hanya entri yang benar-benar pendua akan dibuang; oleh itu, beberapa laluan dengan destinasi yang sama tetapi metric berbeza dalam kernel masih kelihatan sehingga backend membuang baris lama.
- Selepas alamat dibuang, hanya sumber pilihan laluan yang dipautkan pada alamat itu akan dikosongkan; baris laluan itu sendiri dikekalkan.

### Kitar hayat rangkaian maya

`Vnet` mentakrifkan empat peringkat: pemasangan, penerimaan paket, peninjauan penghantaran paket dan penanggalan. Pemegang kawalan diserahkan melalui setiap panggilan dan bukan disimpan dalam rangkaian; oleh itu, rangkaian tidak boleh memegang pemegang tersebut melebihi jangka hayat peranti.

Rizab pengepala, rizab pengaki dan MTU yang diisytiharkan oleh `VnetSpec` hanya boleh kurang daripada atau sama dengan nilai konfigurasi `TunCfg`. Geometri penimbal penerimaan ditentukan oleh peranti; `run_pinned` akan menolak pengisytiharan yang lebih besar sebelum peranti dibuka, manakala `serve_local` tidak mempunyai `TunCfg` untuk perbandingan, jadi pemanggil bertanggungjawab memastikannya.

### Deskripsi paket dan jenis alamat

`PktMeta` mempunyai saiz tetap tidak melebihi 16 bait dan membawa hash aliran, `NetId`, saiz segmen GSO, kedudukan checksum serta status. Paket GSO mempunyai tiga status: tiada offload dan checksum lengkap, tiada offload tetapi checksum belum dilengkapkan, dan offload segmentasi; apabila offload digunakan, slot checksum diterbitkan daripada jenis offload dan `needs_csum` bukan lagi penentu muktamad.

`Ipv6Cidr` mengekalkan bit hos semasa pembinaan, kerana pengisytiharan alamat perlu dihantar kepada kernel seperti asal; hanya `network` dan `Ipv6Route::masked` menganggap rangkaian yang telah ditopeng sebagai identiti. `is_claimable` hanya menyemak alamat dan menolak alamat pautan setempat, multicast, gelung balik dan tidak ditentukan; panjang awalan ditentukan oleh pemanggil, dan backend mengembalikan `NotSupported` secara seragam bagi pengisytiharan tersebut.

`pref_src` dalam `Ipv6Route` berkuat kuasa pada Linux dan macOS; baris pemajuan Windows tidak mempunyai medan ini, jadi ia hanya terlibat dalam perbezaan cache. `metric` berkuat kuasa pada Linux dan Windows; mesej laluan macOS tidak mempunyai medan ini, jadi ia juga hanya terlibat dalam perbezaan cache.

Nilai lalai `TunCfg` sudah boleh digunakan untuk membuka kad rangkaian IPv6 satu baris gilir secara langsung: MTU 1500, rizab pengepala 128 bait, rizab pengaki 32 bait, penapisan hingar pautan setempat dan multicast, serta `vnet_hdr` didayakan. Nama terhad kepada 15 bait dan hanya boleh mengandungi huruf, angka, `_`, `-` dan `.`, serta tidak boleh berakhir dengan noktah atau ruang.

## Pelaksanaan minimum

Laksanakan rangkaian yang hanya mengosongkan batch penerimaan, dan isytiharkan satu alamat semasa pemasangan:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Tulis alamat IPv6 maya semasa pemasangan; kegagalan akan menamatkan pelaksanaan ini.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batch akan digunakan semula, jadi rangkaian mesti menyalin paket sendiri jika mahu menyimpannya.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Apabila tiada paket menunggu untuk dihantar, kembalikan 0; laluan hantar akan menunggu peristiwa peranti seterusnya sebelum meninjau semula.
    Ok(0)
  }
}
```

## Antara muka

### `Vnet`

Satu-satunya titik masuk bagi kitar hayat rangkaian. `on_attach` dan `on_detach` berjaya secara lalai; `on_tun_rx` dan `poll_tun_tx` mesti dilaksanakan. Runtime akan meninjau penerimaan paket dan `poll_tun_tx` secara serentak. Jika penerimaan selesai dahulu, future penghantaran akan dibuang; oleh itu, rangkaian boleh memasukkan paket ke dalam batch lebih awal, tetapi setiap paket yang telah dimasukkan mesti boleh dihantar secara berasingan.

### `VnetSpec`

Mengisytiharkan rizab pengepala, rizab pengaki dan panjang paket maksimum yang diperlukan oleh rangkaian. Nilai lalai adalah sama dengan `TunCfg`.

### `TunQueue`

Baris gilir peranti. `recv_batch` hanya boleh dibatalkan semasa fasa menunggu paket; `send_batch` tidak menjamin keselamatan pembatalan dan hanya dibuang semasa peranti ditamatkan.

### `TunCtl`

Pemegang kawalan segerak. `apply_cmd` menyerahkan `CtlCmd` kepada kaedah yang berkaitan; `sync_addr_li` dan `sync_route_li` menyediakan rekonsiliasi perbezaan minimum; `norm_route` mentakrifkan bentuk laluan yang disimpan oleh peranti.

### `CtlSink`

Antara muka penyerahan kawalan asinkron. `submit` menyerahkan satu arahan dan selesai selepas peranti melaksanakannya; kaedah lain ialah pembalut pintasan bagi operasi `TunCtl` yang mempunyai nama sama. Penyegerakan keseluruhan jadual juga menjalankan rekonsiliasi terhadap seluruh peranti, jadi apabila beberapa rangkaian berkongsi satu peranti, penambahan dan pembuangan hendaklah dilakukan mengikut entri.

### `CtlCache`

Snapshot alamat dan laluan yang dikongsi oleh backend. `addr_li` / `route_li` mengembalikan senarai baca sahaja yang telah diisih dan dinyahpendua; `replace_addr_li` / `replace_route_li` menimpanya dengan keseluruhan jadual kernel; `record_addr` / `forget_addr` mengekalkan satu awalan berdasarkan identiti alamat, `addr` mengambil bentuk pertama bagi alamat tersebut, dan `contains_addr` menentukan sama ada bentuk tepat itu wujud; `record_route` / `forget_route` mengekalkan satu laluan berdasarkan awalan destinasi, manakala `record_route_at` / `forget_route_at` membolehkan Linux mengekalkan laluan berdasarkan awalan destinasi dan metric; `route_other_metric` mencari baris lama dengan destinasi yang sama tetapi metric lain; `clear_pref_src` mengosongkan sumber pilihan laluan yang dipautkan pada alamat selepas alamat itu dibuang. Pengendalian panggilan sistem dan errno tidak dilakukan dalam jenis ini.

### `CtlCmd`

Enumerasi arahan kawalan: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Antara muka penyuntingan di tempat bagi pengepala dan pengaki satu paket. Setiap operasi sama ada berjaya atau membiarkan paket tidak berubah: apabila rizab tidak mencukupi, ia mengembalikan `false` atau `None` dan tidak akan memangkas muatan.

### `TunBatch`

Bekas batch bertertib: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` digunakan untuk membuang paket di bahagian hadapan yang telah diterima oleh peranti.

### `TunCfg`

Konfigurasi peranti. `validate` menyemak MTU minimum, bilangan baris gilir bukan sifar dan kesahihan nama antara muka sebelum pembukaan; platform masih boleh menolak nilai yang diterima oleh jenis ini, dan backend yang berkaitan akan melaporkannya.

### `Ipv6Cidr`

Alamat beserta panjang awalan. `FromStr` disokong: alamat tanpa awalan dihuraikan sebagai `/128`, manakala `addr/prefix` dihuraikan kepada awalan yang sepadan; awalan melebihi 128 mengembalikan `InvalidCidr`. `is_claimable` menentukan sama ada alamat boleh diisytiharkan.

### `Ipv6Route`

Awalan destinasi, sumber pilihan dan metric. `masked` menopengkan destinasi kepada alamat rangkaian dan menukar sumber pilihan yang tidak ditentukan kepada `None`.

### `NetId`

Pengenal rangkaian maya, yang masuk ke dalam `PktMeta` bersama paket, membolehkan penyahmultipleks membezakan rangkaian tanpa perlu menghuraikan muatan berulang kali.

### `TunError`

Ralat kontrak yang diseragamkan. Backend memetakan kegagalan sistem pengendalian kepada varian semantik seperti `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported` dan `Closed`; ralat yang tidak dapat dikategorikan dikekalkan sebagai `Io`.

# itun_pkt

ວິນຍາດ packet, ການວິເຄາະຫົວ, ການຕັດສຽງແຮງ, checksum ແລະ ເອັນຈີນ GRO/GSO ສຳລັບ NIC ລາຍ ທີ່ໃຊ້ IPv6 ຕາມລະບົບ.

backend ຂອງພລັດຟອມໃຊ້ມັນຮອງຮັບການຮັບ/ອະນຸຍາດ packet, ເຮືອນເຊື່ອມຕໍ່ລາຍໃຊ້ມັນແກ້ໄຂແລະແບ່ງ packet; ທັງສອງຂ້າງແບ່ງປັນຂະໜາດ buffer ດຽວກັນ, ເພື່ອບໍ່ໃຫ້ຍ້າ ຫຼື ເຮັດ zero ໃນ ວາຍເອ້ ເຮັດວຽກ.

ວິນຍາດຄວາມຈຳ single-core ໃສ່ [hio_buf](https://crates.io/crates/hio_buf), ສະຫມັກຕາມ block ທີ່ສອດຄ່ອງກັບ page ແບ່ງປະເພດ.

## ການປະເມີນຄວາມໄວ

${ ./bench.md }

## ຄວາມສາມາດແກ່ງ

### ເຊື່ອມຕໍ່ buffer ທີ່ບໍ່ເຮັດ zero

`PktPool` ບັນດອກ `hio_buf::BufPool` ເຫັນເປັນ 4 ຂະໜາດທີ່ packet ຕ້ອງ, ສະຫມັກໃນລາຍການດຽວ `alloc_one`.

`PktBuf` ລາຍຊື່ຈຸດເລີ່ມ payload, ຄວາມຍາວ ແລະ ວຽນທີ່ໄດ້ສະຫມັກບໍລິການ `init_lo..init_hi`. block ໃໝ່ບໍ່ເຮັດ zero, ມີວິທີ API ຕ້ອງຕັດບາຍຕົວທີ່ບໍ່ໄດ້ສະຫມັກບໍລິການເປັນ `&[u8]` ທັນ, ສະນັ້ນວາຍເອ້ຮັບ packet ສາມາດບໍ່ເຮັດ zero ໄດ້.

ຫົວ ແລະ ຕາຍ ທີ່ສະຫມັກບ່ອນ ເປັນ pointer offset: ການບັນທຶກ `push_head` / `pull_head`, `push_tail` / `pull_tail` ບໍ່ຍ້າ payload, `spare_head_mut` ແລະ `spare_tail_mut` ຂຽນເຂົ້າວຽນທີ່ສະຫມັກບ່ອນກ່ອນກຳນົດ.

ຄ່າດຳລ່າງ: ຫົວສະຫມັກບ່ອນ 128 bytes, ຕາຍສະຫມັກບ່ອນ 32 bytes, ສະຫມັກໃນຈັດຕັ້ງ 64 ສະຖານທີ່. `block_byte` ກັບຂະໜາດ pool block ທີ່ຂະໜາດທີ່ໃຫ້ລົງ, `block_cap` ກັບຄວາມສາມາດ payload ຂອງ block ແດ້ຫົວ/ຕາຍ, `cfg_fits_block` ກວດວ່າຂະໜາດຮັບ packet ໃສ່ໄດ້ໃນ pool block ທີ່ຫຼາຍ (ມີຫົວ IPv6 ດຳ), `max_block_byte` ກຳນົດຕົ້ນ pool block.

### ການວິເຄາະແລະຕັດ

`Ipv6View::parse` ກວດສິ່ງຊັດເຈນຂອງຫົວ IPv6 ດຳຕາມລະບົບເດັດດຽວ, ແລະຕັດ view ຕາມຄວາມຍາວ payload ທີ່ຄາເນີນໃນຫົວ; ວ່າເວີຊັນບໍ່ແມ່ນ 6 ຫຼື ຄາເນີນຄວາມຍາວເຫັນກວ່າ buffer, ກັບ `None`.

`flow_hash` ຫາສຊິງບໍ່ປ່ຽນແຕ່ຊ້ອນໜຶ່ງ: ລາຍການ flow, ເພື່ອ/ໄປທີ່, ຫົວຕໍ່, ແລະກ້າວ/ປາຍຂອງ TCP/UDP/SCTP ທີ່ເນື່ອງຫົວດຳຕາມລະບົບ. ຄວາມຍາວ payload, ຄວາມປະເພດ ແລະ ກ້າວບໍ່ໃຊ້, ສະນັ້ນຊ້ອນຂະໜາດທີ່ບໍ່ສະຂອງ flow ດຽວຫຼົງໃນຊຸດດຽວ.

ການນອກກ້າວຕ້ອງໃຫ້ຫົວຊັ້ນຊ້າງເນື່ອງຫົວດຳຕາມລະບົບ; ເມື່ອມີຫົວໂລກຮ່າງ `src_port` ແລະ `dst_port` ກັບ `None`, ບໍ່ວິທານຫົວ.

`should_keep` ຕັດຕາມທີ່ໄປຢ່າງເດັດດຽວ, ເພາະທີ່ໄປກຳນົດວ່າ packet ສົ່ງໄປທີ່ນີ້ຫຼືບໍ່. `FilterCfg::strict` ລຶບທັງ `fe80::/10` ແລະ `ff00::/8`; ຊ້ອນທີ່ບໍ່ເປັນ IPv6 ລຶບສະດວກ.

### ສັນຍາລັກ flow

`FlowKey` ເປັນສັນຍາລັກ flow ທີ່ GRO ແລະ mux ແບ່ງປັນ. `FlowKey::new(src, dst)` ສ້າງ key ທີ່ມີທີ່ຢ່າງເດັດດຽວດ້ວຍທີ່ 2 ຕາມ `u128`, `addr_hash` ກັບຫາສຊິງຂອງທີ່, mux flow cache ໃຊ້ມັນເລືອກຈຸດ. ພາຣາມີເຕີເປັນລາຍການໃນ, ບໍ່ເຂົ້າຫາສຽງແກ່ງ.

### checksum

checksum ລະບຸຕາມ RFC 1071 ໃຊ້ວັດ 32-bit ດາມຕາມລະບົບເກີດ 8 ຊ່ອງບວກ `u64` ຍ້ອນ, ຫຼັງຈາກນັ້ນບັງຄັບຂຶ້ນ 16-bit, ເພື່ອບໍ່ໃຫ້ສາຍດຶງຍາວ ແລະ ເພື່ອຊ່ວຍ auto-vectorize.

- `inet_csum` ບວກຊ້ອນບາຍຕົວເຂົ້າໃສ່ສູນຫຼາຍທີ່ລາຍການຫມາຍ.
- `ipv6_pseudo_sum` ບວກຫົວ IPv6 ທີ່ຄາເນີນ; `compute_partial_csum` ກັບສູນຫຼາຍທີ່ offload ຄອມພວຼສາມາດບວກຕໍ່ໄດ້.
- `fill_l4_csum` ຮັບ packet TCP/UDP ທີ່ມີຫົວ IPv6 ດຳຕາມລະບົບ, ຫຼຸດ zero checksum ຊ່ອງ ແລະ ຂຽນຄ່າເຕັມ; ເມື່ອຫົວຕັດ, ຄ່າຄວາມຍາວບໍ່ສະ ຫຼື ພຣוטອຄອບບໍ່ເຮັດວົງຈອນ, ກັບ `false` ແລະ ບໍ່ປ່ຽນ packet.
- ຜົນບວກເປັນ 0 ເວລາຂຽນ `0xffff`, ເພື່ອບໍ່ໃຫ້ຕຳອີກຊ້າຍຫາຍ zero ຊ່ອງດ້ວຍ "ບໍ່ໃຊ້ checksum".

### ຮັບຮວບຮວມ

`GroTable::coalesce` ໃນຊຸດດຽວ ຮວບຮວມຕາມລາຍການ 6 (ມີ `NetId`) ງົດສູດທີ່ດຽວຢ່າງເສັ້ນ, ຮັກສາຕາມລະດັບ packet ທີ່ໄດ້ຮັກສາ, ກັບຈຳນວນທີ່ໄດ້ຮວບຮວມ.

ຮວບຮວມສະຊ້ອນ TCP ACK ທີ່ມີຂໍ້ມູນເທົ່ານັ້ນ; ການທັດ, ແຍກແຮ່ ແລະ ຊ້ອນທີ່ມີລາຍການອື່ນບໍ່ລົງ. UDP ໂດຍເດີມບໍ່ຮວບຮວມ, `coalesce_with(batch, true)` ອ້ອຍອອນ, ໃຫ້ວາຍເອ້ອະນຸຍາດທີ່ໄດ້ຕີສັນບໍລິການ UDP segmentation offload ບໍລິການ.

ຮວບຮວມຕາມເລຂະບຽບ IPv6 16-bit payload ຄວາມຍາວ ທີ່ຫຼາຍ ແລະ pool block ທີ່ຫຼາຍ: ເມື່ອເຫັນ, ຮວບຮວມທີ່ຈະວາງສິ້ນ, ຊ້ອນຕໍ່ເປັນຫົວຮວບຮວມໃໝ່. ຊ້ອນທີ່ປ່ຽນແຕ່ຈຳນວນບວກ checksum ຊັ້ນຊ້າງ ທັນໃນຊຸດ, ຊ້ອນທີ່ບໍ່ປ່ຽນຮັກສາ checksum ມືດ.

`UDP_GSO_SEG_MAX` ເປັນຕົ້ນທີ່ kernel ຮັບໃນ UDP GSO super packet ດຽວ (kernel ເກົ່າເປັນ 64), ວາຍເອ້ອະນຸຍາດບໍ່ຕ້ອງເຫັນ.

### ອະນຸຍາດ

`gso_split` ແຍກ super packet TCP/UDP ຕາມ `PktMeta::gso_size` ແລະໃສ່ໄວ້ output batch, ຊ້ອນທ້າຍຕັດບ່ອນທີ່ສຸດ; ຊ້ອນທຸກຊຸດໃຊ້ `net_id` ແລະ `flow_hash` ຂອງຊ້ອນມືດ, ແລະລຶບ GSO ລາຍການ. `gso_split_with` ຕອນອະນຸຍາດກຳນົດຫົວ/ຕາຍສະຫມັກບ່ອນຕໍ່ຊ້ອນ, ໃຫ້ຊຸດຮັບເອກະສານຂອງມັນ.

`GSO_SEG_MAX` ກຳນົດຈຳນວນຊ້ອນທີ່ສະຫມັກໃນຄັ້ງ, ເພື່ອບໍ່ໃຫ້ `gso_size` ນ້ອຍຫຼາຍເຮັດບັນດອກຊ້ອນຫາຍມືນ. super packet ທີ່ບໍ່ມີ payload ຍັງສ້າງຊ້ອນເດັດດຽວ. TCP ຊ້ອນຍົກລາຍການ ແລະ ຮັກສາ `FIN`/`PSH` ໃນຊ້ອນທ້າຍເທົ່ານັ້ນ; ຊ້ອນທຳຫຼັງຮັກສາ `CWR`.

ເມື່ອແຍກສຳເດີນ, ຊ້ອນທີ່ໃສ່ output batch ທັນຍັງຢູ່, ລາຍການຕ້ອງກຳລັງ ຫຼື ລຶບຊຸດ, ບໍ່ຕ້ອງມອບຊ້ອນທີ່ບໍ່ສຳເດີນ.

`wire_ready` ປ່ຽນຊຸດທັງໝົດເປັນຊ້ອນທີ່ offload ຄອມພວຼສາມາດອະນຸຍາດທັນ: super packet ນຳໃຊ້ໃສ່ຊ້ອນຕາມຕາມລະດັບ, checksum ທີ່ຕ້ອງບັນທັນໃນສະຕຳກຳ. ຊ້ອນທີ່ບໍ່ສາມາດປ່ຽນລຶບອອກຈາກຊຸດ, ບໍ່ໃຫ້ຊຸດເທັມສິ້ນ, ເພາະຊ້ອນທຸກຊ້ອນທີ່ສຸດຕ້ອງອະນຸຍາດທັນ. ເມື່ອຊຸດບໍ່ມີ offload ຊ້ອນ, ກວດລາຍການເທົ່າດຽວ, ບໍ່ໃສ່ຂໍ້ມູນ.

### ວັດຖຸກວດ

`test-util` ເຄື່ອງມຸນຳອອກ checksum ຄົບຕົ້ນ `udp6`, `udp6_flow`, `tcp6` ສ້າງ packet ວັດຖຸ, ແລະ `echo_swap` ທີ່ປ່ຽນທີ່ແລະກ້າວແລ້ວບວກ checksum ດຽວ, ໃຫ້ກວດ, ຕົວຢ່າງ ແລະ ບໍລິສັດແບ່ງປັນ.

## ໃຊ້

ວິທີນີ້ສະຂອງ `examples/pkt_pool.rs`: ສະຫມັກ packet ດຽວຈາກ pool, ຂຽນ IPv6/UDP payload, ວິເຄາະຫົວ, ແລ້ວບັນ checksum.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("ບໍ່ເປັນ packet IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // checksum ຊ່ອງມືດເປັນ zero, fill_l4_csum ຈະບັນທັນໃນສະຕຳກຳ.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("checksum ບວກສຳເດີນ".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## ຫາສຽງ

### `PktPool::alloc_one`

ເລືອກຂະໜາດທີ່ນ້ອຍທີ່ສະຫມັກໄດ້ຕາມ `headroom + tailroom + cap` ແລະສະຫມັກ packet ວ່າງດຽວ. ທັງສາມເປັນ zero, ບວກເຫັນ ຫຼື ບໍ່ມີຂະໜາດທີ່ຮອງຮັບ, ກັບ `NoSpace`. ຂະໜາດອາດຫຼາຍກວ່າທີ່ອະນຸຍາດ, ບ່ອນທີ່ສຸດພັນໃສ່ຕາຍສະຫມັກບ່ອນ.

### `PktBuf::rx_buf_mut`

ກັບວິນຍາດຂຽນຈາກ `head - prefix` ຫາຕາຍ block, ບາຍຕົວຮັກສາ "ອາດບໍ່ໄດ້ສະຫມັກບໍລິການ" ສະຖານະ. backend ນຳລາຍການນອກ kernel ໃສ່ວິນຍາດນີ້, ບໍ່ເຮັດ zero ກ່ອນ.

### `PktBuf::commit_rx`

ໃນທີ່ການຮັບກັບ, ບັນລາຍການທີ່ຂຽນແທ້ `total` bytes ເປັນ payload, ແລະຍ້າຈຸດເລີ່ມກາຍໄປ `prefix`. ນີ້ເປັນ `unsafe` ວິທີ: ເມື່ອກັບ `true`, kernel ຕ້ອງໄດ້ສະຫມັກບໍລິການທ້າງທີ່ກ່ອນ `total` bytes ຂອງວິນຍາດນີ້.

### `PktBuf::put_payload`

ໃສ່ຊ້ອນບາຍຕົວກາຍໄປຕາຍ payload, ຂຽນໄວ້ວິນຍາດຕັດດຽວໂດຍບໍ່ເຮັດ zero ກ່ອນ. ຖ້າບ່ອນບໍ່ຫຼາຍກັບ `false`, packet ຮັກສາຄືມືດ.

### `PktBatch`

`new` ສະຫມັກໃນຈັດຕັ້ງສະຖານທີ່ຖະວງ, `with_capacity` ກຳນົດຄວາມສາມາດເອງ; `drain` ແລະ `drain_prefix` ຮັກສາເວັກເຕີຢູ່ລຸ່ມ ແລະ ລ້າງລາຍການ; `retain` ຮັກສາ packet ທີ່ສະຫຼຸບຈາກໃນສະຕຳກຳ. ຊຸດຍັງລະບຸ `TunBatch`, ສະນັ້ນ `alloc_one` ສາມາດສະຫມັກຈາກ pool ທີ່ມັນເຊື່ອມຕໍ່ທັນ.

### `Ipv6View::parse`

ວິເຄາະຫົວ IPv6 ດຳຕາມລະບົບ ແລະ ກວດຄວາມຍາວ payload ທີ່ຄາເນີນ. view ທີ່ກັບໃຊ້ສ່ວນກ່ອນຂອງ packet, ການຂຽນ/ອ່ານຕໍ່ຕ້ອງສິ້ນໃຊ້ກ່ອນ.

### `Ipv6View::should_keep`

ຕັດຕາມທີ່ໄປວ່າຮັກສາຫຼືບໍ່. ສະຂອງ `should_keep(pkt, cfg)` ທີ່ຮ່າງເອກະສານ, ທີ່ແຕ່ເປັນວິເຄາະແລ້ວຕັດທັງຫຼັງ.

### `Ipv6View::flow_hash`

ກັບ flow ຫາສຊິງ, ໃຊ້ເລືອກຊຸດ ແລະ ຮັກສາ flow ສະຖານະ. ຫົວໂລກຮ່າງບໍ່ເຮັດຜິດ, ສະກ້າວພາກສ່ວນທີ່ບໍ່ນອກໄດ້.

### `FlowKey`

ສັນຍາລັກ flow ທີ່ GRO ແລະ mux ແບ່ງປັນ. `FlowKey::new(src, dst)` ສ້າງ key ທີ່ມີທີ່ຢ່າງເດັດດຽວດ້ວຍທີ່ 2 ຕາມ `u128`, `addr_hash` ກັບຫາສຊິງຂອງທີ່, ໃຫ້ mux flow cache ແບ່ງ. ພາຣາມີເຕີເປັນລາຍການໃນ, ບໍ່ເປັນຫາສຽງແກ່ງ.

### `fill_l4_csum`

ບັນ checksum ຕໍ່ packet TCP/UDP ທີ່ມີຫົວ IPv6 ດຳຕາມລະບົບ. ຮັບສະຫົວຊັ້ນຊ້າງທີ່ crate ນີ້ສາມາດວິເຄາະທັນ; ພຣוטອຄອບອື່ນ ຫຼື ຊ້ອນທີ່ສະຮຽງກັບ `false`.

### `GroTable::coalesce`

ຮວບຮວມໃນສະຕຳກຳ ແລະ ກັບຈຳນວນທີ່ຮວບຮວມ. `coalesce_with(batch, udp)` ກຳນົດວ່າຮວບຮວມ UDP ຫຼືບໍ່; ວາຍເອ້ອະນຸຍາດທີ່ບໍ່ໄດ້ຕີສັນບໍລິການ UDP segmentation offload ຕ້ອງຜ່ານ `false`.

### `gso_split` / `gso_split_with`

ແຍກ super packet ຕາມລາຍການ ແລະ ໃສ່ໄວ້ output batch. ໂດຍເດີມໃຊ້ 128/32 bytes ສະຫມັກບ່ອນ; ເມື່ອຊຸດຮັບຂະໜາດອື່ນໃຊ້ `gso_split_with`.

### `GSO_SEG_MAX`

ຕົ້ນຊ້ອນທີ່ `gso_split` ສະຫມັກໃນຄັ້ງ, ແກ້ໂຕ້ 2048.

### `wire_ready`

ປ່ຽນຊ້ອນທຸກຊ້ອນໃນຊຸດທີ່ມີ GSO ຫຼື checksum ທີ່ຕ້ອງບັນ ເປັນ ຊ້ອນຊຳທີ່ອະນຸຍາດທັນ. ເມື່ອບໍ່ມີ offload ຊ້ອນ, ຄ່າທຳລາຍມີເຄັ່ງກວດລາຍການເທົ່າດຽວຕໍ່ຊ້ອນ.

### ວັດຖຸຊ່ວຍ checksum

- `inet_csum(data, initial)`: ບວກຊ້ອນບາຍຕົວຕາມ RFC 1071 ໃສ່ 64-bit ສູນຫຼາຍທີ່ລາຍການຫມາຍ.
- `csum_fold(acc)`: ບັງຄັບ 64-bit ບວກທັນຂຶ້ນ 16-bit ຮອບສູນຫຼາຍ.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: ສູນຫຼາຍຂອງຫົວ IPv6 ທີ່ຄາເນີນ.
- `compute_partial_csum(...)`: ກັບ checksum ສ່ວນທີ່ offload ຄອມພວຼສາມາດບວກຕໍ່ໄດ້.

### ຄ່າຄົງພຣוטອຄອບ

`IPV6_HDR_LEN` ເປັນ 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` ເປັນ 6, 17, 58 ຕາມລໍດັ່ງກັນ, ໃຊ້ເປັນກຳລັງ ແລະ ວິເຄາະ.

### ວັດຖຸຊ່ວຍຂະໜາດ ແລະ ຕັດ

- `block_byte(headroom, tailroom, mtu)`: ກັບບາຍຕົວຂອງ pool block ທີ່ຂະໜາດນີ້ລົງ, ຖ້າບໍ່ຮອງຮັບກັບ `None`.
- `block_cap(headroom, tailroom, mtu)`: ກັບຄວາມສາມາດ payload ຂອງ pool block ຫຼັງຫຼຸດຫົວ/ຕາຍສະຫມັກບ່ອນ, ຖ້າບໍ່ຮອງຮັບກັບ `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: ກວດວ່າຂະໜາດຮັບ packet ໃສ່ໄດ້ໃນ pool block ທີ່ຫຼາຍ, ໄດ້ຄຳນວນຫົວ IPv6 ດຳຕາມລະບົບທັນ.
- `max_block_byte()`: ຕົ້ນ pool block.
- `should_keep(pkt, cfg)`: ວິເຄາະ ແລະ ຕັດວ່າ packet ຮັກສາຫຼືບໍ່; `FilterCfg::strict()` ລຶບທີ່ສົ່ງທີ່ link-local ແລະ ຫມູ່ສົ່ງ.

### ວັດຖຸສ້າງ packet ກວດ

`test-util` ເຄື່ອງມຸນຳອອກ `udp6`, `udp6_flow`, `tcp6` ແລະ `echo_swap`. ພວກມັນສ້າງ packet ທີ່ checksum ຄົບ, ໃຫ້ກວດ, ຕົວຢ່າງ ແລະ ບໍລິສັດແບ່ງປັນ, ບໍ່ເຂົ້າ build ທີ່ອອກ.

## ຄວາມຕັດແທນ

- [itun_trait](https://crates.io/crates/itun_trait): ຄຳສັບຂອງ packet ແລະ ຊຸດ, `PktMeta` ແລະ `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): ວິນຍາດ block ທີ່ສອດຄ່ອງກັບ page ແລະ ຂະໜາດແບ່ງ.
- [ihash](https://crates.io/crates/ihash): flow ຫາສຊິງ.

## ລາຍລະອຽດການປະເມີນຄວາມໄວ

${ ./bench/detail.md }

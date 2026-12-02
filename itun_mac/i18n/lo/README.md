# itun_mac

macOS `utun` ການສົ່ງ-ຮັບແບບບັດເວັກເຕີ ແລະ ແຜ່ນຫຼັງຄວບຄຸມ BSD ມູ່.

ໃຊ້ XNU `recvmsg_x` / `sendmsg_x` ເອີ້ນລະບົບຄັ້ງດຽວ ເພື່ອຍ້າຍຂໍ້ມູນຫຼາຍສຸດ 64 ອຸດ, ແລະ ໃຊ້ `iovec` ສອງເນື່ອ ເພື່ອແຍກຫົວ 4 ໄບຂອງປະໂຫຍັດຊາດ ຈາກ payload IPv6; ຖິ່ງຮັບບໍ່ຍ້າຍ ແລະ ບໍ່ລ້າງ payload.

ແຜ່ນຄວບຄຸມໃຊ້ BSD `ioctl` ແລະ ຂໍ້ມູນການແກ້ຂະແໜງ `PF_ROUTE` ໂດຍກົງ, ບໍ່ເລີ່ມ `ifconfig` ຫຼື ໂປຣເຊັສ `route`.

## ການວັດແທກປະສິດທິພາບ

${ ./bench.md }

## ຄວາມສາມາດຫຼັກ

### ການສົ່ງ-ຮັບແບບບັດ

ສອກເອັດຄວບຄຸມ `utun` ຕາມໃດກໍ່ແມ່ນໂຕ້ດຽວ, ບໍ່ວ່າຕັ້ງຄ້າໂຕ້ເທົ່າໃດ; ເມື່ອຕ້ອງການຫຼາຍເຄີ, ຊັ້ນເທິຈະກະຈາຍຕາມ hash ຂອງສະໂຊ່ໄປໂຕ້ດຽວ.

`MacTunQueue` ວັດຊິ້ງສັນຍາລັກເອກະ `recvmsg_x` ແລະ `sendmsg_x` ເວລາເປີດ:

- ເມື່ອສັນຍາລັກມີໃຊ້ໄດ້, ການເອີ້ນຄັ້ງດຽວຍ້າຍໄດ້ຫຼາຍສຸດ 64 ອຸດ.
- ສັງເຂດຊ້ອນສັນຍາລັກ, ຫຼຸດລົງສູ່ `recvmsg` / `sendmsg` ແຕ່ລະອຸດຄັ້ງດຽວອັດຕະໂນມັດ.

ຕຳແໜ່ງຮັບຕັ້ງຄ້າລ່ວງໜ້າອຸດຈາກໂມງ, iovec ດັບສອງຊີ້ໄປ payload ໂດຍກົງ, ດັບໜຶ່ງຊີ້ໄປເຂດ scratch 4 ໄບປະໂຫຍັດຊາດ. ເມື່ອ kernel ຂຽນແລ້ວຍົກແປ້ງໃຫ້ຄວາມຍາວຈິງພຽງແຕ່, ບໍ່ຮຽກ, ບໍ່ລ້າງ.

ເວລາສົ່ງແຕ່ລະຕຳແໜ່ງກັບຄືນເຄື່ອງໝາຍປະໂຫຍັດຊາດ IPv6, ແລ້ວສົ່ງດ້ວຍ iovec ສອງເນື່ອ; ວຽນຮັບໄດ້ແຕ່ສິ່ງຈະທັນລົງຕຳແໜ່ງ scratch ເຫຼົ່ານີ້, ດັ່ງນັ້ນເວລາສົ່ງແຕ່ລະຄັ້ງຈະຂຽນໃໝ່.

ໂຕ້ຫວ່າງຂາດຈະຢຸດນັ່ງຜ່ານ kqueue readiness wait ຂອງ `hio`; ໂຕ້ທີ່ຈຶ່ງຮັບອຸດມາແລ້ວຈະທົດລອງຄືນທັນທີບາງຄັ້ງກ່ອນນັ່ງ. ຖ້າບໍ່ມີ runtime `hio` ຈະຜິດກັບຄືນ `NotSupported`.

ຄວາມຍາວເຟີມທີ່ຕຳແໜ່ງຮັບຮັບໄດ້ແມ່ນແທັດຈາກບລັອກໂມງລົກພັ່ງຫົວ ແລະ ພັ່ງຫຼັງ, ດັ່ງນັ້ນ `mtu_bound` ອາດນ້ອຍກວ່າຂະໜາດບລັອກ; ເຟີມທີ່ເກີນຂອດຈະບໍ່ຖືກຮັບ.

### ແຜ່ນຄວບຄຸມ

`MacTunCtl` ຄວບຄຸມການເປີດ/ປິດເຕືອນ, MTU, ໂອລາດໄຊໆ IPv6 ແລະ ການແກ້ຂະແໜງ:

- ໜ້າເຕືອນ ແລະ MTU ໄປຜ່ານ `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- ໂອລາດໄຊໆ ໄປຜ່ານ `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, ເພີ່ມແລ້ວມີ `IN6_IFF_NODAD`.
- ການແກ້ຂະແໜງໄປຜ່ານ `RTM_ADD` / `RTM_DELETE` ທີ່ສອກເອັດ `PF_ROUTE`.

ປ່ຽນ prefix ໂອລາດໄຊໆ ຈະລົກຮູບເກົ່າກ່ອນແລ້ວເພີ່ມ, ເພາະ Darwin ຮັບ alias ຄັ້ງທີສອງແຕ່ລັກແມັສເກົ່າ. ການລົກໂອລາດໄຊໆບໍ່ຈະຂຽນປ່ຽນເຄື່ອງແກ້ຂະແໜງຂອງ kernel, ແຕ່ຄົງລ້າງ source ທີ່ລິມຢູ່ໃນ snapshot ເທົ່ານັ້ນ: kernel ຈະລັກເຄື່ອງແກ້ຂະແໜງນັ້ນແລ້ວໃຫ້ລະບົບເລືອກ source ອື່ນ, ຂຽນປ່ຽນໃໝ່ອາດຈະລົກເຄື່ອງແກ້ຂະແໜງໂດຍບໍ່ໄດ້ເປັນ.

ເມື່ອປ່ຽນ prefix, ເຄື່ອງແກ້ຂະແໜງທີ່ລິມຢູ່ຈະຖືກຕັກກ່ອນ, ເພີ່ມໂອລາດໄຊໆຄືນແລ້ວຈະຕັ່ງຄືນ:

- ລົກບໍ່ສຳເລັດ: snapshot ປ່ຽນເປັນຮູບທີ່ບໍ່ມີ source.
- ລົກສຳເລັດແຕ່ເພີ່ມຄືນເຄື່ອງແກ້ຂະແໜງທີ່ມີ source ບໍ່ສຳເລັດ: ເພີ່ມເຄື່ອງແກ້ຂະແໜງທີ່ບໍ່ມີ source ໂດຍທຸກທ້າທາຍ, ເພື່ອຫຼີກລ່ຽງ destination ທີ່ຂາດ; ເມື່ອ fallback ນີ້ກໍ່ບໍ່ສຳເລັດເທົ່ານັ້ນຈະລົກອອກຈາກ snapshot.

snapshot ການແກ້ຂະແໜງລັກແຕ່ລະ destination prefix ເຄື່ອງດຽວ, ເພາະສອກເອັດການແກ້ຂະແໜງສອຍຕາມ destination ແລະ mask. ເພີ່ມທັບ `EEXIST` ໝາຍຄວາມວ່າມີເຄື່ອງແກ້ຂະແໜງຢູ່ແລ້ວສຳລັບ prefix ນັ້ນ, ແຕ່ບໍ່ກ້າວນັ່ງວ່າເປັນຂອງ handle ນີ້, ດັ່ງນັ້ນບໍ່ຈື່ໄວ້ໃນ snapshot; ການລົກກໍ່ຈະສົ່ງແຕ່ destination ທີ່ລັກໄວ້ໃນ snapshot, ເພື່ອຫຼີກລ່ຽງການລົກເຄື່ອງແກ້ຂະແໜງຂອງ host ໂດຍບໍ່ໄດ້ເປັນ.

## ການໃຊ້

ຊື່ unit ຂອງ `utun` ແມ່ນ kernel ຈັດ, ດັ່ງນັ້ນເປີດໂຕ້ກ່ອນເພື່ອໄດ້ຊື່, ຫຼັງຈາກນັ້ນຕາງໜ້າຊື່, MTU ແລະ ຂອດສູງສຸດທີ່ໂຕ້ຮັບໄດ້ ໄປໃຫ້ແຜ່ນຄວບຄຸມ:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // ແຜ່ນຄວບຄຸມຕັ້ງ MTU ກ່ອນ ແລະ ເປີດເຕືອນ.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

ການສົ່ງ-ຮັບອຸດເທົ່າກັບແຜ່ນຫຼັງອື່ນ:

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

## ອະນຸຍາດ

ສ້າງສອກເອັດຄວບຄຸມ `utun`, ປ່ຽນໜ້າເຕືອນ ແລະ MTU, ເພີ່ມ-ລົກໂອລາດໄຊໆ ແລະ ເຄື່ອງແກ້ຂະແໜງ ທັງໝົດຕ້ອງການ root.

ອະນຸຍາດບໍ່ພຽງພໍ ການຜິດຈະແປ້ງເປັນ `TunError::PermissionDenied`. Crate ບໍ່ເພີ່ມອະນຸຍາດເອງ; ເມື່ອຕ້ອງການແຮັບການເປັນ system service ຫຼື ເພີ່ມອະນຸຍາດ, ໃຊ້ກັບ feature `hot` ຂອງ `itun` ພ້ອມ [elev](https://crates.io/crates/elev).

## ເຕືອນ

### `MacTunQueue::open`

ເປີດໂຕ້ `utun` ຕາມ `TunCfg`. ຊື່ຫວ່າງ ຫຼື `utun` ໃຫ້ kernel ຈັດ unit, `utun<N>` ຮ້ອງ unit ໃດສະເພາະ. ຜິດກັບຄືນເມື່ອຕັ້ງຄ້າບໍ່ຖືກ, ເລຂາຄະນິດການຮັບອຸດຕິບບໍ່ລົງໃນບລັອກໂມງ ຫຼື ຕັ້ງຄ້າສອກເອັດບໍ່ສຳເລັດ; ການ tune buffer ບໍ່ສຳເລັດບໍ່ມີຜົນຕໍ່ການເປີດ.

### `MacTunQueue::name`

ກັບຄືນຊື່ເຕືອນທີ່ kernel ຈັດ.

### `MacTunQueue::mtu_bound`

ກັບຄືນ MTU ສູງສຸດທີ່ຮັບໄດ້ຕາມບລັອກໂມງ ແລະ ພັ່ງກ່ອນ/ຫຼັງປັດຈຸບັນ. ແຜ່ນຄວບຄຸມໃຊ້ມັນປ້ອງກັນ MTU ທີ່ຈະຖືກຕັດເວລາຮັບ.

### `MacTunCtl::open`

ເປີດແຜ່ນຄວບຄຸມ, ຕັ້ງ MTU ແລະ ເປີດເຕືອນ. `max_mtu` ປະກອບ `queue.mtu_bound()` ໂດຍສະເພາະ; MTU ຕ່ຳກວ່າຂອດຕ່ຳສຸດຂອງ IPv6 ກັບຄືນ `InvalidMtu`, ສູງກວ່າຂອດສູງສຸດກັບຄືນ `NoSpace`.

### ການປະຕິບັດ `TunCtl` ຂອງ `MacTunCtl`

ໃຫ້ `name`, `if_idx`, `mtu`, `set_mtu`, ເພີ່ມ-ລົກ ແລະ ງັບຕື້າ ໂອລາດໄຊໆ ແລະ ເຄື່ອງແກ້ຂະແໜງ. ການລົກໂອລາດໄຊໆ ແລະ ເຄື່ອງແກ້ຂະແໜງເປັນ idempotent; ເຄື່ອງແກ້ຂະແໜງສອຍຕາມ destination.

## ຄວາມພາກພຽງ

- [itun_trait](https://crates.io/crates/itun_trait): ໂຕ້, ແຜ່ນຄວບຄຸມ ແລະ ແບບໂອລາດໄຊໆ.
- [itun_pkt](https://crates.io/crates/itun_pkt): ໂມງ, ການວິເຄາະ IPv6, checksum ແລະ ການຫານ (segmentation).
- [hio](https://atomgit.com/net3/hio): kqueue readiness wait ຈາກ feature `watch`.
- [libc](https://crates.io/crates/libc): Darwin ສອກເອັດຄວບຄຸມ, ioctl ແລະ ຂໍ້ມູນການແກ້ຂະແໜງ.

## ລາຍລະອຽດການວັດແທກປະສິດທິພາບ

${ ./bench/detail.md }

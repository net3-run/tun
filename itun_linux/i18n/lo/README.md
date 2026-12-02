# itun_linux

ແບັກເນັດ TUN ທີ່ເມື່ອຊ້າງໃນ Linux ທີ່ມີຫຼາຍຄູ່ສາຍ ແລະ ການ offload ເພື່ອເລັ່ງຄວາມໄວ.

ໂດຍໃຊ້ `IFF_MULTI_QUEUE` ລັງຄູ່ສາຍແຍກຕົກແຍກໃຫ້ແຕ່ລະ core, ໂດຍໃຊ້ `IFF_VNET_HDR` ຕອກທາງສຳບັນຊີຫົວ offload ຂອງ virtio ໃນບໍລິເວນເຮັດຄວາມກະຖ຋ຂອງຫົວຊ່ອງ, ແລະ ໂດຍໃຊ້ `AF_NETLINK` ເມື່ອຊ້າງ ເຮັດວຽກຈັດການທີ່ຢູ່ IPv6 ແລະ ນາໄກຊ່ວງ.

ເໝາະສຳລັບການສ້າງຄູ່ສາຍທີ່ແຕ່ລະ core ຈະໃຊ້ເອກະພັນໃນ Linux, ຕ້ອງການ GSO/GRO offload ແລະ ຄວາມຄາດສັນຫຼຸດຂອງ syscall ສຳລັບ overlay ນັ່ງ ຫຼື ຊຸມກຳລັງສົ່ງ.

## ການທົດລອງປະສິດທິພາບ

${ ./bench.md }

## ພູມີເກດພື້ນຖານ

### ອຸປະກອນ ແລະ ຄູ່ສາຍ

`LinuxTun::open` ສ້າງ interface TUN ໜຶ່ງ, ຜະລິດ control handle ແລະ ຄູ່ສາຍທີ່ເປີດຕາມຈຳນວນທີ່ກຳນົດ. ຄູ່ສາຍທຳອິດຊ່ວຍສ້າງ interface ແລະ ໃຫ້ kernel ສະແກນຊື່, ຄູ່ສາຍອື່ນໆເຊື່ອມຕໍ່ກັບ interface ແດ້ງດຽວ; ຈຳນວນຄູ່ສາຍສູງສຸດແມ່ນ 256.

ເມື່ອເປີດ `vnet_hdr`, ແຕ່ລະຄູ່ສາຍຈະຕອກທາງສຳບັນຊີຫົວ `virtio_net_hdr` 10 ໄບໃນບໍລິເວນເຮັດຄວາມກະຖ຋ຂອງຫົວຊ່ອງ, ເຊິ່ງຫົວຖ້ວຍຕ້ອງມີຢ່າງໜ້ອຍ 10 ໄບ.

ເວລາເປີດອຸປະກອຍ ຈະຕົກລົງ offload cap:

- ບຳລຸງ `TUN_F_CSUM`, `TUN_F_TSO6` ແລະ `TUN_F_USO6`.
- ເມື່ອ kernel ອ່ອນຢືດ `TUN_F_USO6`, ຈະ fall back ເປັນ TCP offload ເທົ່ານັ້ນ, ອຸປະກອຍຍັງເປີດໄດ້ປົກກະຕິ; `LinuxTunCtl::udp_gso` ສະແດງວ່າ UDP segmentation offload ສາມາດໃຊ້ໄດ້ບໍ່.
- ເມື່ອປິດ `vnet_hdr` ຈະກຳໄຂ offload mask ຂອງອຸປະກອຍ, ເພື່ອຫຼຸດການທີ່ interface ຕາມປົກກະຕິຈະໃຊ້ການກຳນົດຂອງ process ທີ່ຜ່ານມາ.

ເວລາເປີດ ໃຊ້ `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` ຫຼຸດ GSO ສູງສຸດຂອງອຸປະກອຍລົງເປັນ "pool block − header reserve − tail reserve", ເພື່ອຫຼຸດການທີ່ GSO ທີ່ໃກ້ 64 KiB ຈະບໍ່ມີ carrier. ເມື່ອ kernel ອ່ອນບໍ່ກັບຄຳ, ຈະ skip, ເສຍສະພາບ GSO ໃກ້ສູງສຸດໜຶ່ງອັນ, ບໍ່ອິດທິພົນຕໍ່ການເປີດ.

### ການຮັບ packet

ຕົວແປງຄູ່ສາຍເປີດດ້ວຍ `O_NONBLOCK`. ແຕ່ລະຮັບ packet ຈະລອງ non-blocking read ເບື້ອງໜຶ່ງ; ຄູ່ສາຍຕ່າງຈະໃຫ້ descriptor ກັບ `wait_raw_fd` ຂອງ `hio`, ບໍ່ເປັນຫວັງການ poll ທີ່ໃຫຍ່.

ເມື່ອເປີດ `vnet_hdr` ໃຊ້ `readv` ສອງປ່ວຍ: ປ່ວຍທຳອິດຕອກກັນໄປຫົວເຮັດຄວາມກະຖ຋ຂອງ packet, ປ່ວຍທີສອງເຊື່ອມຕໍ່ overflow buffer 64 KiB ທີ່ສາມາດໃຊ້ຊ້ຳໄດ້. GSO super-packet ທີ່ຫຼາຍກວ່າ iovec ທຳອິດ ຈະຖືກ copy ເປັນ pool block ທີ່ສາມາດຮອງໄດ້ພຽງຄັ້ງດຽວ, ຈາກນັ້ນສົ່ງໄປ.

ເມື່ອຮັບ packet:

- ແຍກປະເພນ virtio header, ຕັດ 10 ໄບ framing; ຖ້າບໍ່ສາມາດແຍກປະເພນໄດ້ ຈະກຳໄຂສະຫຼຸບ.
- Packet ທີ່ມີ GSO descriptor ຈະຖືກ split ເປັນ segment ປົກກະຕິຕາມ geometry ຂອງຄູ່ສາຍ, ຖ້າ split ຜິດພາດ ຈະ rollback segments ທີ່ເພີ່ມໄປແລ້ວ.
- Packet ທີ່ມີ `needs_csum` ຈະຖືກສ່ວນ checksum ແລະ ກຳໄຂ flag ຢູ່ບ່ອນເກີດ.
- ການກັດກ່ອນໄປຕາມທີ່ຕັ້ງ, ແລ້ວຮັບ stream hash.

ຄູ່ສາຍທີ່ຮັບ packet ປາກກັບ ຈະ retry ຕໍ່ໄປບາງຄັ້ງກ່ອນຈະ suspend, ເພື່ອຫຼຸດ scheduling round-trip ແຕ່ລະ batch; ຄູ່ສາຍທີ່ບໍ່ມີເຄື່ອງຈະ suspend ຫຼັງຈາກ empty read ທຳອິດ.

ຖ້າບໍ່ມີ `hio` runtime, ຄູ່ສາຍຈະກັບຄຳ `NotSupported`, ບໍ່ຈະ panic.

### ການສົ່ງ packet

ເມື່ອບໍ່ເປີດ `vnet_hdr`, ໃຊ້ `wire_ready` ກັບ GSO ແລະ packet ທີ່ຕ້ອງ checksum ເປັນ packet ປົກກະຕິທີ່ສາມາດສົ່ງໄດ້ທັນທີ.

ເມື່ອເປີດ `vnet_hdr`:

- ຕັດຂອບຫຼອກທີ່ kernel ຈະຢືດກ່ອນ, ເພື່ອຫຼຸດ packet ໜຶ່ງໃຫ້ fail ໃນ write ທັງໝົດ.
- ເມື່ອມີ packet ຢ່າງໜ້ອຍສອງໃນ batch ຈະສະຫຼຸບເພື່ອນ (coalescing), ລວມ segment ໃຫຍ່ເປັນ super-packet, ໃຫ້ kernel segmentation ເບື້ອງໜຶ່ງ.
- UDP coalescing ຈະເປີດພຽງເມື່ອ `TUN_F_USO6` ຕົກລົງສຳເລັດ.
- ແຕ່ລະ packet ຈະໃຊ້ scratch header 10 ໄບຢູ່ໃສ່ສະໜາມກ່ອນ `writev`, ບໍ່ແກ່ packet ເກີດຕົ້ນ.

ເມື່ອສົ່ງຕ້ອງໜ້າ `EAGAIN` ຈະ suspend ຫາຈົນເກີດ write; short write ສັນບັນຊີວ່າບາງ byte ຮອດໄປແລ້ວ, packet ດັ່ງກ່າວຈະຖືກກຳໄຂກັບ error, ບໍ່ຈະ retry.

### ການຈັດການ

`LinuxTunCtl` ໃຊ້ `AF_NETLINK` ເມື່ອຊ້າງ ເພີ່ມ-ຖອດທີ່ຢູ່ IPv6 ແລະ static route, ບໍ່ແມ່ນໃຊ້ `ip` ຫຼື `ifconfig`.

- ເພີ່ມທີ່ຢູ່ ຈະເປີດ `IFA_F_NODAD`, ຫຼຸດ latency ຂອງ DAD.
- ສ່ອງທີ່ຢູ່ ແລະ route ຈະ refresh ເວລາເປີດ, interface up/down ແລະ prefix conflict; ເພີ່ມປົກກະຕິຈະທັດທິຕາມ kernel confirmation, ຖອດທີ່ຢູ່ຈະຫຼັງຈາກນັ້ນ refresh route snapshot, ເພາະວ່າ kernel ຈະ unpin preferred source ຂອງ pinned route ພ້ອມກັນ.
- ທີ່ຢູ່ໜຶ່ງຈະຮອງ prefix ໜຶ່ງປະເພດໆ; ເພີ່ມ prefix ແປງໃນທີ່ຢູ່ດຽວກັນ ຈະຖອດກ່ອນ ແລ້ວເພີ່ມ, ຖອດຈະກຳໄຂ preferred source ຂອງ pinned route.
- metric `0` ຈະ normalize ເປັນ kernel default priority `1024`.
- ຖອດ route ໃນ snapshot ທີ່ບັນທຶກໄວ້ເທົ່ານັ້ນ; route ທີ່ມີຕົ້ນທາງດຽວກັນແຕ່ສ້າງໂດຍລະບົບ ຫຼື process ແປ ບໍ່ຈະຖືກກຳໄຂຜິດ.
- ປິດ offload ຈະກຳໄຂ device mask.

## ການໃຊ້

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // ທີ່ຢູ່ ແລະ route ຈະມີປະສິດທິພາບຕໍ່ໄປຮອດ interface ໃນສະຖານະ up ແລ້ວ.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kernel ບໍ່ໄດ້ຕົກລົງ UDP segmentation offload, ຕອກສົ່ງຈະບໍ່ coalesce UDP datagram.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // ແຕ່ລະຄູ່ສາຍຄວນ bind ໄດ້ແຕ່ລະ core ແຍກຕົກແຍກ; ນີ້ສະແດງພຽງແຕ່ recv batch ຂອງຄູ່ສາຍໜຶ່ງ.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

ການຈັດການເພີ່ມ-ຖອດທີ່ຢູ່ ແລະ route:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Preferred source ຕ້ອງເປັນທີ່ຢູ່ທີ່ໄດ້ກຳນົດໄວ້ໃນ interface ນີ້ແລ້ວ.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## ເອກະສິດ

ເປີດ `/dev/net/tun`, `TUNSETIFF`, ແກ່ MTU ແລະ flag ຂອງ interface, ຕົກລົງທີ່ຢູ່ ແລະ route ຜ່ານ netlink ຕ້ອງມີ `CAP_NET_ADMIN`, ປົກກະຕິເຮັດເປັນ root.

ເມື່ອເອກະສິດບໍ່ພຽງພໍ OS error ຈະ map ເປັນ `TunError::PermissionDenied`. crate ບໍ່ຈະ escalate ດ້ວຍຕົນເອງ; ຕ້ອງການ escalate ຫຼື ເຮັດເປັນ service, ສາມາດໃຊ້ [elev](https://crates.io/crates/elev) ພ້ອມກັບ `hot` feature ຂອງ `itun` ໄດ້.

## ຕົວຕໍ່

### `LinuxTun::open`

ສ້າງອຸປະກອຍ ແລະ ຜະລິດ `(LinuxTunCtl, Vec<LinuxTunQueue>)`. ກຳນົດບໍ່ຖືກ, ຈຳນວນຄູ່ສາຍຫຼາຍກວ່າ 256, header reserve ເຊັກສະໜາມບໍ່ພໍ virtio header, geometry ຫຼາຍກວ່າ pool block ຫຼື OS ຕື່ນຜິດພາດ ຈະກັບຄຳ error.

### `LinuxTunQueue`

ທີ່ real ສຳລັບ `TunQueue<Batch = PktBatch>`, ສະໜບາຍ `queue_idx`, `recv_batch`, `send_batch`. ຄູ່ສາຍຄວນ bind ໄດ້ແຕ່ລະ core ແຍກຕົກແຍກ.

### `LinuxTunCtl::set_up`

ໃຊ້ `SIOCGIFFLAGS` / `SIOCSIFFLAGS` ເພື່ອກັບສະວິດ `IFF_UP` ເທົ່ານັ້ນ, ຮອງ flag ອື່ນໆໄວ້, ແລະ refresh ສ່ອງທີ່ຢູ່ ແລະ route.

### `LinuxTunCtl::udp_gso`

ສະແດງວ່າ device ຮັບ `TUN_F_USO6` ຫຼືບໍ່. ສະເພາະເປັນ true ອ່ອນ, ຕອກສົ່ງຈະ coalesce UDP segmentation.

### ຕົວ real ຂອງ `TunCtl` ສຳລັບ `LinuxTunCtl`

ສະໜບາຍ `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU ບໍ່ສາມາດສູງກວ່າຄ່າທີ່ເປີດ; ທີ່ຢູ່ ແລະ route ທີ່ຖອດຈະທັດທິຕາມ identity ຂອງ device, ບໍ່ມີຕ້ອງໜ້າຈະຖືກຊອບເປັນສຳເລັດ.

## ການຄາດ

- [itun_trait](https://crates.io/crates/itun_trait): ຄູ່ສາຍ, ການຈັດການ ແລະ ປະເພດທີ່ຢູ່.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, ແຍກປະເພນ IPv6, checksum ແລະ GRO/GSO.
- [hio](https://atomgit.com/net3/hio): ຕົວ real ຂອງ `watch` feature ທີ່ໃຫ້ fd ready wait.
- [libc](https://crates.io/crates/libc): TUN ioctl ແລະ netlink syscall.

## ລາຍລະອຽດການທົດລອງປະສິດທິພາບ

${ ./bench/detail.md }

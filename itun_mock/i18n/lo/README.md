# itun_mock

ຊົງຈັດສຶມູ virtual NIC ທີ່ສາມາດເຄື່ອນໄຫວໄດ້ໂດຍບໍ່ຕ້ອງການອຳນາດພິເສດ ແລະສາມາດເຄື່ອນໄຫວໄດ້ທັງສອງທາງ.

ເຊື່ອມຕໍ່ virtual link ສອງຕາໜ່າງໃນ memory ໂດຍບໍ່ຕ້ອງການອຳນາດ admin, kernel driver ຫຼືອຸປະກອນຕົວຈິງ, ກໍ່ສາມາດຮັບໃຊ້ process ເຕັມຂອງ packet receiving, filtering, traffic distribution, backpressure ແລະ control plane ໄດ້.

ຕອບຄຳຕ້ອງການສຳລັບ unit tests, ຕົວຢ່າງ ແລະ benchmark suite, ແລະສາມາດເຄື່ອນໄຫວໄດ້ໃນ Miri ເຊັ່ນກັນ.

## ຄວາມສາມາດຫຼັກ

### ຕົ້ນຕໍ່ຝ່

`MockTunPair::new` ສ້າງທັງສອງຕົ້ນຕາມ `TunCfg`. ທຸກຕົ້ນມີ control plane ແລະ `queue_cnt` queue ໃນຕົນເອງ; ເມື່ອບໍ່ໄດ້ໃສ່ຊື່ ທັງສອງຕົ້ນຈະໄດ້ຊື່ແຍກກັນແມ່ນ `mock0` ແລະ `mock1`, ເມື່ອໃສ່ຊື່ແລ້ວ ທັງສອງຕົ້ນຈະໃຊ້ຊື່ດຽວກັນ ເພາະອ້າງເຖິງ virtual link ດຽວກັນ.

queue ແກ້ວໂດຍໃຊ້ `Rc<RefCell<..>>`, ທັງໝົດ `!Send`, ເນື່ອງຈາກແກ້ວໂດຍໃຊ້ single-thread runtime ດຽວກັນ ຕ້ອງເກືອບໄວ້ໃນ thread ທີ່ສ້າງມັນ.

### ດ້ານຂໍ້ມູນ

packet ທີ່ສົ່ງໄປຫາຕົ້ນໜຶ່ງຈະຜ່ານ noise ແລະ MTU filter ຂອງຕົ້ນນັ້ນກ່ອນ, ຈາກນັ້ນຈະຖືກ hash ໂດຍ IPv6 5-tuple ແລ້ວສົ່ງໄປຫາ queue ໃດໜຶ່ງຂອງຕົ້ນກົງກັນ, ແກ້ວ RSS behavior ຂອງ multi-queue NIC ຕົວຈິງ.

pool block ຖືກ move ທາງດ້ານກົງກັນໂດຍກົງ, round-trip ມີພຽງ move pointer ວິນາທີດຽວ, ບໍ່ເຮັດ copy payload bytes; ເມື່ອຜູ້ຮັກສາ block ບໍລິສັດສຸດທ້າຍ release, ມັນຈະກັບໄປ pool ດີ.

ແຕ່ລະ queue ສາມາດເກັບ `QUEUE_CAP` (64) ຕົວ packet:

- `send_batch` ນຳຮັບພຽງ prefix ທີ່ແຕ້ມໄດ້ ແລະໄດ້ຖືກ route ຕາມລຳດັບ; ຖ້າ packet ທີ່ມີຫຼາຍທີ່ສຸດກໍ່ບໍ່ແຕ້ມໄດ້ ກັບຄືນ 0, ອື່ນໆຈະຍັງຢູ່ໃນ batch.
- `recv_batch` ຢຸນຂ້າງ queue ທີ່ບໍ່ມີ, ຈົນກວ່າຕົ້ນກົງກັນຈະ write ແລ້ວ wake up, ສາມາດໃຊ້ສຳລັບ verify backpressure ແລະ cancellation safety.

ທັງສອງດ້ານ (send ແລະ recv) ຈະເຮັດ noise ແລະ over-MTU filter; backend ຕົວຈິງເຮັດພຽງແຕ່ recv ດ້ານ, ແຕ່ຕົວແທນຂອງເຮົາເຂັ້ມກວ່າ.

recv ໂດຍກົງ reuse `PktMeta` ຂອງຜູ້ສົ່ງ, ລວມທັງ `net_id` ແລະ GSO descriptor, ບໍ່ແກ້ວ reconstruction ຂອງ descriptor ໃນອຸປະກອນຕົວຈິງ; test ທີ່ເຂົ້າໃຈ cross-device metadata ຈະເຮັດວຽກພຽງແຕ່ໃນຕົວແທນເທົ່ານັ້ນ.

ຈຳນວນ queue ຕາມທາງດ້ານແຕ່ລະເທົ່າໃຫ້ `queue_cnt` ເນື່ອງຈາກມັນແທນ Linux ເທົ່ານັ້ນ; macOS ແລະ Windows backend ຕົວຈິງຈະເປີດພຽງ queue ໃດໜຶ່ງ.

### ດ້ານຄວບຄຸມ

`MockTunCtl` ບໍລິສັດ MTU, virtual IPv6 address ແລະ route table ໃນ memory, ສາມາດ read ດີໄດ້ real-time ເພື່ອ verify ຜົນກະທົບຂອງ dynamic control; semantics ລວມກັບ backend ຕົວຈິງ:

- ໜຶ່ງ address ໜຶ່ງ prefix, ໜຶ່ງ destination prefix ໜຶ່ງ route, ຕັດອອກໂດຍ identity.
- Link-local, multicast, loopback ແລະ unspecified address ຈະກັບຄືນ `NotSupported`.
- ຕັດ address ຈະ clear preferred source ຂອງ route ທີ່ມີ pin.
- `add_route` ຈະ replace ຕາແດ່ສັດແຕ່ metric ບໍ່ດຽວກັນ, ລວມກັບ Linux ແລະ Windows; macOS ຈະ hold ຕາແດ່ດົງມຸ້ງ, ເພື່ອປ່ຽນ metric ຕ້ອງໃຊ້ `sync_route_li` ດັ້ງຜ່ານ delete ໜຶ່ງຊັ້ງ ແລະ add ໜຶ່ງຊັ້ງ.
- `del_route` ຕັດອອກໂດຍ destination prefix, ລວມກັບ macOS ແລະ Windows; Linux ຕັດໂດຍ destination ແລະ metric ແລະຕັດພຽງ snapshot row.
- ແກ້ວ prefix ບໍ່ clear preferred source, ລວມກັບ macOS ແລະ Windows; Linux ຈະ clear.
- `norm_route` ບໍລິສັດ metric `0` ໃຫ້ `1024` ໂດຍ Linux.

ຕົວແທນໃຊ້ Linux metric folding rule, ເຮັດໃຫ້ declaration ດຽວກັນສາມາດ compare ສູງກັນໃນ backend ສາມຕົ້ນ; `del_addr` ຈະ clear preferred source ຂອງ route ທີ່ມີ pin, ລວມກັບ Linux ແລະ macOS. ເມື່ອຕ້ອງການ Linux route deletion semantics ທີ່ເຂັ້ມ, ໃຊ້ device stub ໃນ mux test.

ເມື່ອເປີດ ຈະ validate `vnet_hdr` 10-byte header reserved area ແລະ queue count cap 256, ລວມກັບ Linux; `set_mtu` ຈະ refuse ຂະໜາດທີ່ນ້ອຍກວ່າ IPv6 minimum ຫຼືໃຫຍ່ກວ່າ MTU ທີ່ເປີດໄວ້: recv window ໄດ້ກຳນົດໄວ້ເມື່ອເປີດ, ລວມກັບອຸປະກອນຕົວຈິງ ສາມາດ add width ໄດ້ພຽງແຕ່ໂດຍ reopen.

## ການໃຊ້

ກະບົບລຳດັບຂ້າງລຸ່ງສອດຄ່ອງກັບ `examples/pair_echo.rs`: ເພີ່ມ address ໃຫ້ຕົ້ນໜຶ່ງ, ສົ່ງ IPv6/UDP packet ທາງດ້ານຈາກຕົ້ນອີກ, ແລ້ວຮັບ ແລະ read control plane ທີ່ຕົ້ນກົງກັນ.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// ສ້າງ IPv6/UDP packet ໜຶ່ງຕົ້ນ; simulated device ຈະ filter ແລະ distribute ໂດຍ IPv6 header ເທົ່ານັ້ນ.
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

    // ຕົ້ນກົງກັນຈະ hash ໂດຍ IPv6 5-tuple, single-queue ຈະ drop ເຂົ້າ queue ດັ່ງກ່າວ.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "ສົ່ງ {sent} packet, ຮັບ {got} packet, payload ທີ່ໃຫຍ່ {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, address={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## ເອກະສານ

### `MockTunPair::new`

ສ້າງທັງສອງຕົ້ນຕາມ configuration; ຖ້າ configuration ບໍ່ຖືກຕ້ອງ, recv geometry ບໍ່ແຕ້ມໄດ້ໃນ pool block, `vnet_hdr` header reserved area ນ້ອຍກວ່າ 10 bytes, queue count ເປັນ 0 ຫຼືຫຼາຍກວ່າ 256, ຈະກັບຄືນ error, ບໍ່ມີ half-built object ເຫຼືອຄ້າງ.

### `MockSide`

ທົ່ງ public ສອງຂອງຕົ້ນໜຶ່ງ: `ctl` ແມ່ນ control plane, `queue_li` ແມ່ນ queue ທີ່ຈັດຕາມ `queue_idx`.

### `MockTunQueue::rx_len`

ກັບຄືນຈຳນວນ packet ທີ່ queue ນີ້ກຳລັງ wait; test ສາມາດ check ໃຫ້ queue ບໍ່ວ່າມີ ກ່ອນທີ່ `recv_batch` ຢຸນຂ້າງ.

### `QUEUE_CAP`

ຄວາມສາມາດຂອງ recv queue ໃດໜຶ່ງ, ແກ້ວ 64.

### `MockTunCtl`

ອັດຕາ `TunCtl`, ຕັ້ງ `name`, `if_idx`, `mtu`, `set_mtu`, address ແລະ route add/delete ແລະ read ດີ, ແລະ `norm_route`; ທັງ add ແລະ delete ເປັນ idempotent, `sync_addr_li` ແລະ `sync_route_li` ສາມາດ converge ໂດຍບໍ່ຕ້ອງໃຊ້ special case.

## ຕິບ່າງ

- [itun_trait](https://crates.io/crates/itun_trait): device, queue, control plane ແລະ virtual network contract.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool block, IPv6 parsing ແລະ noise filter.
- [hio](https://atomgit.com/net3/hio): single-thread wake primitive ທີ່ `sync` feature ເຊື່ອມຕໍ່.

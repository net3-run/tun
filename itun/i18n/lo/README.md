# itun

ຫໍານົກ facade ສຳຫຼັບ NIC virtual ຂໍ້ມູນ IPv6 ທີ່ໃຊ້ໄດ້ຫຼາຍພື້ນຖານທີ່ ຕັ້ງແຕ່ [hio](https://atomgit.com/net3/hio).

ຍຶດຕົວການແຕກຕ່າງຂອງ kernel interface ລະຫວ່າງ Linux, macOS ແລະ Windows ໃຫ້ code ບໍລິການ, ໃຫ້ transmit/receive loop ທີ່ bind ກັບ core, packet pool ຕໍ່ core ໜຶ່ງ, ການຄວບຄຸມ address ແລະ route ໃນ runtime, ແລະ ຄວາມສາມາດໃຫ້ NIC virtual ໜຶ່ງຊິ້ນຮອງຮັບ virtual network ຫຼາຍຊິ້ນ.

ການປະກອບ protocol ເຊັ່ນ network, tunnel ແລະ transport ຕ້ອງອີງໃສ່ crate ນີ້ພຽງຢ່າງດຽວ, ບໍ່ຈຳເປັນຕ້ອງເລືອກ platform backend ໂດຍກົງ.

## ການທົດສອບປະສິດທິພາບ

${ ./bench.md }

## ໂຄງສ້າງ module

- [itun_trait](https://crates.io/crates/itun_trait): ການຄວບຄຸມ device IPv6, ການປ່ຽນ address/route ເປັນ dynamic, ຂໍ້ຕົກລົງ async ຂອງ `TunQueue` ແລະ `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` ຕໍ່ core ໜຶ່ງ ໂດຍ zero-clear (default ເກັດ header 128 byte ແລະ tail 32 byte), ການຖອນຕົວ filter IPv6, checksum RFC 1071 ແລະ engine GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` ເສັ້ນ queue ສະເພາະຕໍ່ core ໜຶ່ງ, `IFF_VNET_HDR` offload GSO/GRO ສຳຫຼັບ TCP/UDP, ການຄວບຄຸມ `AF_NETLINK` ແລະ `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` ເຮັດຮ່ວມກັບ `recvmsg_x` / `sendmsg_x` ສຳຫຼັບ batch vectorized I/O ແລະ BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun shared memory ring ເຊື່ອມຕໍ່ IOCP ລໍ packet, ໃຊ້ IP Helper ຕັ້ງ `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): NIC ນິ້ມມະດາ bidirectional ທີ່ definite ໂດຍບໍ່ຕ້ອງ privilege.
- [itun_mux](https://crates.io/crates/itun_mux): ຕາຕະລາງກວດ prefix overlap, control increment ໃນຕ່ຳສຸດ ແລະ flow cache splitter ຕໍ່ core ໜຶ່ງ (ເປີດໂດຍ default ດ້ວຍ feature `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): ການຍົກ privilege ແລະ system service ຫຼາຍພື້ນຖານທີ່, ການຕິດຕາມ hot upgrade ຂອງ dynamic library ແລະ executable ແລະ ການກູ້ຈັດແບບ async ສຳຫຼັບ version ເກົ່າ (ເປີດດ້ວຍ feature `hot`).

Platform backend ເລືອກດ້ວຍ compile-time alias `PlatCtl`, `PlatQueue`, `open_plat`; ແລ້ວທາງ packet ແລະ ຕາງ control ບໍ່ມີ `dyn` dispatch.

## ຄວາມກ່ຽວຂ້ອງກັບ hio

Runtime, channel ແລະ ການດູແລ signal ໄດ້ປະສານກັນໃນ [hio](https://atomgit.com/net3/hio), ການຈັດແຈກ packet block ປະສານໃນ [hio_buf](https://crates.io/crates/hio_buf).

Crate ນີ້ເປີດ feature `chan` ແລະ `signal` ຂອງ hio:

- `CtlHandle` ໃຊ້ lock-free MPMC channel ແລະ one-shot response unit ຈາກ `hio::chan`, ເພື່ອສົ່ງ control command ຈາກ core ທີ່ໃດກໍໄດ້ໄປ device core.
- `stop::ctrl_c` ໃຊ້ one-shot stop observer ຈາກ `hio::signal`, ຫຼືກັນ latch ດ້ວຍ process signal backend.

Platform backend ແຕ່ລະຊິ້ນເປີດ feature `watch`, ໃຊ້ `hio::watch::wait_raw_fd` ລໍ TUN descriptor, control socket ຫຼື Wintun event ລົມເພື່ອຈຳພັກ, ບໍ່ເຮັດ spin polling.

Code ບໍລິການອີງໃສ່ `itun` ເທົ່ານັ້ນ, ບໍ່ຈຳເປັນຕ້ອງເລືອກ ຫຼື ຕັ້ງຄ່າ platform driver ຂອງ hio ໂດຍກົງ.

## ວິທີດຳເນີນການ

`run_pinned` ຮັບ `&TunCfg` ແລະ closure ທີ່ "ສ້າງ virtual network ຕາມ index"; `serve_local` ຮັບ queue ທີ່ເປີດແລ້ວ, control plane, packet pool ແລະ virtual network ໜຶ່ງຊິ້ນ.

### `serve_local`

Thread ເຈົ້າຕົນໃຊ້ queue ໜຶ່ງຊິ້ນ, transmit/receive ກະລາຍໃນຮອບດຽວກັນ, ເໝາະສຳຫຼັບ single-core forwarding, testing ຫຼື ການຄວບຄຸມ thread ໂດຍ caller ເອກະລາດ.

Control channel ກະຕຸ້ນແບບ concurrent ທີ່ core ດຽວກັນ, ດັ່ງນັ້ນ control command ທີ່ submit ຈາກ local ຫຼື cross-core ຈະຕະເຊື່ອ control core, ບໍ່ຕ້ອງ timer-based polling.

### `run_pinned`

ຄຳນຸດ core ໂດຍ `queue_cnt`. Virtual network ຂອງແຕ່ລະ core ຈະຖືກສ້າງໂດຍ closure ຕາມ index; closure ຈະຖືກຕິດຕັ້ງ 2 ເທື່ອ: ກ່ອນເປີດ device ຈະອ່ານພຽງ `Vnet::spec` ເພື່ອເຊັ່ນ geometry ທີ່ບໍ່ພໍ, ກັບສ້າງ instance ທີ່ຈະດຳເນີນການແທ້ ທີ່ core ນັ້ນ. Constructor ບໍ່ສາມາດຕົກແປດ exclusive resource, ເພາະ probe instance ຈະຖືກ dispose ຕາມ.

ການສຳປະທານ queue count ກັບ core count:

- ເມື່ອ backend ຜະລິດ queue count ເທົ່າກັບ core count, ແຕ່ລະ core ຈະໃຊ້ queue ໜຶ່ງຊິ້ນ, ດຳເນີນ device ໂດຍກົງ.
- ເມື່ອ backend ໃຫ້ queue ໜຶ່ງຊິ້ນ (`utun`, Wintun), core index 0 ຈະມີ device, ແລະ fan-out packet ໄປ core ອື່ນ ໂດຍ hash ຂອງ flow.
- Queue count ທີ່ບໍ່ແມ່ນ core count ແລະ ບໍ່ແມ່ນ 1 (0, ຫຼື ຫຼາຍກວ່າ 1 ແຕ່ບໍ່ເທົ່າ core count) ຈະເບິ່ງວ່າ backend ບໍ່ support, ບອກ error ໂດຍກົງ, ບໍ່ແບ່ງ queue ທີ່ເຫຼືອໃຫ້ core ຫຼາຍຊິ້ນ.

Fan-out routing key ແມ່ນ unidirectional five-tuple hash, ທິດທາງສອງຂອງ connection ໜຶ່ງຊິ້ນຈະຕົກຢູ່ core ອາດຕ່າງກັນ, ດັ່ງນັ້ນ per-flow state ຕ້ອງແຍກຕາມ direction.

ເມື່ອ fan-out channel ແຊ່, ຈະ drop packet ຕາມ NIC, ບໍ່ block control core. Uplink response ຕໍ່ batch ຈະໃຊ້ພຽງໆ `64 - 64/(core count+1)`, ໃຫ້ core ເຈົ້າຕົນມີ exit space.

Direct, fan-out owner ແລະ worker core ຂອງ exit ແລະ receive/downstream ເຮັດ concurrent polling: `poll_tun_tx` ທີ່ `Pending` ດົນຍັງສາມາດ receive packet ແລະ ຕອບ stop; ຕ້ອງ cancellable. ຫຼັງ `Ok(0)`, ລໍ next receive, response ຫຼື downstream event ແລ້ວຈຶ່ງ poll ໃໝ່.

### ການກວດສອບ geometry

Geometry ຂອງ receive buffer ຖືກຕັດສິນໂດຍ `TunCfg`, `Vnet::spec` ສາມາດ demand ໄດ້ພຽງໜ້ອຍກວ່າ ຫຼື ເທົ່າກັບ. ເມື່ອ header reserve, tail reserve ຫຼື MTU ຫຼາຍກວ່າ config value, `run_pinned` ຈະ reject network ນັ້ນກ່ອນເປີດ device, ບໍ່ໃຫ້ block ທີ່ແຄບກວ່າໄດ້ສົ່ງບັນທຶກ.

`serve_local` ບໍ່ຮັບ `TunCfg`, ການປຽບທຽບນີ້ເປັນໜີ້ໜ້າຂອງ caller.

### ການ stop ແລະ error

ເມື່ອ core ໜຶ່ງຊິ້ນ stop (error ຫຼື stop), ຈະ broadcast stop ໄປ core ອື່ນ, direct ແລະ fan-out ເພິດທົດກັນ.

ຫຼັງ stop ເປັນ, ຈະກັບ error ຂອງ failed core ທີ່ index ຕ່ຳສຸດ, ບໍ່ແມ່ນ core ທີ່ fail ກ່ອນໃນ time; `Closed` ໃຊ້ພຽງເປັນ fallback, ຖ້າມີ error ແທ້ຈິງຈະກັບ error ແທ້ຈິງ.

`run_pinned` ເອງບໍ່ມີ stop parameter, stop source ບໍ່ complete, ດັ່ງນັ້ນສິ້ນສຸດດ້ວຍ error ເທົ່ານັ້ນ. ຕ້ອງການ stop ແບບ clean ໃຊ້ `run_pinned_with_stop`, ຫຼັງຈົບແຕ່ລະ core ເຮັດ `on_detach` ດຽວ ແລະ ກັບ `Ok(())`.

## ການ stop ແບບ graceful

`run_pinned_with_stop` ຮັບ stop factory. Factory ຖືກຕິດຕັ້ງຕໍ່ core ໜຶ່ງຊິ້ນ, ແຕ່ເມື່ອ **future ທີ່ໃດກໍໄດ້** complete, runner ຈະ broadcast stop event ໄປ core ອື່ນ; stored permit ຂອງ `Notify::notify_one` ພໍໃຫ້ cover window "ຍັງບໍ່ poll", ແຕ່ `notify_waiters` ຈະ drop event ເມື່ອບໍ່ມີ waiter.

`itun::stop::ctrl_c` complete ທີ່ Ctrl+C ເທື່ອງຄັ້ງ, Unix ຍັງຮັບ `SIGTERM` ດ້ວຍ. ຕ້ອງ arm ທີ່ first poll ໃນ hio runtime; backend ທີ່ arm signal ບໍ່ໄດ້ ຈະເຮັດໃຫ້ future pending ຄືແຕ່, ເຮັດໃຫ້ device ຍັງດຳເນີນການ, ບໍ່ແທນ signal infrastructure ທີ່ຂາດດ້ວຍ silent stop.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // Factory ຖືກຕິດຕັ້ງຕໍ່ core ໜຶ່ງຊິ້ນ; future ທີ່ໃດ complete ຈະ stop core ທັງໝົດ.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Control plane ຢູ່ພຽງ core ທີ່ມີ control handle ເທົ່ານັ້ນ. Core ນັ້ນຈະສືບຕໍ່ process command ຄືແຕ່ core ອື່ນ `on_detach` ຈົບ; ລໍ port close ມີ 5 ວິນາທີ cap, ດັ່ງນັ້ນແຕ່ລະ core ສາມາດ clean address ແລະ route ໃນ detach. ແຕ່ call return ຍັງຂຶ້ນກັບ future ຂອງແຕ່ລະ core, ຖ້າ network ຕົນເອງບໍ່ return ເພື່ອເອກະລັກບໍ່ແມ່ນ cancel.

`serve_local` ຍັງຮັບ `stop` future ດ້ວຍ. ຕົວຢ່າງ local mock stop ຕົວເຕັມ ເບິ່ງ `examples/ctrl_c.rs`.

ເມື່ອຕ້ອງການ poll ໃນ render loop ໂດຍບໍ່ລໍ future, ໃຊ້ `CtrlC` latch ຂອງ [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arm Ctrl+C ແລະ Unix SIGTERM ໃນ hio runtime.
  if !sig.watch_shutdown() {
    // Thread ເຈົ້າຕົນບໍ່ຢູ່ໃນ hio runtime, signal ຍັງບໍ່ arm.
    return;
  }
  loop {
    // Render ຟຣເອມໜຶ່ງ; ຕໍ່ໆເມື່ອ atomic read ໜຶ່ງຄັ້ງ, ບໍ່ສ້າງ future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ແລະ `hio_ctrl_c` ຫຼືກັນ signal backend ເດືອກັນ. ຖ້າບໍ່ເອີ້ງ `watch` / `watch_shutdown`, ການມີ latch ເອງບໍ່ install process handler, ແລະ ບໍ່ມີ global side effect.

## ການຄວບຄຸມ dynamic

ແຕ່ລະ entry ຈະໃຫ້ `CtlHandle` ທີ່ clone ໄດ້ ໄປ virtual network. Downstream task ສາມາດ add/remove virtual IPv6 address ແລະ route ຫຼື adjust MTU ໃນ runtime.

Handle submit command ໜຶ່ງ ແລະ ລໍ control core apply: lock-free ທັງໆ, command ຖືກ move ບໍ່ແມ່ນ copy, queue ຖືກ allocate ພຽງເມື່ອ resize.

- Handle ທີ່ສ້າງສຳຫຼັບ run ທີ່ຊົບແລ້ວ ຈະກັບ `Closed` ລິເວັດ.
- Handle ທີ່ສ້າງເມື່ອຍັງບໍ່ມີ runner ທີ່ມີ control service ຈະລໍ run ຕໍ່ໄປ, ເພາະນັ້ນແມ່ນເວລາ control core ມີຢູ່ ແລະ process command.
- Control service ຕັ້ງແຫ່ງ current generation ແລະ ເປີດ new generation ທີ່ງອບ ເມື່ອ run ຈົບ, ດັ່ງນັ້ນ late submit ທີ່ race ຈະໄດ້ `Closed` ບໍ່ແມ່ນ never respond.

## ຕົວຢ່າງການໃຊ້

### ການກຳນົດ virtual network ຕົນເອງ ແລະ ການຄວບຄຸມ dynamic

Implement `Vnet` ເພື່ອ process IPv6 packet ຈາກ kernel, ແລະ ໃຊ້ `CtlSink` ເພື່ອ add/remove address, route ຫຼື adjust MTU ໃນ runtime:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // ຂຽນ virtual IPv6 address ຕົ້ນຕໍ ເມື່ອ mount.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // ຕິດ encapsulation marker ໃນ reserved tail ໂດຍບໍ່ຕ້ອງ move payload.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // ອັບ address, route ແລະ adjust MTU ເທື່ອງຄັ້ງໃນ first packet, batch ຕໍ່ໆບໍ່ repeat syscall.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

ຕົວຢ່າງ runnable ຕົວເຕັມ ເບິ່ງ `examples/echo_mock.rs`.

### ດຳເນີນການ local

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` ຢູ່ `itun::mock`, ບໍ່ re-export ທີ່ crate root; `CtlServer`, `serve_local`, `run_pinned_with_stop` ເອີ້ງກະຈາຍຈາກ `itun` root ດຽວ.

### ການ fan-out virtual network ຫຼາຍຊິ້ນໃຊ້ NIC ໜຶ່ງຊິ້ນ

Module `mux` ທີ່ເປີດໂດຍ default ໃຊ້ `ClaimTable` ກວດ prefix overlap ແລະ issue control increment ໃນຕ່ຳສຸດ, ໃຊ້ `MuxRouter` ລັງ flow cache ເພື່ອ dispatch ໄປ virtual network ທີ່ກົງກັນ:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // ຂໍ້ມູນທີສາມແມ່ນ MTU ຂອງ device ເອງ: ຫຼັງ virtual network ທີ່ declare MTU ທີ່ສຸດຮອດ exit, ໃຊ້ມັນຖືມູ່.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

ຕົວຢ່າງເຕັມ ເບິ່ງ `examples/mux_demo.rs`.

## ຂໍ້ຕົກລົງ interface

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

ດຳເນີນ queue ໜຶ່ງຊິ້ນ ແລະ virtual network ໜຶ່ງຊິ້ນ ທີ່ core ເຈົ້າຕົນ. ກ່ອນ check `Vnet::spec` ຂອງ pool block ບໍ່ພໍ, ຈຶ່ງ mount network, transmit/receive ກະລາຍ, ຫຼັງ stop ຫຼື error ຈະເຮັດ `on_detach`. Loop error ບອກກ່ອນ, ບໍ່ດັ່ງນັ້ນບອກ detach error.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

ດຳເນີນຕາມ `queue_cnt` pin core, ຕໍ່ core ໜຶ່ງ virtual network ໜຶ່ງຊິ້ນ. `Placement` ເລືອກ CPU, default ຈະແຍບ physical performance core. ບໍ່ມີ stop source ຈະ return ໄດ້ພຽງ device error ຫຼື fan-out worker core ຈົບ.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

ເຊັ່ນກັບ `run_pinned`, ແຕ່ຕໍ່ core ຈະໄດ້ stop future ໜຶ່ງຊິ້ນ; ຕາບອດ complete ຈະ broadcast stop, ສິ້ນສຸດດ້ວຍ `Ok(())`. Core count, topology ແລະ geometry ຈະ check ກ່ອນເປີດ device.

### `CtlServer::new`

Wrap sync device control handle ທີ່ເປີດແລ້ວ. ຕໍ່ device core ໜຶ່ງ ຕ້ອງມີ service instance ຫຼາຍຕໍ່ 1 ຊິ້ນ.

### `CtlServer::handle`

ສ້າງ `CtlHandle` ທີ່ຊີ້ current control generation. ຫຼັງ run ຈົບ handle submit command ຈະກັບ `Closed`; handle ທີ່ສ້າງກ່ອນ run ຈະລໍ run ຕໍ່ໄປ.

### `CtlServer::ctl`

Borrow sync device handle ທີ່ service ລັກ, ໃຊ້ໄດ້ config ກ່ອນ run ຫຼື read back ຫຼັງ run.

### `CtlHandle`

Implement `CtlSink`, `'static + Send + Sync + Clone`. `submit` ແທັ້ງ `CtlCmd` ໄປ lock-free queue ແລະ complete ຫຼັງ control core apply; address, route ແລະ MTU shortcut methods ມີໃນ `CtlSink`.

### `stop::ctrl_c`

ລໍ Ctrl+C ເທື່ອງຄັ້ງ, Unix ລໍ `SIGTERM` ດ້ວຍ. ໃຊ້ເປັນ factory ຂອງ `run_pinned_with_stop` ຫຼື stop future ຂອງ `serve_local`. ບໍ່ມີ signal backend ທີ່ໃຊ້ໄດ້ ຈະ pending ຄືແຕ່.

### `open_plat`

ເປີດ device ຕາມ target platform ແລະ ກັບ `(PlatCtl, Vec<PlatQueue>)`. Linux ຈະ bring up interface; macOS ເປີດ queue ກ່ອນ ແລ້ວສ້າງ control plane ຈາກ name; Windows ເປີດ ຫຼື ສ້າງ Wintun adapter ແລະ session.

### `PlatCtl` / `PlatQueue`

Compile-time selected platform control handle ແລະ queue type: Linux ແມ່ນ `LinuxTunCtl` / `LinuxTunQueue`, macOS ແມ່ນ `MacTunCtl` / `MacTunQueue`, Windows ແມ່ນ `WinTunCtl` / `WinTunQueue`. ທັງສອງ implement `TunCtl` ແລະ `TunQueue<Batch = PktBatch>` ຕາມລໍດັ່ງກັນ.

### `Error`

Facade layer error: `Tun(TunError)` forward contract failure, `Io(std::io::Error)` forward runtime ຫຼື device OS failure.

### `Result`

`Result<T>` ແມ່ນ alias ຂອງ `std::result::Result<T, Error>`, `serve_local`, `run_pinned` ແລະ `run_pinned_with_stop` ໃຊ້ມັນ.

## Feature ທີ່ເລືອກໄດ້

- `mux` (default): re-export `itun_mux` ເປັນ `itun::mux`, ໃຊ້ NIC ໜຶ່ງຊິ້ນ ຮອງຮັບ virtual network ຫຼາຍຊິ້ນ.
- `mock`: re-export `itun_mock` ເປັນ `itun::mock`, ໃຫ້ test device ທີ່ບໍ່ຕ້ອງ privilege. `MockTunPair` ເອີ້ງໄດ້ພຽງຈາກນີ້.
- `hot`: re-export `elev` ດ້ວຍຄືເດີມ; re-export `hotup` ເປັນ `itun::hot`, re-export `hotup::abi` ເປັນ `itun::abi`, ໃຊ້ສຳຫຼັບ privilege, system service, dynamic library ແລະ executable hot upgrade.
- `full`: ເປີດ `mux`, `hot` ແລະ `mock` ດ້ວຍກັນ.

## ລາຍເລກປະສິດທິພາບ

${ ./bench/detail.md }

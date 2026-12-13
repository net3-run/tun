# itun

ไลบรารี facade สำหรับ virtual NIC IPv6 แบบครอสแพลตฟอร์มบน [hio](https://atomgit.com/net3/hio).

ซ่อนความแตกต่างของ kernel interface ระหว่าง Linux, macOS และ Windows จาก business code พร้อมให้ TX/RX loop ที่ pin กับ core, single-core packet pool, การควบคุม address และ routing แบบ runtime รวมถึงความสามารถให้ virtual NIC ตัวเดียวรองรับ virtual network หลายเครือข่าย.

การ implement โปรโตคอลระดับ network, tunnel และ transport ใช้แค่ dependency crate นี้ ไม่ต้องเลือก platform backend โดยตรง.

## การวัดผล performance

${ ./bench.md }

## โครงสร้าง module

- [itun_trait](https://crates.io/crates/itun_trait): การควบคุมอุปกรณ์ IPv6, การแก้ไข address/routing แบบ dynamic, สัญญา async ของ `TunQueue` และ `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` แบบ zero-clear single-core (default: header reserve 128 bytes, trailer reserve 32 bytes), IPv6 parse filter, RFC 1071 checksum และ GRO/GSO engine.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` queue แยกอิสระต่อ core, `IFF_VNET_HDR` offload GSO/GRO สำหรับ TCP/UDP, การควบคุมด้วย `AF_NETLINK` และ `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` ควบคู่ `recvmsg_x` / `sendmsg_x` สำหรับ batch vectorized TX/RX และ BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun shared memory ring ต่อ IOCP เพื่อรอ package, IP Helper กำหนดค่า `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): NIC จำลองแบบ deterministic สองทางโดยไม่ต้องการ privilege.
- [itun_mux](https://crates.io/crates/itun_mux): ตารางตรวจสอบ prefix overlap, control increment แบบ minimal และ flow-cache demultiplexer แบบ single-core (enable เป็น default ตาม feature `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): การยกระดับ privilege และ system service แบบครอสแพลตฟอร์ม, การเฝ้าดู hot upgrade ของ dynamic library และ executable พร้อม reclaim เวอร์ชันเก่าแบบ async (enable ตาม feature `hot`).

Platform backend ถูกเลือกโดย compile-time alias `PlatCtl`, `PlatQueue`, `open_plat` ทั้ง packet path และ control path ไม่มี `dyn` dispatch.

## ความสัมพันธ์กับ hio

Runtime, channel และ signal handling ได้รวมอยู่ใน [hio](https://atomgit.com/net3/hio) แล้ว ส่วน packet block allocation รวมอยู่ใน [hio_buf](https://crates.io/crates/hio_buf).

Crate นี้ enable feature `chan` และ `signal` ของ hio:

- `CtlHandle` ใช้ lock-free MPMC channel และ one-shot ack unit จาก `hio::chan` เพื่อส่ง control command จาก core ใด ๆ ไปยัง device core.
- `stop::ctrl_c` ใช้ one-shot shutdown observer จาก `hio::signal` โดยแชร์ latch เดียวกับ process signal backend.

Platform backend แต่ละตัว enable feature `watch` และใช้ `hio::watch::wait_raw_fd` รอดู TUN descriptor, control socket หรือ Wintun event พร้อมใช้ โดยไม่ busy-poll.

Business code dependency แค่ `itun` ไม่ต้องเลือกหรือ configure hio platform driver โดยตรง.

## วิธีใช้งาน

`run_pinned` รับ `&TunCfg` และ closure ที่ "สร้าง virtual network จาก index" ส่วน `serve_local` รับ queue ที่เปิดไว้แล้ว, control plane, packet pool และ virtual network ตัวหนึ่ง.

### `serve_local`

Thread ปัจจุบันผูกกับ queue เส้นเดียว TX/RX สลับกันในแต่ละรอบ เหมาะกับ single-core forwarding, การทดสอบ หรือกรณีที่ caller จัดการ thread เอง.

Control channel ถูกขับแบบ concurrent บน core เดียวกัน ดังนั้น control command ที่ submit จาก local หรือข้าม core จึง wake control core ได้โดยไม่ต้อง timed poll.

### `run_pinned`

รันแบบ pin core ตาม `queue_cnt` Virtual network ของแต่ละ core สร้างโดย closure ตาม index; closure จะถูกเรียกสองครั้ง: ก่อนเปิดอุปกรณ์จะอ่านแค่ `Vnet::spec` เพื่อปฏิเสธ geometry ที่ไม่พอ จากนั้นสร้าง instance ที่แท้จริงบน core นั้น Constructor ห้ามผูก exclusive resource เพราะ probe instance จะถูกทิ้งทันที.

ความสัมพันธ์ระหว่างจำนวน queue กับจำนวน core:

- เมื่อ backend คืนจำนวน queue เท่ากับจำนวน core แต่ละ core จะผูก queue เส้นเดียวและ drive อุปกรณ์โดยตรง.
- เมื่อ backend expose queue แค่เส้นเดียว (`utun`, Wintun) core 0 ถืออุปกรณ์ และใช้ flow hash fan-out package ไป core อื่น.
- จำนวน queue ที่ไม่ใช่จำนวน core และไม่ใช่ 1 (0, หรือมากกว่า 1 แต่ไม่เท่ากับจำนวน core) ถือว่า backend ไม่รองรับ จะ error ตรง ๆ ไม่พยายามแบ่ง queue ที่เหลือให้หลาย core.

คีย์การกำหนดเส้นทางแบบ fan-out เป็นแฮชห้าส่วนแบบทิศทางเดียว ซึ่งทำให้ทิศทางทั้งสองของคอนเนคชันเดียวกันตกไปอยู่ที่คอร์ที่แตกต่างกัน ดังนั้นสถานะของแต่ละโฟลว์จึงต้องถูกแยกตามทิศทาง

เมื่อ channel ของ fan-out path เต็ม จะจัดการเหมือน NIC drop package โดยไม่ block control core คำตอบขาออกแต่ละ batch ใช้ไม่เกิน `64 - 64/(จำนวน core+1)` เพื่อเว้นที่สำหรับทางออกของ core เอง.

ทางออกของ direct, fan-out owner และ working core ถูก poll แบบ concurrent กับรับ package/ขาลง: `poll_tun_tx` ที่ `Pending` นาน ๆ ยังรับ package และตอบสนอง shutdown ได้ ต้อง cancellable ได้ หลังคืน `Ok(0)` ต้องรอรับ package, package ตอบกลับ หรือขาลง event ถึงจะ poll ใหม่.

### การตรวจสอบ geometry

Geometry ของ receive buffer ถูกกำหนดโดย `TunCfg` ส่วน `Vnet::spec` ขอได้น้อยกว่าเท่านั้น เมื่อ header reserve, trailer reserve หรือ MTU เกินค่าที่ configure `run_pinned` จะปฏิเสธ virtual network นั้นก่อนเปิดอุปกรณ์ ไม่ส่ง block ที่แคบกว่าที่ promise ให้.

`serve_local` ไม่มี `TunCfg` การเปรียบเทียบนี้เป็นหน้าที่ของ caller.

### Shutdown และ error

เมื่อ core ใด ๆ สิ้นสุด (error หรือ stop) จะ broadcast stop ให้ core อื่นทั้ง direct และ fan-out มีพฤติกรรมเดียวกัน.

เมื่อทั้งหมดสิ้นสุดจะคืน error ของ core ที่ index น้อยที่สุดที่ล้มเหลว ไม่ใช่ตัวที่ล้มเหลวก่อนในเชิงเวลา; `Closed` เป็น fallback เท่านั้น หากมี error ที่แท้จริงจะคืน error นั้น.

`run_pinned` ตัวเองไม่มี stop parameter, stop source ไม่เคย complete ดังนั้นจบได้เฉพาะด้วย error หากต้องการ clean shutdown ใช้ `run_pinned_with_stop` หลังสิ้นสุดแต่ละ core จะผ่าน `on_detach` ปกติและคืน `Ok(())`.

## Shutdown แบบ graceful

`run_pinned_with_stop` รับ stop factory Factory ถูกเรียก core ละครั้ง แต่**future ตัวใดก็ตาม**ที่ complete runner จะ broadcast stop event ให้ core อื่น; storage permit ของ `Notify::notify_one` ครอบคลุมช่วง "ยังไม่ได้ poll" พอ แต่ `notify_waiters` จะ drop event เมื่อไม่มี waiter.

`itun::stop::ctrl_c` complete เมื่อ Ctrl+C ครั้งแรก และตอบสนอง `SIGTERM` บน Unix ด้วย ต้อง poll ครั้งแรกใน hio runtime จึงจะ arm; backend ที่ arm signal ไม่ได้จะทำให้ future pending ตลอดเวลา ทำให้อุปกรณ์ยังทำงานอยู่ แทนที่จะกลายเป็น silent shutdown เมื่อไม่มี signal facility.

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
  // factory ถูกเรียก core ละครั้ง; เมื่อ future ตัวใด complete จะหยุด core ทั้งหมด
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Control plane มีเฉพาะบน core ที่ถือ control handle Core นั้นจะประมวลผล command จนกว่า `on_detach` ของ core อื่นจะเสร็จ; การรอ port ปิดมี upper limit 5 วินาที แต่ละ core จึง cleanup address และ routing ได้ใน detach แต่การคืนของ call ยังขึ้นอยู่กับ future ของแต่ละ core เสร็จหรือไม่ virtual network ที่ไม่ return จะไม่ถูก cancel บังคับ.

`serve_local` รับ `stop` future เช่นกัน ตัวอย่าง local mock shutdown ครบถ้วนอยู่ที่ `examples/ctrl_c.rs`.

เมื่อต้องการ poll ใน render loop โดยไม่รอ future ให้ใช้ `CtrlC` latch ของ [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // arm Ctrl+C และ Unix SIGTERM ภายใน hio runtime
  if !sig.watch_shutdown() {
    // thread ปัจจุบันไม่อยู่ใน hio runtime signal ยังไม่ arm
    return;
  }
  loop {
    // render หนึ่งเฟรม; อ่านแบบ atomic ครั้งเดียวต่อเฟรม ไม่สร้าง future
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` และ `hio_ctrl_c` แชร์ signal backend ตัวเดียวกัน ตราบใดที่ไม่เรียก `watch` / `watch_shutdown` การถือ latch ไม่ install process handler และไม่เกิด global side effect.

## การควบคุมแบบ dynamic

ทุก entry point ส่ง cloneable `CtlHandle` ให้ virtual network downstream task สามารถเพิ่ม/ลบ virtual IPv6 address และ routing หรือปรับ MTU ระหว่างอุปกรณ์ทำงานอยู่.

handle ส่ง command หนึ่งคำสั่งแล้วรอ control core apply: lock-free ตลอดทาง command ถูก move ไม่ใช่ copy queue allocate เฉพาะตอนขยาย.

- handle ที่สร้างจากการ run ที่จบแล้วจะคืน `Closed` ทันที.
- handle ที่สร้างก่อน runner ถือ control service จะรอการ run ถัดไป เพราะนั่นคือเวลาที่ control core มีอยู่และประมวลผล command.
- Control service จะปิด generation ปัจจุบันแล้วเปิด generation ว่าง generation ใหม่เมื่อ run สิ้นสุด ดังนั้น submission ที่ช้าจาก race condition จะได้รับ `Closed` แทนที่จะไม่ตอบตลอด.

## ตัวอย่างการใช้งาน

### Custom virtual network และการควบคุมแบบ dynamic

Implement `Vnet` เพื่อประมวลผล IPv6 packet จาก kernel และใช้ `CtlSink` เพิ่ม/ลบ address, routing หรือปรับ MTU แบบ runtime:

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
    // เขียน virtual IPv6 address เริ่มต้นตอน attach
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // เพิ่ม encapsulation marker ใน reserved trailer in-place ไม่ต้องย้าย payload data
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // เพิ่ม address, routing และปรับ MTU หนึ่งครั้งตอน package แรก; batch ถัดไปไม่เรียก system call ซ้ำ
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

ตัวอย่าง runnable ครบถ้วนอยู่ที่ `examples/echo_mock.rs`.

### การรันแบบ local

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

`MockTunPair` อยู่ใน `itun::mock` ไม่ได้ re-export ที่ crate root ส่วน `CtlServer`, `serve_local`, `run_pinned_with_stop` import จาก `itun` root ได้โดยตรง.

### การ demultiplex virtual network หลายเครือข่ายบน NIC ตัวเดียว

Module `mux` ที่ enable โดย default ใช้ `ClaimTable` ตรวจสอบ prefix overlap และส่ง control increment แบบ minimal แล้วกระจายผ่าน `MuxRouter` ตาม flow cache ไป virtual network ที่เกี่ยวข้อง:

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
  // พารามิเตอร์ตัวที่สามคือ MTU ของอุปกรณ์เอง: ใช้ฟื้นฟูค่าเมื่อ virtual network สุดท้ายที่ declare MTU ออกไป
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

ตัวอย่างครบถ้วนอยู่ที่ `examples/mux_demo.rs`.

## Interface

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

ขับเคลื่อน queue เส้นหนึ่งและ virtual network ตัวหนึ่งบน core ปัจจุบัน ตรวจสอบว่า `Vnet::spec` พกได้ด้วย block ใน pool ก่อน แล้วจึง attach network สลับ TX/RX เมื่อ stop หรือ error ให้รัน `on_detach` ถ้า loop ล้มเหลว report นั้นก่อน ถ้าไม่ใช่ report detach failure.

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

รันแบบ pin core ตาม `queue_cnt` แต่ละ core มี virtual network ตัวหนึ่ง `Placement` เลือก CPU โดย default ยอมรับ physical performance core ก่อน ถ้าไม่มี stop source จะคืนค่าได้เฉพาะเมื่ออุปกรณ์ error หรือ fan-out working core สิ้นสุด.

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

เหมือน `run_pinned` แต่แต่ละ core ได้รับ stop future ตัวหนึ่ง เมื่อตัวใด complete จะ broadcast stop และจบด้วย `Ok(())` จำนวน core, topology และ geometry จะตรวจสอบก่อนเปิดอุปกรณ์.

### `CtlServer::new`

ห่อ synchronous device control handle ที่เปิดไว้แล้ว แต่ละ device core ควรมี service instance ตัวเดียวเท่านั้น.

### `CtlServer::handle`

สร้าง `CtlHandle` ที่ชี้ไป control generation ปัจจุบัน หลัง run สิ้นสุด command ที่ submit จาก handle นี้จะคืน `Closed`; handle ที่สร้างก่อน run เริ่มจะรอ run ถัดไป.

### `CtlServer::ctl`

ยืม synchronous device handle ที่ service ถืออยู่ ใช้ได้ทั้ง configure ก่อน run หรือ read กลับหลัง run.

### `CtlHandle`

implement `CtlSink`, `'static + Send + Sync + Clone` `submit` ส่ง `CtlCmd` เข้า lock-free queue และ complete เมื่อ control core apply แล้ว; shortcut methods สำหรับ address, routing และ MTU ให้โดย `CtlSink`.

### `stop::ctrl_c`

รอ Ctrl+C ครั้งแรก และรอ `SIGTERM` บน Unix ด้วย ใช้เป็น factory ของ `run_pinned_with_stop` หรือ stop future ของ `serve_local` ถ้าไม่มี signal backend ใช้งานได้จะ pending ตลอดเวลา.

### `open_plat`

เปิดอุปกรณ์ตาม target platform และคืน `(PlatCtl, Vec<PlatQueue>)` Linux จะ raise interface; macOS เปิด queue ก่อนแล้วสร้าง control plane จากชื่อ; Windows เปิดหรือสร้าง Wintun adapter และ session.

### `PlatCtl` / `PlatQueue`

ประเภทรูปแบบ control handle และ queue ของ platform ที่เลือกตอน compile: Linux ใช้ `LinuxTunCtl` / `LinuxTunQueue`, macOS ใช้ `MacTunCtl` / `MacTunQueue`, Windows ใช้ `WinTunCtl` / `WinTunQueue` ทั้งคู่ implement `TunCtl` และ `TunQueue<Batch = PktBatch>` ตามลำดับ.

### `Error`

Error ระดับ facade: `Tun(TunError)` ครอบคลุม contract failure, `Io(std::io::Error)` ครอบคลุม OS failure ของ runtime หรืออุปกรณ์.

### `Result`

`Result<T>` เป็น alias ของ `std::result::Result<T, Error>` ใช้ใน `serve_local`, `run_pinned` และ `run_pinned_with_stop`.

## Feature ทางเลือก

- `mux` (default): re-export `itun_mux` เป็น `itun::mux` รองรับ virtual network หลายเครือข่ายบน NIC ตัวเดียว.
- `mock`: re-export `itun_mock` เป็น `itun::mock` ให้ test device ที่ไม่ต้องใช้ privilege `MockTunPair` import จากที่นี่เท่านั้น.
- `hot`: re-export `elev` ตามเดิม; re-export `hotup` เป็น `itun::hot` และ `hotup::abi` เป็น `itun::abi` สำหรับ privilege escalation, system service และ hot upgrade ของ dynamic library กับ executable.
- `full`: enable `mux`, `hot` และ `mock` พร้อมกัน.

## รายละเอียดการวัดผล performance

${ ./bench/detail.md }

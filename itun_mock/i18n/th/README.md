# itun_mock

ซิมูเลเตอร์การ์ดเครือข่ายเสมือนแบบสองทางที่ทำงานได้โดยไม่ต้องใช้สิทธิ์พิเศษ

ต่อ LINK เสมือนสองเส้นเข้าด้วยกันในหน่วยความจำ ทำให้รันกระบวนการรับแพ็คเก็ต กรอง แยกสาย backpressure และฝั่งควบคุมได้ครบวงจร โดยไม่ต้องใช้สิทธิ์ผู้ดูแลระบบ ไดรเวอร์เคอร์เนล หรืออุปกรณ์จริง

เหมาะสำหรับการทดสอบหน่วย ตัวอย่าง และชุด benchmark สามารถรันภายใต้ Miri ได้ด้วย

## ความสามารถหลัก

### จุดปลายแบบคู่

`MockTunPair::new` สร้างทั้งสองฝั่งตาม `TunCfg` แต่ละฝั่งมีฝั่งควบคุมอิสระและคิวจำนวน `queue_cnt` หากไม่ได้ตั้งชื่อ ฝั่งทั้งสองจะถูกตั้งชื่อว่า `mock0` และ `mock1` ตามลำดับ หากตั้งชื่อแล้ว ฝั่งทั้งสองจะแชร์ชื่อเดียวกัน เพราะอธิบายลิงก์เสมือนเส้นเดียวกัน

คิวอาศัย `Rc<RefCell<..>>` ทั้งวัตถุเป็น `!Send` สอดคล้องกับรันไทม์แบบเธรดเดียวที่มันทดแทน จึงต้องอยู่ในเธรดที่สร้างมัน

### ฝั่งข้อมูล

แพ็คเก็ตที่ส่งไปยังฝั่งหนึ่งจะผ่านตัวกรองสัญญาณรบกวนและ MTU ของฝั่งนั้นก่อน จากนั้นถูกแฮชด้วย IPv6 five-tuple แล้วส่งเข้าคิวใดคิวหนึ่งของฝั่งตรงข้าม จำลองพฤติกรรม RSS ของการ์ดเครือข่ายหลายคิวจริง

บล็อกพูลถูกส่งมอบโดยตรงระหว่างสองฝั่ง รอบไป-มาเคลื่อนย้ายเพียงหนึ่งตัวชี้ ไม่คัดลอกไบต์เพย์โหลด เมื่อผู้ถือสุดท้ายของบล็อกปล่อย บล็อกจะกลับเข้าพูลเดิม

แต่ละคิวเก็บแพ็คเก็ตได้สูงสุด `QUEUE_CAP` (64) แพ็คเก็ต:

- `send_batch` จะรับเฉพาะโพรฟิกซ์ที่บรรจุได้และได้รับการกำหนดเส้นทางตามลำดับแล้วเท่านั้น หากแพ็กเก็ตแรกบรรจุไม่ได้จะคืนค่า 0 ส่วนที่เหลือจะยังคงอยู่ในแบตช์
- `recv_batch` จะ suspend บนคิวว่าง จนกว่าฝั่งตรงข้ามจะเขียนและปลุก ใช้ยืนยัน backpressure และความปลอดภัยของการยกเลิกได้

ทั้งฝั่งส่งและฝั่งรับทำการกรองสัญญาณรบกวนและเกิน MTU backend จริงกรองเฉพาะฝั่งรับเท่านั้น ส่วนตัวจำลองเข้มงวดกว่า

ฝั่งรบัใช้ `PktMeta` ของฝั่งส่งโดยตรง รวมถึง `net_id` และ GSO descriptor โดยไม่จำลองการสร้าง descriptor ใหม่เหมือนอุปกรณ์จริง การทดสอบที่พึ่งพามิเตสดาตาข้ามอุปกรณ์จึงใช้ได้เฉพาะกับตัวจำลอง

จำนวนคิวแต่ละฝั่งเท่ากับ `queue_cnt` อย่างเคร่งครัด กรณีการใช้งานแยกสายหลายคิวจึงเป็นตัวแทนของ Linux เท่านั้น backend จริงของ macOS และ Windows เปิดเพียงคิวเดียว

### ฝั่งควบคุม

`MockTunCtl` ดูแลรักษา MTU ที่อยู่ IPv6 เสมือน และตารางรูตในหน่วยความจำ สามารถอ่านกลับแบบเรียลไทม์เพื่อยืนยันผลของ dynamic control ความหมายสอดคล้องกับ backend จริง:

- ที่อยู่หนึ่งต่อ prefix หนึ่ง ปลายทาง prefix หนึ่งต่อรูตหนึ่ง การลบเป็นไปตาม identity
- ที่อยู่ link-local multicast loopback และ unspecified คืนค่า `NotSupported`
- การลบที่อยู่จะล้าง preferred source ของรูตที่ถูก pin
- `add_route` จะแทนที่แถวเฉพาะเมื่อ metric ต่างไป สอดคล้องกับ Linux และ Windows; macOS เก็บแถวเดิมไว้ การเปลี่ยน metric ต้องใช้ `sync_route_li` ลบครั้งหนึ่งและเพิ่มครั้งหนึ่ง
- `del_route` ลบตาม destination prefix สอดคล้องกับ macOS และ Windows; Linux ลบตาม destination บวก metric และลบเฉพาะแถว snapshot
- การเปลี่ยน prefix ไม่ล้าง preferred source สอดคล้องกับ macOS และ Windows; Linux จะล้าง
- `norm_route` ตาม Linux จะ fold metric `0` เป็น `1024`

ตัวจำลองใช้กฎ metric folding ของ Linux เพื่อให้การประกาศเดียวกันเปรียบเทียบข้าม backend ทั้งสามได้สอดคล้อง; `del_addr` จะล้าง preferred source ของรูตที่ถูก pin สอดคล้องกับ Linux และ macOS หากต้องการ semantic การลบรูตแบบ Linux อย่างเคร่งครัด ให้ใช้ device mock ใน mux test

ตอน open จะตรวจสอบ header reservation 10 ไบต์ของ `vnet_hdr` และขีดจำกัดจำนวนคิว 256 ให้สอดคล้องกับ Linux `set_mtu` จะปฏิเสธค่าที่ต่ำกว่าค่าขั้นต่ำของ IPv6 หรือสูงกว่า MTU ตอนเปิด: ไซส์ window การรับแพ็คเก็ตถูกกำหนดตอนเปิดแล้ว เหมือนอุปกรณ์จริง ต้องเปิดใหม่เท่านั้นที่จะขยายได้

## การใช้งาน

ขั้นตอนด้านล่างสอดคล้องกับ `examples/pair_echo.rs`: เพิ่มที่อยู่ให้ปลายด้านหนึ่ง ส่งแพ็กเก็ต IPv6/UDP จากปลายอีกด้านหนึ่ง จากนั้นรับที่ฝั่งตรงข้ามและอ่านกลับคอนโทรลเพลน

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// สร้างแพ็คเก็ต IPv6/UDP; อุปกรณ์จำลองกรองและแยกสายตาม header IPv6 เท่านั้น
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

    // ฝั่งตรงข้ามส่งตาม hash ของ IPv6 five-tuple เมื่อมีคิวเดียวจะลงคื่อนี้อย่างแน่นอน
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "ส่งแพ็คเก็ต {sent} รับแพ็คเก็ต {got} เพย์โหลดแรก {} ไบต์",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={} ที่อยู่={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## อินเทอร์เฟซ

### `MockTunPair::new`

สร้างสองฝั่งตามการตั้งค่า หาก config ไม่ถูกต้อง เรขาคณิตการรับแพ็คเก็ตใส่บล็อกพูลไม่ลง `vnet_hdr` header reservation น้อยกว่า 10 ไบต์ หรือจำนวนคิวเป็น 0 หรือเกิน 256 จะคืนค่า error โดยไม่ทิ้งวัตถุที่สร้างครึ่งคันไว้

### `MockSide`

ฟิลด์สาธารณะสองฟิลด์ของหนึ่งฝั่ง: `ctl` คือฝั่งควบคุม `queue_li` คือคิวเรียงตาม `queue_idx`

### `MockTunQueue::rx_len`

คืนจำนวนแพ็คเก็ตที่รออยู่ในคิวนี้ ณ ปัจจุบัน การทดสอบสามารถยืนยันว่าคิวไม่ว่างก่อนที่ `recv_batch` จะ suspend

### `QUEUE_CAP`

ความจุของคิวรับแต่ละคิว ค้างที่ 64

### `MockTunCtl`

ใช้งาน `TunCtl` ระบุ `name`, `if_idx`, `mtu`, `set_mtu` การเพิ่ม/ลบและอ่านกลับที่อยู่และรูต รวมถึง `norm_route` การเพิ่มและลบเป็น idempotent ทั้งสอง `sync_addr_li` และ `sync_route_li` converge ได้โดยไม่ต้องมี exception พิเศษ

## dependencies

- [itun_trait](https://crates.io/crates/itun_trait): สัญญาของอุปกรณ์ คิว ฝั่งควบคุม และ virtual network
- [itun_pkt](https://crates.io/crates/itun_pkt): บล็อกพูล การวิเคราะห์ IPv6 และการกรองสัญญาณรบกวน
- [hio](https://atomgit.com/net3/hio): primitive การปลุกแบบเธรดเดียวจาก feature `sync`

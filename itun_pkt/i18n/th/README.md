# itun_pkt

พูลแพ็กเก็ต การวิเคราะห์ header การกรองสัญญาณรบกวน checksum และเอนจิน GRO/GSO สำหรับ NIC เสมือน IPv6 ล้วน

ตัวหลังแพลตฟอร์มใช้รับ-ส่งแพ็กเก็ต เน็ตเวิร์กเสมือนใช้สร้าง encapsulation และ segmentation; ทั้งสองฝั่งใช้ buffer geometry ชุดเดียวกัน เพื่อหลีกเลี่ยงการย้ายหรือ zeroing payload บน hot path

memory pool คอร์เดียวที่อิงจาก [hio_buf](https://crates.io/crates/hio_buf) จัดสรรเป็นชั้นบล็อกที่ page-aligned

## ทดสอบประสิทธิภาพ

${ ./bench.md }

## ความสามารถหลัก

### บัฟเฟอร์ไม่ zeroing

`PktPool` จำกัด `hio_buf::BufPool` ให้เหลือ 4 ชั้นขนาดที่แพ็กเก็ตต้องการ จัดสรรเสร็จใน `alloc_one` ครั้งเดียว

`PktBuf` บันทึกจุดเริ่มต้น ความยาว และช่วงที่ init แล้ว `init_lo..init_hi` บล็อกใหม่ไม่ zeroing เฉพาะเมื่อ API ต้องเปิดเผยไบต์ที่ยังไม่ได้ init เป็น `&[u8]` จึงจะเติมขอบเขตที่เกี่ยวข้อง ดังนั้นเส้นทางรับแพ็กเก็ตไม่สร้างทราฟฟิก zeroing เลย

พื้นที่สำรองหัวและท้ายเป็นเพียง pointer offset: การแก้ไข `push_head` / `pull_head`, `push_tail` / `pull_tail` ไม่ย้าย payload; `spare_head_mut` และ `spare_tail_mut` เขียนตรงเข้าพื้นที่สำรองก่อน commit

ค่าเริ่มต้น reserve หัว 128 ไบต์ ท้าย 32 ไบต์ สำรองล่วงหน้า 64 สล็อตต่อหนึ่งแบทช์ `block_byte` คืนค่าขนาดบล็อกพูลที่เรขาคณิตที่กำหนดตกอยู่ `block_cap` คืนค่าความจุ payload ของบล็อกนั้นหลังหัก head/tail reserve `cfg_fits_block` ตรวจว่าเรขาคณิตรับแพ็กเก็ตเข้าบล็อกพูลใหญ่สุดได้หรือไม่ (รวม IPv6 header ขนาดคงที่) `max_block_byte` ให้ค่าสูงสุดของบล็อกพูล

### การวิเคราะห์และการกรอง

`Ipv6View::parse` ตรวจขอบเขต IPv6 header ขนาดคงที่หนึ่งครั้ง แล้วตัด view ให้ตรงกับความยาว payload ที่ประกาศใน header; คืนค่า `None` หาก version ไม่ใช่ 6 หรือความยาวที่ประกาศเกินบัฟเฟอร์

`flow_hash` จะแฮชเฉพาะฟิลด์ที่ไม่เปลี่ยนแปลงตามแต่ละแพ็กเก็ต ได้แก่ flow label, ที่อยู่ต้นทาง/ปลายทาง, next header รวมถึงพอร์ต TCP/UDP/SCTP ที่อยู่ติดกับ fixed-length header ทันที ส่วน payload length, traffic class และ hop count จะไม่ถูกนำมาคำนวณ ดังนั้นแพ็กเก็ตขนาดต่างๆ ของโฟลว์เดียวกันจึงถูกจัดลงคิวเดียวกัน

การอ่านพอร์ตกำหนดให้ transport header ต้องอยู่ติดกับ fixed-length header ทันที หากมี extension header อยู่ `src_port` และ `dst_port` จะคืนค่า `None` โดยไม่มีการเลื่อนตำแหน่ง header

`should_keep` กรองตามไIDIปลายทางเท่านั้น เพราะไIDIปลายทางกำหนดว่าแพ็กเก็ตส่งมาหาโฮสต์นี้หรือไม่ `FilterCfg::strict` โยนทั้ง `fe80::/10` และ `ff00::/8`; แพ็กเก็ตที่ไม่ใช่ IPv6 โยนเสมอ

### ไIDI flow

`FlowKey` เป็นไIDI flow ที่ GRO กับ mux ใช้ร่วมกัน `FlowKey::new(src, dst)` สร้าง key ที่ประกอบด้วยแค่คู่ address จากสอง `u128` `addr_hash` คืนค่า hash ของคู่ address ซึ่ง flow cache ของ mux ใช้เลือกกลุ่ม ฟิลด์เหล่านี้เป็นส่วน internal ไม่อยู่ใน public interface

### Checksum

การ implement checksum ตาม RFC 1071 คำนวณผลรวม word 32-bit แบบ native endian ในช่อง accumulator `u64` 8 ตัวขนาน แล้ว fold เป็น 16-bit เพื่อหลีกเลี่ยง dependency chain ยาวและเอื้อ auto-vectorization

- `inet_csum` ผลรวมไบต์ชุดหนึ่งเข้ากับค่าเริ่มต้นที่ caller ให้มา
- `ipv6_pseudo_sum` ผลรวม IPv6 pseudo-header; `compute_partial_csum` คืนค่า partial sum ที่ hardware offload เอาไป compute ต่อได้ทันที
- `fill_l4_csum` รับแพ็กเก็ต TCP/UDP ที่ใช้ IPv6 header ขนาดคงที่ ล้างฟิลด์ checksum เป็นศูนย์ในที่เดิมแล้วเขียนค่าเต็ม; คืนค่า `false` และไม่เปลี่ยนแพ็กเก็ตเมื่อ header ถูกตัด ฟิลด์ความยาวขัดแย้งกัน หรือโปรโตคอลไม่รองรับ
- เมื่อผลเป็น 0 เขียน `0xffff` เพื่อไม่ให้อีกฝั่งตีความว่าฟิลด์ศูนย์คือ "ไม่ได้ enable checksum"

### การรวมกลุ่มฝั่งรับ

`GroTable::coalesce` รวม segment เดียวกันตาม six-tuple (รวม `NetId`) แบบ linear ภายในแบทช์ คงลำดับเดิมของแพ็กเก็ตที่รอดอยู่ คืนค่าจำนวนที่รวมหายไป

รวมเฉพาะ TCP ACK segment ที่มีข้อมูล; handshake, teardown และ segment ที่มี flag อื่นไม่เข้าร่วม UDP ไม่รวมโดยค่าเริ่มต้น `coalesce_with(batch, true)` จึงเปิดใช้ ให้ใช้กับเส้นทางส่งที่ negotiate UDP segmentation offload ไว้แล้ว

การรวมกลุ่มต้องไม่เกิน limit ความยาว payload 16-bit ของ IPv6 และ limit ของบล็อกพูล: เมื่อเกิน aggregation ปัจจุบันจบ segment ถัดไปกลายเป็น aggregation head ใหม่ แต่ละ aggregation ที่ถูกแก้ compute transport-layer checksum ใหม่แค่ครั้งเดียวตอนจบแบทช์ แพ็กเก็ตที่ไม่ได้แก้ยัง checksum เดิม

`UDP_GSO_SEG_MAX` คือจำนวน segment สูงสุดที่ kernel ยอมรับใน super-packet UDP GSO เดี่ยว (kernel เก่าคือ 64) การรวมฝั่งส่งไม่ควรเกินค่านี้

### การแบ่งส่วนฝั่งส่ง

`gso_split` ตัด super-packet TCP/UDP ตาม `PktMeta::gso_size` แล้ว append ไป output batch; segment สุดท้ายรับไบต์ที่เหลือ แต่ละ segment รับ `net_id` และ `flow_hash` จากแพ็กเก็ตต้นทาง แล้วล้าง GSO descriptor `gso_split_with` อนุญาตให้ระบุ head/tail reserve ต่อ segment เพื่อให้คิว honor สัญญาเรขาคณิตของตัวเอง

`GSO_SEG_MAX` จำกัดจำนวน segment ที่ขยายในครั้งเดียว กันไม่ให้ `gso_size` น้อยมากทำให้แพ็กเก็ตเดียวบวมเป็น allocation หมื่นครั้ง super-packet payload เป็นศูนย์ยังคงสร้างแพ็กเก็ตปกติหนึ่งใบ TCP segment จะ increment sequence number และเฉพาะ segment สุดท้ายถึงเก็บ `FIN`/`PSH`; segment แรกเก็บ `CWR`

เมื่อ segment ไม่สำเร็จ segment ล่าหน้าที่ยังถูก append ไว้แล้วใน output batch อยู่ caller ต้อง rollback หรือทิ้งแบทช์นั้น ไม่สามารถส่งของที่ไม่เสร็จขึ้นสายได้

`wire_ready` เขียนแบทช์ทั้งหมดใหม่เป็นรูปที่ส่งตรงได้เลยโดยไม่ต้องใช้ hardware offload: super-packet ถูกแทนที่ด้วย segment ตามลำดับเดิม checksum ที่ค้างอยู่ถูกเติมในที่เดิม แพ็กเก็ตที่เขียนใหม่ไม่ได้ถูกนำออกจากแบทช์ ไม่ให้ทั้งรอบล้มเหลว เพราะทุกใบที่เหลือต้องพร้อมขึ้นสายได้เลย ถ้าแบทช์ไม่มี offload packet ตรวจ descriptor แค่ครั้งเดียว ไม่แตะข้อมูล

### เครื่องมือทดสอบ

feature `test-util` ให้ packet builder `udp6`, `udp6_flow`, `tcp6` ที่ checksum ถูกต้อง และ `echo_swap` ที่สลับ address กับ port แล้ว recompute checksum ใช้ร่วมกันใน test ตัวอย่าง และ benchmark suite

## การใช้

ขั้นตอนด้านล่างตรงกับ `examples/pkt_pool.rs`: allocate แพ็กเก็ตจากพูล เขียน IPv6/UDP payload วิเคราะห์ header แล้วเติม checksum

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("ไม่ใช่แพ็กเก็ต IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // ฟิลด์ checksum เป็นศูนย์อยู่เดิม fill_l4_csum จะเติมในที่เดิม
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("คำนวณ checksum ไม่สำเร็จ".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## อินเทอร์เฟซ

### `PktPool::alloc_one`

เลือกชั้นขนาดที่เล็กที่สุดที่ใช้ได้จาก `headroom + tailroom + cap` แล้ว allocate แพ็กเก็ตว่าง คืนค่า `NoSpace` เมื่อทั้งสามเป็นศูนย์ ผลรวม overflow หรือไม่มีชั้นไหนรับไหว ชั้นอาจใหญ่กว่าที่ขอ ส่วนเกินรวมเข้า tail reserve

### `PktBuf::rx_buf_mut`

คืนค่า writable window ตั้งแต่ `head - prefix` ถึงท้ายบล็อก ไบต์ยังคงสถานะ "อาจไม่ได้ init" ตัวหลังวาง pointer อ่านของ kernel ตรงเข้า window นี้ ไม่ zeroing ก่อน

### `PktBuf::commit_rx`

หลัง receive call คืนค่า commit ไบต์ `total` ที่เขียนจริงเป็น payload แล้วเลื่อนจุดเริ่มไปข้างหน้า `prefix` เป็น method `unsafe`: เมื่อคืนค่า `true` kernel ต้อง init ไบต์ `total` ตัวแรกของ window เรียบร้อยแล้ว

### `PktBuf::put_payload`

append ไบต์ชุดหนึ่งเข้าท้าย payload เขียนตรงเข้าพื้นที่เป้าหมายโดยไม่ต้อง zeroing ล่วงหน้า พื้นที่ไม่พอคืนค่า `false` แพ็กเก็ตไม่เปลี่ยน

### `PktBatch`

`new` สำรอง slot เป็นแบทช์ล่วงหน้า `with_capacity` กำหนด capacity เอง; `drain` กับ `drain_prefix` คง vector ล่างไว้แล้วล้าง element; `retain` เก็บแพ็กเก็ตที่ตรงเงื่อนไขในที่เดิม แบทช์ implement `TunBatch` ด้วย ดังนั้น `alloc_one` allocate จากพูลที่ถือได้โดยตรง

### `Ipv6View::parse`

วิเคราะห์ IPv6 header ขนาดคงที่และตรวจความยาว payload ที่ประกาศ view ที่คืนค่า borrow prefix ของแพ็กเก็ต อ่าน/เขียนต่อควรจบ borrow ให้เร็วที่สุด

### `Ipv6View::should_keep`

ตัดสินว่าจะเก็บตามไIDIปลายทาง เทียบเท่ากับ `should_keep(pkt, cfg)` แบบ standalone อันหลังคือ combine การวิเคราะห์กับการตรวจสอบ

### `Ipv6View::flow_hash`

คืนค่า flow hash ใช้เลือกคิวและรักษา flow affinity extension header ไม่เกิด error แค่ส่วนพอร์ตถือเป็นอ่านไม่ได้

### `FlowKey`

ไIDI flow ที่ GRO กับ mux ใช้ร่วมกัน `FlowKey::new(src, dst)` สร้าง key ที่ประกอบด้วยแค่คู่ address จากสอง `u128` `addr_hash` คืนค่า hash ของคู่ address ให้ mux flow cache ใช้ bucketing ฟิลด์เหล่านี้เป็น internal ไม่อยู่ใน public interface

### `fill_l4_csum`

เติม checksum ให้แพ็กเก็ต TCP/UDP ที่ใช้ IPv6 header ขนาดคงที่ รับเฉพาะ transport header ที่ crate นี้ decode เต็มได้ โปรโตคอลอื่นหรือแพ็กเก็ตผิดรูปคืนค่า `false`

### `GroTable::coalesce`

รวมในที่เดิมและคืนค่าจำนวนที่รวม `coalesce_with(batch, udp)` ควบคุมว่าจะรวม UDP หรือไม่; เส้นทางส่งที่ไม่ได้ negotiate UDP segmentation offload ควรส่ง `false`

### `gso_split` / `gso_split_with`

ตัด super-packet ตาม descriptor แล้ว append ไป output batch ค่าเริ่มต้นใช้ reserve 128/32 ไบต์; เมื่อคิว commit เรขาคณิตอื่น ใช้ `gso_split_with`

### `GSO_SEG_MAX`

จำนวน segment สูงสุดที่ `gso_split` ครั้งเดียวขยายได้ คงที่ที่ 2048

### `wire_ready`

เขียนแพ็กเก็ตทุกใบในแบทช์ที่มี GSO หรือ checksum ค้างใหม่เป็นแพ็กเก็ตปกติที่ส่งขึ้นสายได้เลย ไม่มี offload packet ค่าใช้จ่ายแค่ตรวจ descriptor ครั้งเดียวต่อใบ

### หน้าที่ช่วยเรื่อง checksum

- `inet_csum(data, initial)`: ผลรวมไบต์ชุดหนึ่งเข้าค่าเริ่มต้น 64-bit ของ caller ตาม RFC 1071
- `csum_fold(acc)`: fold accumulator 64-bit เป็นผลรวม one's complement 16-bit
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: ผลรวม partial ของ IPv6 pseudo-header
- `compute_partial_csum(...)`: คืนค่า seed checksum ที่ hardware offload เอาไป compute ต่อได้ทันที

### ค่าคงที่โปรโตคอล

`IPV6_HDR_LEN` คือ 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` คือ 6, 17, 58 ตามลำดับ ใช้ในการสร้างแพ็กเก็ตและตรวจวิเคราะห์

### หน้าที่ช่วยเรื่องเรขาคณิตและการกรอง

- `block_byte(headroom, tailroom, mtu)`: คืนค่าขนาดบล็อกพูล (ไบต์) ที่เรขาคณิตนี้ตกอยู่ คืนค่า `None` เมื่อรับไม่ไหว
- `block_cap(headroom, tailroom, mtu)`: คืนค่าความจุ payload ของบล็อกพูลหลังหัก head/tail reserve คืนค่า `None` เมื่อรับไม่ไหว
- `cfg_fits_block(headroom, tailroom, mtu)`: ตรวจว่าเรขาคณิตรับแพ็กเก็ตเข้าบล็อกพูลใหญ่สุดได้หรือไม่ คำนวณ IPv6 header ขนาดคงที่ไว้แล้ว
- `max_block_byte()`: ค่าสูงสุดของบล็อกพูล
- `should_keep(pkt, cfg)`: วิเคราะห์และตัดสินว่าแพ็กเก็ตควรเก็บหรือไม่; `FilterCfg::strict()` โยนไIDIปลายทางแบบ link-local และ multicast

### Packet Builder สำหรับทดสอบ

feature `test-util` export `udp6`, `udp6_flow`, `tcp6` และ `echo_swap` สร้างแพ็กเก็ตที่ checksum ถูกต้อง ใช้ร่วมกันใน test ตัวอย่าง และ benchmark suite ไม่เข้า release build

## ความขึ้นต่อกัน

- [itun_trait](https://crates.io/crates/itun_trait): สัญญาของแพ็กเก็ตและแบทช์, `PktMeta` และ `TunError`
- [hio_buf](https://crates.io/crates/hio_buf): พูลบล็อกที่ page-aligned และชั้นขนาด
- [ihash](https://crates.io/crates/ihash): flow hash

## รายละเอียดการทดสอบประสิทธิภาพ

${ ./bench/detail.md }

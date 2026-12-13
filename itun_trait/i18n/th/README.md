# itun_trait

ชั้นสัญญาของ data plane และ control plane สำหรับการ์ดเครือข่ายเสมือน IPv6 ล้วน。

บัคเอนด์ของแพลตฟอร์ม เอนจินการประมวลผลแพ็กเก็ต และเครือข่ายเสมือนระดับบนขึ้นทั้งหมดขึ้นกับเฉพาะประเภทและเทรตที่นิยามไว้ที่นี่ ดังนั้นแต่ละชั้นจึงต้อง implement เพียงครั้งเดียว โดยไม่ต้องรู้ว่าการรองรับด้านล่างคือ Linux TUN, macOS `utun`, Wintun หรืออุปกรณ์จำลองในหน่วยความจำ。

crate นี้ไม่ถือครองอุปกรณ์ บัฟเฟอร์ หรือ runtime และไม่กำหนดว่าเครือข่ายเสมือนจะค้นหาที่อยู่ปลายทางอย่างไร。

ทุก method แบบ async คืนค่า `impl Future` แบบเปลือย พร้อม capture list แบบ `use<..>` ที่ระบุชัด ไม่มี `dyn`, future แบบ boxed หรือข้อจำกัด `Send`: runtime ครอบครอง core แบบเอกสิทธิ์ต่อ thread, future สามารถถือ reference แบบ `!Send` ได้ตลอดช่วง。

## ความสามารถหลัก

### แพ็กเก็ตและ batch แบบ zero-copy

`TunPkt` คงพื้นที่เขียนได้ไว้ทั้งก่อนและหลัง payload: header การห่อ nonce ของ AEAD และ authentication tag อ่าน/เขียนที่เดิมทั้งหมด ไบต์ของ payload ไม่ถูกย้าย。

`TunBatch` รับแพ็กเก็ตตามลำดับที่เข้ามา และ reuse เวกเตอร์ระดับล่าง; path การส่งเรียก `alloc_one` โดยตรงเพื่อจัดสรรจาก pool ที่ batch นั้นสังกัด โดยไม่สัมผัสตัว pool เอง。

### คิว async

`TunQueue` ให้บริการส่ง/รับแบบ batch การรับจะ append เข้า batch ที่ caller ส่งมา และคืนจำนวนที่เพิ่มใหม่ในครั้งนั้น `Ok(0)` หมายถิงว่าไม่มีแพ็กเก็ตในขณะนั้น; การ cancel future การรับต้องทำให้ batch คงสภาพเดิม เพราะ runtime จะ race กับสัญญาณ shutdown。

การส่งคืนจำนวน entry ท้ายที่อุปกรณ์ consume จริง ส่วนที่เหลือจะรอรอบถัดไป บัคเอนด์สามารถรวมแพ็กเก็ตของ flow เดียวกันได้ ดังนั้นจำนวนนี้อาจน้อยกว่าจำนวนแพ็กเก็ตที่ส่งเข้ามา การส่งล้มเหลวอาจ consume บางส่วนไปแล้ว caller จึงต้องทิ้งทั้ง batch ไม่สามารถ retry ได้ เพื่อหลีกเลี่ยงการซ้ำซ้อนบน wire。

### Control plane

`TunCtl` เป็น handle แบบ sync บน kernel ของอุปกรณ์, `CtlSink` เป็น submit port แบบ async ที่ kernel ใด ๆ ก็ถือได้, `CtlCmd` เป็นชุดคำสั่งที่ทั้งสองใช้ร่วมกัน: เพิ่ม/ลบที่อยู่ เพิ่ม/ลบ route sync ตารางทั้งใบ และปรับ MTU。

- ที่อยู่หนึ่งแห่งคงเหลือ prefix เพียงชนิดเดียว; การลบทำโดยอิงตาม identity ของที่อยู่ ถ้า entry ไม่มีอยู่แล้วถือว่าสำเร็จ。
- destination prefix ที่ถูกจัดการหนึ่งแห่งคงเหลือ route เพียงหนึ่งสาย; การลบทำโดยอิงตาม identity ถ้าไม่มีอยู่แล้วถือว่าสำเร็จ。
- แถวที่ระบบสร้างเองจะไม่ถูกลบโดย snapshot-derivation; การเพิ่ม/ลบปกติก็ไม่แก้ไขแถวของระบบ。
- `sync_addr_li` และ `sync_route_li` คือการ reconcile ทั้งเครื่อง: เปรียบเทียบตามที่อยู่หรือ destination prefix แล้วส่งเฉพาะส่วนต่าง เมื่อที่อยู่เดิมปรากฏซ้ำ ตัวสุดท้ายจะชนะ; การเปลี่ยน prefix คือลบหนึ่งครั้งบวกเพิ่มหนึ่งครั้ง。
- การเปรียบเทียบ route ทั้งสองฝั่งผ่าน `norm_route` ทั้งหมด Implementation โดย default จะ mask destination prefix เป็น network address และพับ preferred source ที่ไม่ได้ระบุเป็น `None`; Linux เพิ่มการพับ metric `0` เป็น priority default ของ kernel `1024`, ดังนั้น `metric: 0` บน Linux หมายถิง priority default ไม่ใช่ wildcard Implementation ต้องเป็น idempotent และให้ `add_route`, `del_route`, `route_li` ใช้รูปแบบเดียวกัน。

### Snapshot ของ control plane

`CtlCache` เก็บที่อยู่และ route ที่ติดตั้งแล้วของอุปกรณ์หนึ่งแห่ง ทำให้ `TunCtl::addr_li` และ `TunCtl::route_li` ไม่ต้องอ่าน kernel ทุกครั้ง。

มันดูแลรักษาเฉพาะสแนปชอตและกฎระบุตัวตนเท่านั้น ส่วนการเรียกใช้ระบบ ความเป็น idempotent ของ errno และรูปแบบที่ปรับให้เป็นมาตรฐานของแต่ละแพลตฟอร์มจะถูกจัดการไว้ที่ส่วนหลัง:

- ที่อยู่หนึ่งแห่งคงเหลือ prefix เพียงชนิดเดียว; การลบทำโดยอิงตาม identity ของที่อยู่ ลบทุกรูปแบบ prefix ของที่อยู่นั้น。
- โดย default destination prefix หนึ่งแห่งคงเหลือ route เพียงหนึ่งสาย; route ที่ถูกจัดการบน Linux แยกตาม destination prefix บวก metric, macOS, Windows และอุปกรณ์จำลอง dedupe ตาม destination prefix。
- เมื่อ overwrite ตารางทั้งใบจาก kernel จะลบเฉพาะรายการที่ซ้ำสมบูรณ์ ดังนั้น route ที่มี destination เดียวกันแต่ metric หลายค่าใน kernel ยังมองเห็นอยู่ จนกว่าบัคเอนด์จะลบแถวเก่า。
- หลังลบที่อยู่ route ที่ pin ที่อยู่นั้นจะล้างเฉพาะ preferred source ตัวแถวเองยังคงอยู่。

### วงจรชีวิตของเครือข่ายเสมือน

`Vnet` กำหนด 4 ระยะ: attach, รับแพ็กเก็ต, poll การส่ง และ detach Handle การควบคุมส่งเข้ามาตามการเรียกไม่ใช่เก็บไว้ในเครือข่าย ดังนั้นเครือข่ายจึงไม่สามารถถือ handle ที่นานกว่าอายุของอุปกรณ์。

header reservation, tail reservation และ MTU ที่ `VnetSpec` ประกาศได้ต้องน้อยกว่าหรือเท่ากับค่า config ของ `TunCfg` รูปร่างของบัฟเฟอร์รับแพ็กเก็ตขึ้นกับอุปกรณ์; `run_pinned` จะ reject การประกาศที่กว้างกว่าก่อนเปิดอุปกรณ์, `serve_local` ไม่มี `TunCfg` ให้เทียบ เป็นหน้าที่ของ caller。

### ประเภทการอธิบายแพ็กเก็ตและที่อยู่

`PktMeta` คงไม่เกิน 16 ไบต์ เก็บ flow hash, `NetId`, ขนาด GSO segment, ตำแหน่ง checksum และสถานะ แพ็กเก็ต GSO มี 3 สถานะ: ไม่มี offload และ checksum ครบ, ไม่มี offload แต่ checksum ยังต้องเติม, มี segmentation offload; เมื่อมี offload ตำแหน่ง checksum ได้จากการ derive ประเภทของ offload, `needs_csum` ไม่ได้อ้างอิงอีกต่อไป。

`Ipv6Cidr` คง host bits จากตอน construct ไว้ เพราะการประกาศที่อยู่ต้องส่งเข้า kernel แบบเดิมทั้งหมด; เฉพาะ `network` และ `Ipv6Route::masked` เท่านั้นที่ใช้ network หลัง mask เป็น identity `is_claimable` ตรวจสอบเฉพาะที่อยู่ ปฏิเสธ link-local, multicast, loopback และ unspecified address; ความยาว prefix เป็นหน้าที่ของ caller บัคเอนด์คืนค่า `NotSupported` ให้การประกาศเหล่านี้แบบเดียวกัน。

`pref_src` ของ `Ipv6Route` มีผลบน Linux, macOS; แถว forwarding ของ Windows ไม่มีฟิลด์นี้ จึงมีส่วนร่วมเฉพาะ cache diff เท่านั้น; `metric` มีผลบน Linux, Windows; packet ของ route บน macOS ไม่มีฟิลด์นี้ เช่นเดียวกันมีส่วนร่วมเฉพาะ cache diff เท่านั้น。

ค่า default ของ `TunCfg` พร้อมเปิดการ์ด IPv6 แบบ single-queue ได้ทันที: MTU 1500, header reservation 128 ไบต์, tail reservation 32 ไบต์, กรอง link-local และ multicast noise, เปิด `vnet_hdr` ชื่อจำกัดไม่เกิน 15 ไบต์ ใช้ได้เฉพาะตัวอักษร ตัวเลข `_` `-` `.` และห้ามลงท้ายด้วยจุดหรือช่องว่าง。

## Implementation แบบต่ำสุด

implement เครือข่ายที่ clear batch รับแพ็กเก็ตเพียงอย่างเดียว และประกาศที่อยู่หนึ่งแห่งตอน attach:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // เขียนที่อยู่ IPv6 เสมือนตอน attach; ถ้าล้มเหลวจะ stop การ run ในครั้ง
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // batch จะถูก reuse ถ้าเครือข่ายต้องการเก็บแพ็กเก็ตไว้ต้อง copy ออกเอง
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // คืนค่า 0 เมื่อไม่มีแพ็กเก็ตรอส่ง; path การส่งจะรอ event ถัดไปของอุปกรณ์ก่อน poll อีก
    Ok(0)
  }
}
```

## Interface

### `Vnet`

ทางเข้าเดียวของวงจรชีวิตเครือข่าย `on_attach` และ `on_detach` สำเร็จโดย default; `on_tun_rx` และ `poll_tun_tx` ต้อง implement Runtime จะ poll การรับแพ็กเก็ตและ `poll_tun_tx` พร้อมกัน เมื่อการรับเสร็จก่อนจะทิ้ง future การส่ง ดังนั้นเครือข่ายสามารถ put แพ็กเก็ตเข้า batch ล่วงหน้าได้ แต่แพ็กเก็ตทุกตัวที่อยู่ใน batch แล้วต้องส่งแยกเดี่ยวได้。

### `VnetSpec`

ประกาศ header reservation, tail reservation และขนาดแพ็กเก็ตสูงสุดที่เครือข่ายต้องการ ค่า default ตรงกับ `TunCfg`。

### `TunQueue`

คิวของอุปกรณ์ `recv_batch` cancel ได้เฉพาะในขั้นตอนที่รอแพ็กเก็ต; `send_batch` ไม่รับประกัน cancel safety ทิ้งเฉพาะตอน teardown อุปกรณ์。

### `TunCtl`

Handle ควบคุมแบบ sync `apply_cmd` dispatch `CtlCmd` ไปยัง method เฉพาะ; `sync_addr_li` และ `sync_route_li` ให้การ reconcile แบบ minimal diff; `norm_route` กำหนดรูปแบบที่อุปกรณ์เก็บ route。

### `CtlSink`

Submit port ควบคุมแบบ async `submit` ส่งคำสั่งหนึ่งและ complete หลังอุปกรณ์ apply แล้ว; method อื่น ๆ เป็น wrapper สั้น ๆ ของการดำเนินการชื่อเดียวกันบน `TunCtl` การ sync ตารางทั้งใบคือการ reconcile ทั้งอุปกรณ์ เมื่อหลายเครือข่าย share อุปกรณ์เดียวกันควรเพิ่ม/ลบทีละรายการ。

### `CtlCache`

Snapshot ที่ใช้ร่วมกันของบัคเอนด์ สำหรับที่อยู่กับ route `addr_li` / `route_li` คืนค่า read-only list ที่ sort และ dedupe แล้ว; `replace_addr_li` / `replace_route_li` overwrite ด้วยตารางทั้งใบจาก kernel; `record_addr` / `forget_addr` รักษา prefix หนึ่งชุดตาม address identity, `addr` รับรูปแรกของที่อยู่นั้น, `contains_addr` ตรวจสอบว่า exact shape มีอยู่หรือไม่; `record_route` / `forget_route` รักษา route หนึ่งสายตาม destination prefix, `record_route_at` / `forget_route_at` ให้ Linux รักษาตาม destination prefix บวก metric; `route_other_metric` หาแถวเก่าที่ destination เดียวกันแต่ metric ต่าง; `clear_pref_src` ล้าง preferred source ของ route ที่ pin หลังลบที่อยู่ System call และการจัดการ errno ไม่อยู่ในประเภทนี้。

### `CtlCmd`

Enum ของคำสั่งควบคุม: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`。

### `TunPkt`

Interface แก้ไข header/tail แบบ in-place สำหรับแพ็กเก็ตเดียว แต่ละ operation ต้องสำเร็จหรือคงแพ็กเก็ตไว้เดิม: เมื่อ reservation ไม่พอจะคืนค่า `false` หรือ `None` ไม่ truncat payload。

### `TunBatch`

Batch container แบบ ordered: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one` `drop_front` ใช้ลบแพ็กเก็ตส่วนนำที่อุปกรณ์รับไปแล้ว。

### `TunCfg`

Config ของอุปกรณ์ `validate` ตรวจสอบ MTU ต่ำสุด จำนวน queue ไม่เป็นศูนย์ และความถูกต้องของชื่อ interface ก่อนเปิด; แพลตฟอร์มอาจ reject ค่าที่ประเภทนี้ยอมรับได้ โดยบัคเอนด์เฉพาะที่จะรายงาน。

### `Ipv6Cidr`

ที่อยู่พร้อมความยาว prefix รองรับ `FromStr`: ที่อยู่เปลือย parse เป็น `/128`, `addr/prefix` parse เป็น prefix ที่ตรงกัน; prefix เกิน 128 คืน `InvalidCidr` `is_claimable` ตรวจสอบว่าที่อยู่นั้นสามารถ claim ได้หรือไม่。

### `Ipv6Route`

Destination prefix, preferred source และ metric `masked` mask destination เป็น network address และพับ preferred source ที่ไม่ได้ระบุเป็น `None`。

### `NetId`

ตัวระบุเครือข่ายเสมือน ติดมากับแพ็กเก็ตเข้า `PktMeta` ให้ traffic splitter แยกเครือข่ายได้โดยไม่ต้อง parse payload ซ้ำ。

### `TunError`

ความผิดพลาดแบบ unified ของสัญญา บัคเอนด์ map การล้มเหลวของ OS เป็น semantic variants อย่าง `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` และอื่น ๆ; ข้อผิดพลาดที่จำแนกไม่ได้คงเป็น `Io`。

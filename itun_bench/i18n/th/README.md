# itun_bench

ชุดทดสอบประสิทธิภาพด้านการประมวลผลแพ็กเก็ตและ end-to-end performance ของ `itun`

รวบรวม throughput, P50/P99 latency ต่อหน่วย, RSS, context switch count และ deterministic output fingerprint อย่างเป็นระบบ รองรับทั้ง memory device แบบ non-privileged และ TUN device จริงสำหรับเปรียบเทียบกับการ implement อื่น

เป็นเครื่องมือที่ใช้ภายใน workspace เท่านั้น ไม่ออกเผยแพร่ จุดเข้าคือ `examples/bench.rs` และ `[[bench]]` สองรายการที่ระบุ `harness = false`

## การทดสอบประสิทธิภาพ

${ ./bench.md }

## วิธีใช้งานพื้นฐาน

```sh
# รัน suite ทั้งสองและส่งออกเป็น JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# ทดสอบเฉพาะการประมวลผลแพ็กเก็ต
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# เพิ่ม TUN loopback จริง; ต้องมีสิทธิ์เปิด /dev/net/tun, utun หรือ Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

สามารถรัน harness ตัวเดียวโดยตรงได้:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suite

### Suite การประมวลผลแพ็กเก็ต

ไม่เปิด device แต่ measure heat path ของ `itun_pkt` และ `itun_mux` โดยตรง

| สถานการณ์ | เนื้อหา | หน่วย |
| --- | --- | --- |
| `ipv6_parse` | วิเคราะห์ IPv6 header แบบ fixed-length และกรองตาม destination address ผสม packet ที่ route ได้, link-local และ multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | คำนวณ TCP/UDP checksum ใหม่ | `pkt` |
| `gro_tcp` / `gro_udp` | การรวม segment ฝั่งรับของ stream เดียวเป็น batch | `batch` |
| `gso_tcp` / `gso_udp` | การแบ่ง segment ฝั่งส่งของ super packet | `split` |
| `mux_cache_hit` | การ routing หลัง stream cache hit | `batch` |
| `mux_lpm_miss` | หลังล้าง cache ใช้ longest prefix match | `batch` |

### Suite End-to-end

สถานการณ์ default `serve_local` รัน full loopback บน `MockTunPair`: ฝั่งตรงข้าม inject request, virtual network แลกเปลี่ยน address และ port แล้วส่งกลับ, ฝั่งตรงข้าม consume response หนึ่ง round-trip ครอบคลุม device receive, filtering, pool allocation, network dispatch และ device send

`--real-tun` เพิ่มสถานการณ์ `real_tun` รัน loopback เดียวกันบน device จริง:

- Linux: configuration สองแบบ คือ `itun+vnet_hdr` และ `itun`
- macOS: `itun` บน `utun`
- Windows: `itun` บน Wintun

เมื่อ enable feature `cmp` สถานการณ์จริงจะรันแถว `tun-rs` สำหรับเปรียบเทียบด้วย

### เกณฑ์การวัด

แต่ละสถานการณ์ calibrate workload หนึ่ง batch ก่อน ให้ sample หนึ่งใกล้ target window จากนั้นเก็บข้อมูล 31 samples

ทั้งสอง suite คำนวณจากจำนวน bytes ของ payload ที่ device ส่งผ่านจริง ทำให้แถวจาก platform ต่างกันเปรียบเทียบได้โดยตรง

แต่ละแถวรายงาน:

- `p50_ns` / `p99_ns`: ค่ากลางและ percentile 99 ของเวลาต่อหน่วยงาน
- `mpps` / `throughput_gbps`: คำนวณจากจำนวน packet และ bytes ของ sample กลาง
- `rss_kib`: peak RSS ของ process
- `sys_cnt` / `ctx_sw`: voluntary และ involuntary context switch; Windows ไม่มี counter ที่เทียบเคียงได้ ทั้งสองคอลัมน์เป็นศูนย์เสมอ
- `parity`: deterministic fingerprint ของ output จากสถานการณ์นั้น

Fingerprint ของ end-to-end ทั้งสองสถานการณ์มาจาก bytes ที่ device ส่งกลับจริง ดังนั้น packet ที่ส่งกลับผิดจะเปลี่ยน fingerprint และหากไม่ส่งกลับ แถวนั้นจะถูก mark เป็น skip

แถวที่ไม่ถึง target round-trip, device open ล้มเหลว หรือมี error ระหว่างวัด จะถูก mark เป็น skip ทั้งแถว และไม่เข้าร่วมการเปรียบเทียบ fingerprint ของรายงาน

## พารามิเตอร์ command line

Runtime parameters อยู่หลัง `--`:

- Positional arguments `pkt`, `tun`, `all`: เลือก suite, default คือ `all`
- `--json`: พิมพ์ JSON report ออกทาง stdout สำหรับ script multi-host collection ใช้ parse
- `--real-tun`: เพิ่มสถานการณ์ device จริงที่ต้องมีสิทธิ์พิเศษ
- `--sec <วินาที>`: target window ของ sample หนึ่ง ช่วง `0.001` ถึง `1.0`, default `0.05`
- `--filter <ข้อความ>`: รันเฉพาะแถวที่ชื่อสถานการณ์หรือชื่อ implement มี substring นั้น
- `--bench`: flag ที่ Cargo ส่งให้ target `harness = false`, program จะ ignore

`--features cmp` เป็น compile-time feature ของ Cargo ไม่ใช่ runtime parameter; compile `tun-rs` comparison implementation เข้าไปใน binary

พารามิเตอร์ที่ไม่รู้จักจะถูกพิมพ์ออก stderr แล้ว ignore, wrapper script สามารถ add พารามิเตอร์ของตัวเองได้โดยไม่ทำให้การ collect ยาวนานหยุด

## JSON Report

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "รุ่น CPU"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

ฟิลด์ตัวเลขเป็นเพียง placeholder ไม่ใช่ผลที่วัดจริง

คำอธิบายฟิลด์:

- `parity`: ครอบคลุมเฉพาะแถวที่ไม่ skip เป็น `สถานการณ์/implement:fingerprint output` sorted แล้ว hash ไม่เกี่ยวกับเวลา host ต่าง build ต่าง output เหมือนกันก็ได้ค่าเดียวกัน
- `meta`: OS, architecture, parallelism ที่ใช้ และ CPU model ที่ detect ได้
- `unit`: จำนวนครั้งต่อ unit เวลา เช่น หนึ่ง packet, หนึ่ง batch หรือ หนึ่ง segment
- `iter`: จำนวน unit ใน sample หนึ่ง
- `skip`: ถ้าไม่ว่างหมายถึงแถวนั้นไม่ได้วัด ฟิลด์ตัวเลขอื่นเป็นศูนย์

แถวที่ skip ไม่เข้า fingerprint ของรายงาน: permission fail หนึ่งครั้งหรือ device busy ไม่ได้หมายความว่า output ไม่แน่นอน collection script จะเปรียบเทียบแยกว่าสถานการณ์ไหนถูก skip และเพราะอะไร

## การเก็บข้อมูลหลาย host

`bench/bench.js` ทำงานตามรายการโฮสต์ใน `~/.config/action/bench.js` โดยคอมไพล์แบบเนทีฟและเก็บข้อมูลทีละโฮสต์ เขียนรายงานดิบลง `bench/data/<โฮสต์>.json` ตรวจสอบฟิงเกอร์พรินต์ข้ามโฮสต์ก่อนอัปโหลดแผนภูมิ และเรนเดอร์ภาพรวมกับรายละเอียดใน `i18n/zh/bench.md` และ `bench/detail.md` ของแต่ละ crate ที่ถูกทดสอบ: `itun`、`itun_pkt`、`itun_mux`、`itun_bench` รวมถึงบรรดาการ์ดเครือข่ายจริงที่ตรงกับ `itun_linux`、`itun_mac`、`itun_win`。

```sh
./itun_bench/bench/bench.js                 # ทุก host ใน list
./itun_bench/bench/bench.js --local         # เฉพาะ local
./itun_bench/bench/bench.js --host n1,winyx # ระบุ host
./itun_bench/bench/bench.js --real-tun      # เพิ่มแถว device จริง และใช้ --features cmp
./itun_bench/bench/bench.js --render        # ไม่ collect, re-render จาก cache
./itun_bench/bench/bench.js --offline       # เก็บ SVG link ที่มีอยู่ ไม่ upload
./itun_bench/bench/bench.js --timeout 1800  # wall-clock limit ต่อ host, default 1800 วินาที
```

การ collect เขียนผ่าน staging directory ดังนั้นเมื่อ host fail หรือ timeout จะเก็บผลรอบก่อน ไม่ให้ไฟล์ที่เขียนไม่ครบปนเข้ามาในรอบนี้

- Host ที่ fail จะถูกตัดออกจากการ merge รอบนี้ host อื่นยัง validate และ render ต่อ; หยุดทั้งรอบก็ต่อเมื่อไม่มี host เหลือแม้แต่ตัวเดียว
- เปรียบเทียบ skip set, report fingerprint, shared row fingerprint ระหว่าง loopback family กับ real device family, และ internal fingerprint ของแถว real device
- `--render --offline` อ่าน cache เพื่อสร้าง table และ chart ใหม่เท่านั้น

## Device จริงและการเปรียบเทียบ

สถานการณ์จริงต้องมีสิทธิ์เปิด `/dev/net/tun` (Linux), `utun` (macOS) หรือ Wintun (Windows) และจะเปลี่ยน address กับ routing table ของ host แนะนำให้รันบน dedicated host หรือ isolated namespace

- Linux โดยทั่วไปต้องการ `CAP_NET_ADMIN`, macOS ต้องการ root, Windows ต้องการ admin
- Host ที่ไม่มีสิทธิ์จะ mark แถวจริงเป็น skip แทนที่จะ abort การ collect ทั้งรอบ
- Windows ทั้งสอง implement resolve `wintun.dll` เอง; หากต้องการ non-default location ให้ set `ITUN_WINTUN_DLL`, collection script จะส่งต่อให้ remote runtime

`tun-rs` comparison มีเฉพาะเมื่อ enable feature `cmp` ใช้ IPv6 address, MTU และ UDP loopback traffic เดียวกัน เกณฑ์การวัดตรงกับ rows ของ `itun` ทำให้ rows บน host เดียวกันเปรียบเทียบได้โดยตรง

ภาพรวมของชุดเครื่องมือชุดนี้ดูได้ที่「การทดสอบประสิทธิภาพ」ส่วนต้นของเอกสาร ส่วนสถานการณ์ทั้งหมดและรายละเอียดการ์ดเครือข่ายจริงดูได้ที่「รายละเอียดการทดสอบประสิทธิภาพ」ส่วนท้าย; บทที่สอดคล้องกันของแต่ละ crate จะถูกสร้างจากข้อมูลรอบเดียวกัน

## ทดสอบ

คำนวณที่ง่ายต่อการเกิด silent error ใน report ถูก cover ใน `tests/`: P50/P99 interpolation, rate conversion และ skip rows ไม่เข้าร่วม report fingerprint enable feature `test-util` แล้วรัน:

```sh
cargo test -p itun_bench --features test-util
```

## รายละเอียดการทดสอบประสิทธิภาพ

${ ./bench/detail.md }

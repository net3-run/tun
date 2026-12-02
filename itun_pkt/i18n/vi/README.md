# itun_pkt

Pool gói, phân tích tiêu đề, lọc nhiễu, tổng kiểm và bộ xử lý GRO/GSO cho thẻ mạng ảo thuần IPv6.

Nền tảng phía sau dùng nó để nhận/gửi gói, mạng ảo dùng nó để thực hiện đóng gói và phân đoạn; hai bên chia sẻ cùng bộ hình học đệm, tránh dịch chuyển hoặc đặt về 0 payload trên đường dẫn nóng.

Pool bộ nhớ đơn nhân dựa trên [hio_buf](https://crates.io/crates/hio_buf), phân bổ theo cấp độ khối căn chỉnh trang.

## Đánh giá hiệu năng

${ ./bench.md }

## Khả năng cốt lõi

### Đệm không đặt về 0

`PktPool` thu hẹp `hio_buf::BufPool` thành bốn cấp kích thước cần thiết cho gói, hoàn tất cấp phát với một lần `alloc_one`.

`PktBuf` ghi nhận điểm bắt đầu payload, độ dài và khoảng đã khởi tạo `init_lo..init_hi`. Khối mới không đặt về 0, chỉ khi API bắt buộc phải phơi bày byte chưa khởi tạo dưới dạng `&[u8]` thì mới bổ sung biên tương ứng, do đó đường dẫn nhận gói có thể hoàn toàn không tạo lưu lượng đặt về 0.

Đệm dự phòng đầu và cuối đều là offset con trỏ: chỉnh sửa `push_head` / `pull_head`, `push_tail` / `pull_tail` không dịch chuyển payload, `spare_head_mut` và `spare_tail_mut` ghi trực tiếp vào vùng dự phòng trước khi commit.

Dự phòng tiêu đề mặc định 128 byte, dự phòng phần đuôi 32 byte, một lô cấp phát trước 64 slot. `block_byte` trả về kích thước khối pool mà hình học cho rơi vào, `block_cap` trả về dung lượng payload của cùng khối sau khi trừ dự phòng đầu/cuối, `cfg_fits_block` xác định hình học nhận gói có vừa vào khối pool tối đa không (kể cả tiêu đề IPv6 cố định), `max_block_byte` cho biết giới hạn khối pool.

### Phân tích và lọc

`Ipv6View::parse` thực hiện một lần kiểm tra biên cho tiêu đề IPv6 cố định, và cắt view theo độ dài payload khai báo trong tiêu đề; trả về `None` nếu version không phải 6 hoặc độ dài khai báo vượt quá bộ đệm.

`flow_hash` chỉ băm các trường không thay đổi theo từng gói: nhãn luồng, địa chỉ nguồn/đích, tiêu đề tiếp theo, cùng cổng TCP/UDP/SCTP ngay sau tiêu đề cố định. Độ dài payload, lớp lưu lượng và số bước không tham gia, do đó các gói kích thước khác nhau cùng một luồng rơi vào cùng hàng đợi.

Đọc cổng yêu cầu tiêu đề tầng truyền nằm ngay sau tiêu đề cố định; khi có tiêu đề mở rộng, `src_port` và `dst_port` trả về `None`, không thực hiện đi tuần tiêu đề.

`should_keep` chỉ lọc theo địa chỉ đích vì địa chỉ đích quyết định gói có được gửi đến máy này không. `FilterCfg::strict` đồng thời bỏ `fe80::/10` và `ff00::/8`; gói không phải IPv6 luôn bị bỏ.

### Thân phận luồng

`FlowKey` là thân phận luồng dùng chung giữa GRO và mux. `FlowKey::new(src, dst)` xây dựng khóa chỉ chứa cặp địa chỉ từ hai `u128`, `addr_hash` trả về băm của cặp địa chỉ, cache luồng mux dùng nó để chọn nhóm. Các trường thuộc triển khai nội bộ, không vào giao diện công khai.

### Tổng kiểm

Triển khai tổng kiểm theo RFC 1071, cộng tổng trên 8 kênh `u64` song song với từ 32 bit endianness native, sau đó gập thành 16 bit, tránh chuỗi phụ thuộc dài và thuận lợi cho vector hóa tự động.

- `inet_csum` cộng một đoạn byte vào tổng ban đầu do người gọi cung cấp.
- `ipv6_pseudo_sum` cộng tổng giả IPv6; `compute_partial_csum` trả về tổng một phần mà thiết bị offload có thể tiếp tục tính ngay.
- `fill_l4_csum` nhận gói TCP/UDP IPv6 cố định, đặt về 0 trường tổng kiểm tại chỗ và ghi giá trị đầy đủ; trả về `false` và không sửa gói khi tiêu đề bị cắt, trường độ dài tự mâu thuẫn hoặc giao thức không hỗ trợ.
- Khi kết quả tính là 0 thì ghi `0xffff`, tránh phía đối phương giải thích trường 0 là "tổng kiểm không được kích hoạt".

### Gom nhận

`GroTable::coalesce` gộp tuyến tính theo bộ sáu (kể cả `NetId`) trong một lô các phân đoạn cùng luồng, giữ thứ tự gốc của gói sống sót, trả về số lượng bị gộp.

Chỉ gộp phân đoạn TCP ACK có data; bắt tay, ngắt chuỗi và phân đoạn có cờ khác không tham gia. UDP mặc định không gộp, `coalesce_with(batch, true)` mới kích hoạt, phục vụ đường dẫn gửi đã đàm phán offload phân đoạn UDP.

Gom nhận tuân thủ giới hạn 16 bit độ dài payload IPv6 và giới hạn khối pool: khi vượt, phiên gom hiện tại kết thúc, các phân đoạn tiếp theo thành đầu gom mới. Mỗi phiên gom bị sửa chỉ tính lại tổng kiểm tầng truyền một lần khi hết lô, gói không bị sửa giữ nguyên tổng kiểm.

`UDP_GSO_SEG_MAX` là giới hạn số phân đoạn mà kernel chấp nhận trong một siêu gói UDP GSO (kernel cũ là 64), gom phía gửi không nên vượt qua nó.

### Phân đoạn gửi

`gso_split` cắt một siêu gói TCP/UDP theo `PktMeta::gso_size` và thêm vào lô đầu ra, phân đoạn cuối lấy byte còn lại; mỗi phân đoạn kế thừa `net_id` và `flow_hash` của gói nguồn, và xóa mô tả GSO. `gso_split_with` cho phép chỉ định dự phòng đầu/cuối mỗi phân đoạn, phục vụ hàng đợi thực hiện cam kết hình học của mình.

`GSO_SEG_MAX` giới hạn số phân đoạn triển khai một lần, tránh `gso_size` cực nhỏ phóng to một gói thành hàng chục nghìn lần cấp phát. Siêu gói payload rỗng vẫn tạo một gói thường. Phân đoạn TCP tăng số thứ tự, và chỉ phân đoạn cuối giữ `FIN`/`PSH`; phân đoạn đầu giữ `CWR`.

Khi phân đoạn thất bại, các phân đoạn dẫn đầu đã thêm vào lô đầu ra vẫn tồn tại, người gọi phải hoàn tác hoặc bỏ lô đó, không được đưa nửa thành phẩm lên tuyến.

`wire_ready` viết lại cả lô thành dạng thiết bị không offload có thể gửi trực tiếp: siêu gói thay bằng phân đoạn theo thứ tự gốc, tổng kiểm cần bổ sung hoàn tất tại chỗ. Gói không thể viết lại bị xóa khỏi lô, thay vì để cả vòng thất bại, vì mỗi gói còn lại đều phải có thể lên tuyến nguyên dạng. Khi lô không có gói offload, chỉ kiểm tra mô tả một lần, không chạm dữ liệu.

### Công cụ thử nghiệm

Tính năng `test-util` cung cấp bộ dựng gói `udp6`, `udp6_flow`, `tcp6` có tổng kiểm đúng, cùng `echo_swap` hoán đổi địa chỉ và cổng rồi tính lại tổng kiểm, dùng chung cho thử nghiệm, ví dụ và bộ benchmark.

## Sử dụng

Quy trình bên dưới khớp với `examples/pkt_pool.rs`: cấp phát một gói từ pool, viết payload IPv6/UDP, phân tích tiêu đề, sau đó bổ sung tổng kiểm.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("không phải gói IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Trường tổng kiểm ban đầu bằng 0, fill_l4_csum sẽ bổ sung tại chỗ.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("tính tổng kiểm thất bại".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Giao diện

### `PktPool::alloc_one`

Chọn cấp kích thước nhỏ nhất khả dụng theo `headroom + tailroom + cap` và cấp phát một gói rỗng. Trả về `NoSpace` khi cả ba đều bằng 0, cộng vượt hoặc không có cấp nào chứa nổi. Cấp kích thước có thể lớn hơn yêu cầu, phần dôi gộp vào dự phòng đuôi.

### `PktBuf::rx_buf_mut`

Trả về cửa sổ có thể ghi từ `head - prefix` đến cuối khối, byte ở trạng thái "có thể chưa khởi tạo". Nền tảng đặt con trỏ đọc kernel trực tiếp vào cửa sổ này, không đặt về 0 trước.

### `PktBuf::commit_rx`

Sau khi gọi nhận trả về, commit `total` byte thực sự đã viết thành payload, và dịch điểm bắt đầu `prefix` về phía trước. Đây là phương thức `unsafe`: khi trả về `true`, kernel phải đã khởi tạo `total` byte đầu của cửa sổ đó.

### `PktBuf::put_payload`

Nối một đoạn byte vào cuối payload, ghi trực tiếp vào vùng đích mà không đặt về 0 trước. Trả về `false` khi không đủ chỗ, gói không thay đổi.

### `PktBatch`

`new` cấp phát trước một lô slot, `with_capacity` tự định nghĩa dung lượng; `drain` và `drain_prefix` giữ vector nền và xóa phần tử; `retain` giữ tại chỗ các gói đạt điều kiện. Lô đồng thời triển khai `TunBatch`, do đó `alloc_one` có thể cấp phát trực tiếp từ pool chủ sở.

### `Ipv6View::parse`

Phân tích tiêu đề IPv6 cố định và xác nhận độ dài payload khai báo. View trả về mượn tiền tố của gói, đọc/ghi tiếp theo nên kết thúc mượn sớm.

### `Ipv6View::should_keep`

Xác định có giữ không theo địa chỉ đích. Tương đương với `should_keep(pkt, cfg)` độc lập, cái sau chỉ là tổ hợp phân tích và xác nhận.

### `Ipv6View::flow_hash`

Trả về hash luồng, dùng để chọn hàng đợi và duy trì gắn kết luồng. Tiêu đề mở rộng không gây lỗi, chỉ phần cổng được xử lý như không đọc được.

### `FlowKey`

Thân phận luồng dùng chung giữa GRO và mux. `FlowKey::new(src, dst)` xây dựng khóa chỉ chứa cặp địa chỉ từ hai `u128`, `addr_hash` trả về băm của cặp địa chỉ, phục vụ cache luồng mux phân bucket. Các trường là triển khai nội bộ, không thuộc giao diện công khai.

### `fill_l4_csum`

Bổ sung tổng kiểm cho gói TCP/UDP IPv6 cố định. Chỉ nhận tiêu đề tầng truyền mà crate này giải mã được đầy đủ; giao thức khác hoặc gói lỗi trả về `false`.

### `GroTable::coalesce`

Gom tại chỗ và trả về số lượng gộp. `coalesce_with(batch, udp)` kiểm soát có gộp UDP không; đường dẫn gửi chưa đàm phán offload phân đoạn UDP nên truyền `false`.

### `gso_split` / `gso_split_with`

Cắt siêu gói theo mô tả và thêm vào lô đầu ra. Mặc định dùng 128/32 byte dự phòng; khi hàng đợi cam kết hình học khác thì dùng `gso_split_with`.

### `GSO_SEG_MAX`

Giới hạn số phân đoạn triển khai trong một lần `gso_split`, cố định 2048.

### `wire_ready`

Viết lại tất cả gói trong lô có GSO hoặc cần bổ sung tổng kiểm thành gói thường có thể lên tuyến. Khi không có gói offload, chi phí chỉ là kiểm tra mô tả mỗi gói một lần.

### Hàm trợ giúp tổng kiểm

- `inet_csum(data, initial)`: cộng một đoạn byte theo RFC 1071 vào tổng 64 bit ban đầu do người gọi cung cấp.
- `csum_fold(acc)`: gập bộ cộng 64 bit thành tổng bổ số 1 16 bit.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: tổng một phần của tiêu đề giả IPv6.
- `compute_partial_csum(...)`: trả về hạt giống tổng kiểm mà thiết bị offload có thể tiếp tục tính ngay.

### Hằng số giao thức

`IPV6_HDR_LEN` là 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` lần lượt là 6, 17, 58, dùng cho dựng gói và xác nhận phân tích.

### Hàm trợ giúp hình học và lọc

- `block_byte(headroom, tailroom, mtu)`: trả về số byte khối pool mà hình học này rơi vào, trả về `None` khi không chứa nổi.
- `block_cap(headroom, tailroom, mtu)`: trả về dung lượng payload của khối pool sau khi trừ dự phòng đầu/cuối, trả về `None` khi không chứa nổi.
- `cfg_fits_block(headroom, tailroom, mtu)`: xác định hình học nhận gói có vừa vào khối pool tối đa không, đã tính vào tiêu đề IPv6 cố định.
- `max_block_byte()`: giới hạn khối pool.
- `should_keep(pkt, cfg)`: phân tích và xác nhận gói có nên giữ không; `FilterCfg::strict()` bỏ địa chỉ đích link-local và multicast.

### Bộ dựng gói thử nghiệm

Tính năng `test-util` xuất `udp6`, `udp6_flow`, `tcp6` và `echo_swap`. Chúng tạo gói có tổng kiểm đúng, dùng chung cho thử nghiệm, ví dụ và bộ benchmark, không vào build phát hành.

## Phụ thuộc

- [itun_trait](https://crates.io/crates/itun_trait): hợp đồng gói và lô, `PktMeta` và `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pool khối căn chỉnh trang và phân cấp kích thước.
- [ihash](https://crates.io/crates/ihash): hash luồng.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }

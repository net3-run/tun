# itun_mock

Bộ mô phỏng thẻ mạng ảo hai chiều không cần đặc quyền.

Kết nối hai liên kết ảo trong bộ nhớ, không cần quyền quản trị, trình điều khiển kernel hay thiết bị thực, vẫn chạy được đầy đủ quy trình nhận gói, lọc, phân dòng, áp lực ngược và mặt phẳng điều khiển.

Phù hợp với đơn vị kiểm thử, ví dụ và bộ kiểm thử hiệu năng, đồng thời có thể chạy dưới Miri.

## Năng lực cốt lõi

### Đầu cuối ghép đôi

`MockTunPair::new` thiết lập hai đầu theo `TunCfg`. Mỗi đầu có mặt phẳng điều khiển độc lập và `queue_cnt` hàng đợi; khi tên trống, hai đầu lần lượt đặt tên `mock0` và `mock1`, khi cấu hình tên, hai đầu chia sẻ cùng một tên vì mô tả cùng một liên kết ảo.

Hàng đợi dựa trên `Rc<RefCell<..>>`, toàn bộ đối tượng `!Send`, nhất quán với thời gian chạy một luồng mà nó thay thế, phải giữ trên luồng đã tạo nó.

### Mặt phẳng dữ liệu

Gói gửi đến một đầu trước tiên đi qua bộ lọc nhiễu và MTU của chính đầu đó, sau đó được băm bộ năm IPv6 để chuyển đến một hàng đợi ở đầu đối diện, mô phỏng hành vi RSS của thẻ mạng đa hàng đợi thực.

Khối pool được chuyển giao trực tiếp giữa hai đầu, vòng đi-về chỉ dịch chuyển một con trỏ, không sao chép byte tải; khi chủ sở hữu cuối cùng của khối giải phóng, khối quay về pool gốc.

Mỗi hàng đợi chứa tối đa `QUEUE_CAP` (64) gói:

- `send_batch` chỉ chấp nhận tiền tố vừa chỗ và đã được định tuyến theo thứ tự; khi gói đầu tiên không vừa thì trả về 0, các gói còn lại giữ trong lô.
- `recv_batch` treo trên hàng đợi trống, cho đến khi đầu đối diện ghi và đánh thức, dùng để xác minh áp lực ngược và an toàn hủy.

Cả hai phía gửi và nhận đều thực hiện lọc nhiễu và vượt MTU; backend thực chỉ lọc ở phía nhận gói, bản giả lập chặt chẽ hơn.

Nhận gói tái sử dụng trực tiếp `PktMeta` của phía gửi, bao gồm `net_id` và mô tả GSO, không mô phỏng thiết bị thực xây dựng lại mô tả. Kiểm thử phụ thuộc siêu dữ liệu xuyên thiết bị chỉ đúng với bản giả lập.

Số hàng đợi mỗi phía chính xác bằng `queue_cnt`, do đó trường hợp phân dòng đa hàng đợi chỉ đại diện cho Linux; backend thực của macOS và Windows chỉ mở một hàng đợi.

### Mặt phẳng điều khiển

`MockTunCtl` duy trì MTU, địa chỉ IPv6 ảo và bảng định tuyến trong bộ nhớ, có thể đọc lại thời gian thực để xác minh hiệu quả điều khiển động. Ngữ nghĩa nhất quán với backend thực:

- Một địa chỉ một tiền tố, một tiền tố đích một định tuyến, xóa hiệu lực theo bản thể.
- Địa chỉ liên kết cục bộ, đa phát, vòng lặp và chưa chỉ định trả về `NotSupported`.
- Xóa địa chỉ sẽ xóa nguồn ưu tiên của định tuyến ghim.
- `add_route` chỉ thay thế dòng khi metric khác, nhất quán với Linux, Windows; macOS giữ dòng cũ, đổi metric cần một lần xóa và một lần thêm trong `sync_route_li`.
- `del_route` xóa theo tiền tố đích, nhất quán với macOS, Windows; Linux xóa theo đích cộng metric và chỉ xóa dòng snapshot.
- Đổi tiền tố không xóa nguồn ưu tiên, nhất quán với macOS, Windows; Linux sẽ xóa.
- `norm_route` theo Linux gộp metric `0` thành `1024`.

Bản giả lập lấy quy tắc gộp metric của Linux, để cùng một khai báo nhất quán trên ba backend; `del_addr` sẽ xóa nguồn ưu tiên của định tuyến ghim, nhất quán với Linux, macOS. Khi cần ngữ nghĩa xóa định tuyến Linux nghiêm ngặt, sử dụng bản giả lập thiết bị trong kiểm thử mux.

Khi mở, kiểm tra phần dự phòng 10 byte đầu của `vnet_hdr` và giới hạn trên số hàng đợi 256, nhất quán với Linux. `set_mtu` từ chối giá trị nhỏ hơn tối thiểu IPv6 hoặc lớn hơn MTU khi mở: cửa sổ nhận gói đã được xác định khi mở, giống thiết bị thực, chỉ có thể mở lại để nới rộng.

## Sử dụng

Quy trình bên dưới nhất quán với `examples/pair_echo.rs`: thêm địa chỉ cho một đầu, gửi một gói IPv6/UDP từ đầu còn lại, sau đó nhận ở đầu đối diện và đọc lại mặt phẳng điều khiển.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

//// Xây dựng một gói IPv6/UDP; thiết bị mô phỏng chỉ lọc và phân dòng theo đầu IPv6.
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

    // Đầu đối diện băm bộ năm IPv6 để chuyển, khi đơn hàng đợi thì chắc chắn rơi vào hàng đợi này.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Gửi {sent} gói, nhận {got} gói, tải đầu {} byte",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}，địa chỉ={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Giao diện

### `MockTunPair::new`

Thiết lập hai đầu theo cấu hình. Trả về lỗi khi cấu hình trái phép, hình học nhận gói không vừa khối pool, phần dự phòng đầu `vnet_hdr` không đủ 10 byte, số hàng đợi bằng 0 hoặc vượt 256, không để lại đối tượng xây dựng dang dở.

### `MockSide`

Hai trường công khai của một đầu: `ctl` là mặt phẳng điều khiển, `queue_li` là các hàng đợi sắp theo `queue_idx`.

### `MockTunQueue::rx_len`

Trả về số gói đang chờ trong hàng đợi này. Kiểm thử có thể xác nhận hàng đợi không trống trước khi `recv_batch` treo.

### `QUEUE_CAP`

Dung lượng của một hàng đợi nhận đơn, cố định 64.

### `MockTunCtl`

Triển khai `TunCtl`, cung cấp `name`, `if_idx`, `mtu`, `set_mtu`, thêm/xóa và đọc lại địa chỉ và định tuyến, cùng `norm_route`. Thêm/xóa đều idempotent, `sync_addr_li` và `sync_route_li` hội tụ không cần trường hợp đặc biệt.

## Phụ thuộc

- [itun_trait](https://crates.io/crates/itun_trait): hợp đồng thiết bị, hàng đợi, mặt phẳng điều khiển và mạng ảo.
- [itun_pkt](https://crates.io/crates/itun_pkt): khối pool, phân tích IPv6 và lọc nhiễu.
- [hio](https://atomgit.com/net3/hio): nguyên thủy đánh thức một luồng do đặc tả `sync` cung cấp.

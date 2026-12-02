# itun_linux

Backend TUN đa hàng đợi và tăng tốc offload nguyên bản trên Linux.

Sử dụng `IFF_MULTI_QUEUE` để gắn một bộ mô tả hàng đợi riêng cho từng nhân, sử dụng `IFF_VNET_HDR` để đọc và ghi header offload virtio ngay tại chỗ trong vùng dự trữ ở đầu gói, đồng thời quản lý địa chỉ IPv6 và tuyến thông qua `AF_NETLINK` nguyên bản.

Phù hợp để xây dựng mạng overlay hoặc chương trình chuyển tiếp trên Linux, trong đó mỗi nhân độc quyền sử dụng một hàng đợi và cần offload GSO/GRO cùng chi phí lời gọi hệ thống thấp.

## Đánh giá hiệu năng

${ ./bench.md }

## Khả năng cốt lõi

### Thiết bị và hàng đợi

`LinuxTun::open` tạo một giao diện TUN, trả về handle điều khiển và các hàng đợi được mở theo số lượng đã cấu hình. Hàng đợi đầu tiên chịu trách nhiệm tạo giao diện và được kernel gán tên, các hàng đợi còn lại gắn vào cùng giao diện đó; số hàng đợi tối đa là 256.

Khi bật `vnet_hdr`, mỗi hàng đợi đọc và ghi `virtio_net_hdr` 10 byte trong vùng dự trữ ở đầu gói, vì vậy vùng dự trữ đầu gói phải có ít nhất 10 byte.

Khả năng offload được thương lượng khi mở thiết bị:

- Yêu cầu `TUN_F_CSUM`, `TUN_F_TSO6` và `TUN_F_USO6`.
- Khi kernel cũ từ chối `TUN_F_USO6`, thiết bị sẽ chuyển về chế độ chỉ offload TCP nhưng vẫn có thể mở bình thường; `LinuxTunCtl::udp_gso` báo cáo khả năng sử dụng offload phân đoạn UDP.
- Khi tắt `vnet_hdr`, mặt nạ offload ở cấp thiết bị sẽ được xóa về 0 để tránh giao diện lâu dài tiếp tục sử dụng cấu hình của tiến trình trước đó.

Khi mở, `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` được dùng để giảm giới hạn tổng hợp của thiết bị xuống “khối pool − vùng dự trữ đầu gói − vùng dự trữ cuối gói”, tránh trường hợp sau khi đọc một gói tổng hợp gần 64 KiB thì không còn khối chứa phù hợp. Nếu kernel cũ không chấp nhận thuộc tính này thì bỏ qua, chỉ mất một lần tổng hợp ở sát giới hạn và không ảnh hưởng đến việc mở thiết bị.

### Nhận gói

Bộ mô tả hàng đợi được mở với `O_NONBLOCK`. Mỗi lần nhận gói sẽ thử một thao tác đọc không chặn; khi hàng đợi rỗng, bộ mô tả được chuyển cho `wait_raw_fd` của `hio` và chỉ đọc lại khi đã sẵn sàng, không thực hiện vòng lặp thăm dò liên tục.

Khi bật `vnet_hdr`, `readv` hai đoạn được sử dụng: đoạn thứ nhất đọc trực tiếp vào vùng dự trữ đầu gói, đoạn thứ hai nối với một bộ đệm tràn 64 KiB có thể tái sử dụng. Siêu gói GSO vượt quá iovec đầu tiên chỉ được sao chép một lần vào khối pool đủ sức chứa, sau đó được gửi đi xử lý như bình thường.

Sau khi nhận gói:

- Giải mã header virtio và loại bỏ khung 10 byte; các khung không thể phân tích sẽ bị loại bỏ ngay.
- Các gói có bộ mô tả GSO được chia thành những phân đoạn thông thường theo thông số hình học của hàng đợi; nếu chia thất bại, các phân đoạn đã thêm sẽ được hoàn tác.
- Đối với gói có `needs_csum`, checksum được hoàn thiện ngay tại chỗ và cờ đánh dấu được xóa.
- Lọc link-local/multicast theo địa chỉ đích, sau đó tính toán hash của luồng.

Hàng đợi vừa nhận gói sẽ thực hiện thêm vài lần thử lại ngay trước khi tạm dừng để chờ, nhằm giảm một lượt đi về lập lịch cho mỗi batch; hàng đợi rảnh sẽ tạm dừng ngay sau lần đọc rỗng đầu tiên.

Khi không có runtime `hio`, hàng đợi trả về `NotSupported` và không panic.

### Gửi gói

Khi chưa bật `vnet_hdr`, `wire_ready` được dùng trước để viết lại các gói GSO và gói đang chờ bổ sung checksum thành gói thông thường có thể đưa trực tiếp lên đường truyền.

Khi bật `vnet_hdr`:

- Trước tiên loại bỏ các bộ mô tả lỗi mà kernel sẽ từ chối, tránh để một gói khiến toàn bộ lượt ghi thất bại.
- Khi trong batch có ít nhất hai gói, các gói cùng luồng sẽ được hợp nhất, các phân đoạn nhỏ được ghép thành siêu gói để kernel phân đoạn trong một lần.
- Việc hợp nhất UDP chỉ được bật sau khi thương lượng `TUN_F_USO6` thành công.
- Mỗi gói sử dụng header scratch 10 byte thường trú để thực hiện `writev`, không sửa đổi gói ban đầu.

Khi gửi gặp `EAGAIN`, thao tác sẽ tạm dừng và chờ đến khi có thể ghi. Ghi ngắn cho thấy một phần byte đã được đưa lên đường truyền, gói đó sẽ bị loại bỏ cùng với lỗi và không được thử lại.

### Control plane

`LinuxTunCtl` thêm và xóa địa chỉ IPv6 cùng tuyến tĩnh thông qua `AF_NETLINK` nguyên bản, không gọi `ip` hoặc `ifconfig`.

- Khi thêm địa chỉ, `IFA_F_NODAD` được bật để bỏ qua độ trễ phát hiện địa chỉ trùng lặp.
- Snapshot địa chỉ và tuyến được làm mới khi mở, khi bật/tắt giao diện và khi xung đột tiền tố; các thao tác thêm thông thường được ghi nhận sau khi kernel xác nhận, còn sau khi xóa địa chỉ, snapshot tuyến được đọc lại vì kernel đồng thời sẽ gỡ nguồn ưu tiên của các tuyến được ghim.
- Mỗi địa chỉ chỉ giữ một loại tiền tố; một tiền tố khác của cùng địa chỉ sẽ được xóa trước rồi thêm lại, và thao tác xóa sẽ xóa nguồn ưu tiên của tuyến được ghim.
- Metric `0` được chuẩn hóa thành mức ưu tiên mặc định `1024` của kernel.
- Chỉ xóa các tuyến được ghi nhận trong snapshot; các tuyến có cùng đích do hệ thống hoặc tiến trình khác tạo sẽ không bị xóa nhầm.
- Khi tắt offload, mặt nạ thiết bị được xóa về 0.

## Sử dụng

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Địa chỉ và tuyến chỉ có hiệu lực sau khi giao diện ở trạng thái up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Nếu kernel chưa thương lượng offload phân đoạn UDP, phía gửi sẽ không hợp nhất các datagram UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Mỗi hàng đợi nên được gắn với nhân riêng của nó; ở đây chỉ minh họa lời gọi nhận gói trên một hàng đợi.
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

Thêm và xóa địa chỉ cùng tuyến trên control plane:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Nguồn ưu tiên phải là địa chỉ đã được khai báo trên giao diện này.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Quyền hạn

Việc mở `/dev/net/tun`, sử dụng `TUNSETIFF`, sửa đổi MTU và cờ của giao diện, cũng như thêm/xóa địa chỉ và tuyến qua netlink đều cần `CAP_NET_ADMIN`, thường phải chạy với quyền root.

Khi không đủ quyền, lỗi của hệ điều hành sẽ được ánh xạ thành `TunError::PermissionDenied`. Crate sẽ không tự nâng quyền; khi cần nâng quyền hoặc chạy dưới dạng dịch vụ, có thể sử dụng [elev](https://crates.io/crates/elev) cùng với tính năng `hot` của `itun`.

## Giao diện

### `LinuxTun::open`

Tạo thiết bị và trả về `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Trả về lỗi khi cấu hình không hợp lệ, số hàng đợi vượt quá 256, vùng dự trữ đầu gói không đủ chứa header virtio, thông số hình học vượt quá khối pool hoặc lời gọi hệ điều hành thất bại.

### `LinuxTunQueue`

Triển khai `TunQueue<Batch = PktBatch>`, cung cấp `queue_idx`, `recv_batch`, `send_batch`. Mỗi hàng đợi nên được gắn với một nhân độc lập.

### `LinuxTunCtl::set_up`

Sử dụng `SIOCGIFFLAGS` / `SIOCSIFFLAGS` để chỉ chuyển đổi `IFF_UP`, giữ nguyên các cờ khác và làm mới snapshot địa chỉ cùng tuyến.

### `LinuxTunCtl::udp_gso`

Báo cáo thiết bị có chấp nhận `TUN_F_USO6` hay không. Phía gửi chỉ hợp nhất các phân đoạn UDP khi giá trị này đúng.

### Triển khai `TunCtl` cho `LinuxTunCtl`

Cung cấp `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU không thể cao hơn giá trị khi mở; việc xóa địa chỉ và tuyến được đối chiếu theo danh tính thiết bị, và nếu đối tượng không còn tồn tại thì vẫn được xem là thành công.

## Thư viện phụ thuộc

- [itun_trait](https://crates.io/crates/itun_trait): Các kiểu hàng đợi, control plane và địa chỉ.
- [itun_pkt](https://crates.io/crates/itun_pkt): Pool, phân tích IPv6, checksum và GRO/GSO.
- [hio](https://atomgit.com/net3/hio): Chờ trạng thái sẵn sàng của file descriptor do tính năng `watch` cung cấp.
- [libc](https://crates.io/crates/libc): Các lời gọi hệ thống TUN ioctl và netlink.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }

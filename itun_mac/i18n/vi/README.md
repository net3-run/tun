# itun_mac

macOS `utun` truyền nhận vector hàng loạt và backend điều khiển BSD native.

Thông qua `recvmsg_x` / `sendmsg_x` của XNU, một lần gọi hệ thống vận chuyển tối đa 64 gói tin, dùng hai đoạn `iovec` tách biệt tiêu đề họ giao thức 4 byte với tải IPv6; đường tiếp nhận không dịch chuyển cũng không đặt không tải.

Mặt phẳng điều khiển sử dụng trực tiếp `ioctl` BSD và báo hiệu định tuyến `PF_ROUTE`, không khởi động tiến trình `ifconfig` hay `route`.

## Đánh giá hiệu năng

${ ./bench.md }

## Khả năng cốt lõi

### Truyền nhận hàng loạt

Một socket điều khiển `utun` chính là một hàng đợi, bất kể số hàng đợi được cấu hình bao nhiêu; khi cần đa lõi, tầng trên sẽ phân tán theo băm luồng trên hàng đợi đơn.

`MacTunQueue` khám phá các biểu tượng riêng `recvmsg_x` và `sendmsg_x` khi mở:

- Khi biểu tượng khả dụng, một lần gọi di chuyển tối đa 64 gói.
- Khi sandbox ẩn biểu tượng, tự động rơi xuống `recvmsg` / `sendmsg` mỗi gói một lần.

Lối tiếp nhận cấp phát trước gói từ pool, iovec thứ hai trỏ trực tiếp vào tải gói, iovec thứ nhất trỏ vào vùng scratch 4 byte của họ giao thức. Sau khi kernel ghi xong chỉ đệ trình độ dài thực tế, không sao chép, không đặt không.

Mỗi lối gửi khôi phục nhãn họ IPv6 rồi gửi bằng hai đoạn iovec; một vòng tiếp nhận sẽ ghi đè các lối scratch này, nên mỗi lần gửi đều ghi lại.

Hàng đợi trống treo nhờ chờ kqueue sẵn sàng của `hio`; hàng đợi vừa nhận gói sẽ thử lại vài lần lập tức trước khi treo. Không có runtime `hio` sẽ trả về `NotSupported`.

Chiều dài khung mà lối tiếp nhận chứa được do khối pool trừ phần dự phòng đầu và cuối quyết định, do đó `mtu_bound` có thể nhỏ hơn kích thước khối; khung vượt giới hạn sẽ không được tiếp nhận.

### Mặt phẳng điều khiển

`MacTunCtl` quản lý bật/tắt giao diện, MTU, địa chỉ IPv6 và định tuyến:

- Cờ giao diện và MTU qua `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Địa chỉ qua `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, khi thêm kèm `IN6_IFF_NODAD`.
- Định tuyến qua `RTM_ADD` / `RTM_DELETE` trên socket `PF_ROUTE`.

Đổi tiền tố địa chỉ sẽ xóa dạng cũ trước rồi thêm mới, vì Darwin chấp nhận alias thứ hai nhưng giữ mask cũ. Xóa địa chỉ không ghi đè hàng định tuyến trong kernel, chỉ xóa nguồn ưu tiên đang ghim nó trong snapshot: kernel sẽ giữ hàng đó và để hệ thống chọn nguồn khác, ghi đè lại có thể ngược tác dụng khiến định tuyến bị xóa.

Khi đổi tiền tố địa chỉ, định tuyến ghim nó sẽ được bắt trước, sau khi lắp lại địa chỉ thì cài đặt lại:

- Xóa thất bại: snapshot chuyển sang dạng không nguồn.
- Xóa thành công nhưng thêm lại có nguồn thất bại: cố gắng thêm lại một định tuyến không nguồn, tránh hố đen đích; chỉ khi lần rơi này cũng thất bại mới loại mục đó khỏi snapshot.

Snapshot định tuyến chỉ giữ một mục cho mỗi tiền tố đích, vì socket định tuyến khớp theo đích cộng mask. Thêm gặp `EEXIST` nghĩa là đã có định tuyến sở hữu tiền tố đó, nhưng không đảm bảo do câu xử lý này cài, nên không ghi vào snapshot; xóa cũng chỉ phát hành các đích đã ghi trong snapshot, tránh xóa nhầm định tuyến của host.

## Sử dụng

`utun` do kernel phân bổ tên đơn vị, nên trước tiên mở hàng đợi lấy tên, rồi giao tên, MTU và giới hạn trên mà hàng đợi chịu được cho mặt phẳng điều khiển:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Mặt phẳng điều khiển trước tiên áp dụng MTU và kéo giao diện lên.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Gửi nhận gói nhất quán với các backend khác:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Quyền

Tạo socket điều khiển `utun`, sửa cờ giao diện và MTU, thêm/xóa địa chỉ và định tuyến đều cần quyền root.

Khi thiếu quyền, lỗi sẽ ánh xạ thành `TunError::PermissionDenied`. Crate không tự nâng quyền; khi cần chạy dưới dịch vụ hệ thống hoặc nâng quyền, có thể kết hợp thuộc tính `hot` của `itun` với [elev](https://crates.io/crates/elev).

## Giao diện

### `MacTunQueue::open`

Mở một hàng đợi `utun` theo `TunCfg`. Tên rỗng hoặc `utun` để kernel phân bổ đơn vị, `utun<N>` yêu cầu đơn vị cụ thể. Trả về lỗi khi cấu hình không hợp lệ, hình học tiếp nhận không vừa khối pool hay thiết lập socket thất bại; lỗi tinh chỉnh bộ đệm không ảnh hưởng việc mở.

### `MacTunQueue::name`

Trả về tên giao diện do kernel phân bổ.

### `MacTunQueue::mtu_bound`

Trả về MTU tối đa có thể tiếp nhận dựa trên khối pool hiện tại trừ phần dự phòng. Mặt phẳng điều khiển dùng nó để từ chối MTU sẽ bị cắt khi tiếp nhận.

### `MacTunCtl::open`

Mở mặt phẳng điều khiển, áp dụng MTU và kéo giao diện lên. `max_mtu` thường truyền `queue.mtu_bound()`; MTU thấp hơn giá trị tối thiểu IPv6 trả về `InvalidMtu`, cao hơn giới hạn trên trả về `NoSpace`.

### Triển khai `TunCtl` của `MacTunCtl`

Cung cấp `name`, `if_idx`, `mtu`, `set_mtu`, thêm/xóa địa chỉ và định tuyến cùng đọc lại. Xóa địa chỉ và định tuyến đều là idempotent; định tuyến khớp theo đích.

## Phụ thuộc

- [itun_trait](https://crates.io/crates/itun_trait): hàng đợi, mặt phẳng điều khiển và kiểu địa chỉ.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, phân tích IPv6, tổng kiểm tra và phân đoạn.
- [hio](https://atomgit.com/net3/hio): chờ kqueue sẵn sàng do thuộc tính `watch` cung cấp.
- [libc](https://crates.io/crates/libc): socket điều khiển Darwin, ioctl và báo hiệu định tuyến.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }

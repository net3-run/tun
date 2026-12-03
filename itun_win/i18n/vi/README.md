# itun_win

Vòng chia sẻ bộ nhớ Wintun trên Windows và backend điều khiển IP Helper.

Nạp động `wintun.dll`, đưa sự kiện đọc vào cơ chế gói chờ IOCP của `hio`, và thực hiện một lần sao chép cần thiết giữa vòng chia sẻ và gói trong pool.

Mặt phẳng điều khiển gọi IP Helper theo LUID của giao diện, cấu hình MTU, tắt phát hiện địa chỉ trùng lặp và quản lý địa chỉ IPv6 cùng route.

## Đánh giá hiệu năng

${ ./bench.md }

## Năng lực cốt lõi

### Liên kết động Wintun

`Wintun` nạp thư viện và phân giải toàn bộ điểm vào ở lần sử dụng đầu tiên; hot path chỉ gọi con trỏ hàm.

Thứ tự nạp mặc định:

1. Đường dẫn được chỉ định bởi biến môi trường `ITUN_WINTUN_DLL`.
2. `wintun.dll` trong cùng thư mục với tệp thực thi.
3. Thứ tự tìm kiếm mặc định của hệ thống.

Hai bước đầu được thực hiện trước nhằm tránh việc mục `PATH` độc hại chiếm đoạt DLL thông qua tên tệp trần; khi cần tránh hoàn toàn tìm kiếm mặc định, bên triển khai nên đặt biến môi trường hoặc đặt DLL cạnh tệp thực thi.

Nếu bộ điều hợp cùng tên đã tồn tại thì mở trực tiếp, ngược lại thì tạo mới; GUID của bộ điều hợp được dẫn xuất từ tên, nên danh tính vẫn ổn định sau khi khởi động lại.

Wintun chỉ có một cặp vòng chia sẻ cho mỗi bộ điều hợp, vì vậy dù `queue_cnt` được cấu hình bao nhiêu thì cũng chỉ mở một hàng đợi; đa nhân do tầng trên phân tán theo băm luồng. Mỗi bộ điều hợp chỉ cho phép một phiên; khi bộ điều hợp cùng tên bị tiến trình khác mở, trả về `AlreadyExists`.

### Nhận gói

`WinTunQueue` lấy gói từ vòng nhận, phân giải và lọc IPv6 rồi sao chép vào gói trong pool, sau đó giải phóng ngay ô của vòng.

Khi vòng rỗng, giao sự kiện read-wait của phiên cho cầu nối gói chờ IOCP của `hio`, không chiếm luồng thăm dò. Sự kiện đồng bộ không báo ngắt kết nối hay lỗi, nên thời gian chờ có giới hạn 1 giây; lần nhận gói tiếp theo sẽ chuyển bộ điều hợp đã biến mất thành `ERROR_HANDLE_EOF`, không treo vĩnh viễn.

Mỗi lần nhận gói xử lý tối đa 64 vòng, tránh bão lọc chiếm trọn một nhân; chỉ chờ khi vòng hiện tại chưa lấy được gói, còn nếu đã lấy được gói thì trả ngay cho bên gọi.

### Gửi gói

Wintun không có offload phân đoạn hay checksum; trước khi gửi, dùng `wire_ready` để tách siêu gói GSO thành các đoạn thông thường và bổ sung đầy đủ checksum.

Sau đó, dành trước ô vòng gửi cho từng gói, sao chép payload và commit:

- Khi vòng đầy, trước tiên nhường quyền thực thi vài lần để luồng bộ điều hợp có thời gian xả hết.
- Nếu vẫn đầy thì giữ các gói còn lại cho vòng sau và trả về số lượng đã gửi.
- Gói payload rỗng được coi là đã được tiêu thụ ngay.

Khi thất bại, các gói dẫn đầu đã commit được giữ ngoài lô; bên gọi loại bỏ những mục này để tránh trùng lặp do thử lại.

### Mặt phẳng điều khiển

`WinTunCtl` định địa chỉ theo LUID của giao diện, nên việc đổi tên bộ điều hợp không làm lệnh bị chuyển hướng sang giao diện khác.

Khi mở, đặt các mục giao diện thành:

- `DadTransmits = 0`, địa chỉ mới không cần chờ phát hiện địa chỉ trùng lặp.
- Tắt quảng bá route và cấu hình managed/stateful để tránh hệ thống chèn địa chỉ mà đường hầm sau đó sẽ xóa.
- `NlMtu` dùng giá trị đã cấu hình.

Ảnh chụp địa chỉ và route được gieo từ nhân khi mở, nên việc mở lại thiết bị vẫn giữ tính idempotent:

- Khi thêm địa chỉ, nếu địa chỉ đã tồn tại nhưng tiền tố khác, đọc hàng hiện có để cập nhật nó sang tiền tố mới.
- Xóa địa chỉ không tồn tại được coi là thành công.
- Route được định địa chỉ theo giao diện, tiền tố đích và next hop; chỉ cài đặt và xóa các hàng on-link của `MIB_IPPROTO_NETMGMT`.
- Khi xóa route, chỉ gửi xuống các tiền tố đích đã được ảnh chụp ghi lại, tránh xóa nhầm những hàng do tiến trình khác thiết lập sau `open`.
- Các hàng do hệ thống tự động thiết lập cho địa chỉ giao diện sẽ không bị ghi đè hay xóa.
- Hàng chuyển tiếp của Windows không có trường nguồn ưu tiên; `pref_src` chỉ tham gia vào khác biệt bộ đệm; metric trên các hàng xung đột sẽ được ghi lại giá trị yêu cầu.

## Sử dụng

Mở theo thứ tự tìm kiếm mặc định:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Chỉ định đường dẫn DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Trả về LibLoad khi đường dẫn không tồn tại hoặc không thể nạp thư viện.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Nhận và gửi gói nhất quán với các backend khác:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Quyền và triển khai

Tạo hoặc mở bộ điều hợp Wintun, cấu hình giao diện và địa chỉ/route IP Helper đều cần quyền quản trị viên.

`wintun.dll` phải được triển khai kèm chương trình; nạp thất bại trả về `Error::LibLoad`, thiếu điểm vào trả về `Error::Symbol`. Khi thiếu quyền, trạng thái Win32 được ánh xạ thành `TunError::PermissionDenied`.

crate không tự nâng quyền và cũng không gỡ gói trình điều khiển: trình điều khiển Wintun là tài nguyên chia sẻ cấp máy, do bên triển khai quản lý.

## Giao diện

### `itun_win::open`

Nạp Wintun theo thứ tự tìm kiếm mặc định, mở hoặc tạo bộ điều hợp, khởi động phiên và trả về `(WinTunCtl, Vec<WinTunQueue>)`. Trả về lỗi khi cấu hình không hợp lệ, hình học không vừa khối pool, nạp thư viện thất bại hoặc lời gọi Win32 thất bại.

### `itun_win::open_with_dll`

Giống `open`, nhưng nạp DLL từ đường dẫn tường minh; trả về `LibLoad` khi đường dẫn không dùng được.

### `DLL_ENV`

Tên biến môi trường ghi đè đường dẫn DLL, có giá trị là `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Triển khai `TunQueue<Batch = PktBatch>`, với `queue_idx` luôn bằng 0. Gói nhận được sao chép vào gói trong pool; gói gửi được tách và ghi vào vòng chia sẻ.

### `WinTunCtl`

Triển khai `TunCtl`, cung cấp `name`, `if_idx`, `mtu`, `set_mtu`, thêm/xóa và đọc lại địa chỉ cùng route. MTU không được cao hơn giá trị khi mở; xóa địa chỉ hoặc route đã không còn tồn tại được coi là thành công.

## Phụ thuộc

- [itun_trait](https://crates.io/crates/itun_trait): hàng đợi, mặt phẳng điều khiển và kiểu địa chỉ.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, phân giải IPv6 và phân đoạn `wire_ready`.
- [hio](https://atomgit.com/net3/hio): cầu nối gói chờ IOCP do feature `watch` cung cấp.
- [windows-sys](https://crates.io/crates/windows-sys): nạp Wintun và gọi IP Helper.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }

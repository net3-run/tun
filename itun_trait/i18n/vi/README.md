# itun_trait

Lớp hợp đồng mặt phẳng dữ liệu và mặt phẳng điều khiển cho NIC ảo thuần IPv6.

Nền tảng back-end, bộ xử lý gói tin và mạng ảo tầng trên chỉ phụ thuộc vào các kiểu và trait định nghĩa ở đây, vì vậy mỗi tầng chỉ cần triển khai một lần mà không cần biết lớp dưới là Linux TUN, macOS `utun`, Wintun hay thiết bị mô phỏng bộ nhớ.

Crate này không giữ thiết bị, vùng đệm hay runtime, cũng không quy định mạng ảo định địa đối cuối như thế nào.

Mọi phương thức bất đồng bộ đều trả về `impl Future` trần, với danh sách bắt giữ `use<..>` tường minh, không có `dyn`, future đóng hộp hay ràng buộc `Send`: runtime sở hữu độc quyền lõi theo luồng, future có thể giữ nguyên đoạn tham chiếu `!Send`.

## Năng lực cốt lõi

### Gói tin và lô không sao chép

`TunPkt` dành một vùng ghi được trước và sau payload: đầu đóng gói, AEAD nonce và nhãn xác thực đều đọc/ghi tại chỗ, các byte payload không bị di chuyển.

`TunBatch` mang gói tin theo thứ tự đến và tái sử dụng vector cơ sở; đường phát gọi trực tiếp `alloc_one` để cấp phát từ pool mà lô thuộc về, không chạm vào pool.

### Hàng đợi bất đồng bộ

`TunQueue` cung cấp gửi/nhận theo lô. Nhận thêm vào lô do người gọi truyền vào và trả về số lượng mới thêm lần này, `Ok(0)` nghĩa là hiện không có gói; hủy future nhận phải giữ lô nguyên vẹn vì runtime sẽ đua với tín hiệu dừng.

Phát trả về số mục đầu thiết bị thực sự tiêu thụ, các mục còn lại giữ cho vòng sau. Back-end có thể gộp gói cùng luồng, nên số này có thể nhỏ hơn số gói truyền vào. Phát thất bại có thể đã tiêu thụ một phần, người gọi chỉ được vứt bỏ cả lô, không được thử lại, tránh đưa gói trùng lên mạng.

### Mặt phẳng điều khiển

`TunCtl` là câu điều khiển đồng bộ trên nhân thiết bị, `CtlSink` là cổng nộp bất đồng bộ mà bất kỳ nhân nào cũng có thể giữ, `CtlCmd` là tập lệnh dùng chung cho cả hai: thêm/bỏ địa chỉ, thêm/bỏ định tuyến, đồng bộ toàn bảng và điều chỉnh MTU.

- Một địa chỉ chỉ giữ một tiền tố; xóa áp dụng theo danh tính địa chỉ, mục đã không tồn tại được coi là thành công.
- Một tiền tố đích được quản lý chỉ giữ một định tuyến; xóa áp dụng theo danh tính, đã không tồn tại cũng được coi là thành công.
- Các dòng do hệ thống tự tạo không bị xóa dẫn xuất từ snapshot lấy đi; thêm/bỏ thông thường cũng không ghi đè dòng hệ thống.
- `sync_addr_li` và `sync_route_li` là đối soát toàn máy: so sánh theo địa chỉ hoặc tiền tố đích, chỉ phát chênh lệch. Khi cùng địa chỉ xuất hiện lặp, hình thức ghi cuối cùng thắng; đổi tiền tố là một lần xóa cộng một lần thêm.
- So sánh định tuyến cả hai bên đều qua `norm_route`. Triển khai mặc định mask tiền tố đích về địa chỉ mạng, và gập nguồn ưu tiên không chỉ định về `None`; Linux thêm gập metric `0` về mức ưu tiên mặc định của kernel là `1024`, nên trên Linux `metric: 0` nghĩa là mức ưu tiên mặc định, không phải wildcard. Triển khai phải idempotent, và cho `add_route`, `del_route`, `route_li` dùng cùng một hình thái.

### Snapshot mặt phẳng điều khiển

`CtlCache` lưu địa chỉ và định tuyến đã cài đặt của một thiết bị, để `TunCtl::addr_li` và `TunCtl::route_li` không phải đọc kernel mỗi lần.

Nó chỉ duy trì snapshot và quy tắc danh tính, syscall, idempotent errno và hình thái chuẩn hóa của từng nền tảng để lại cho back-end:

- Một địa chỉ chỉ giữ một tiền tố; xóa áp dụng theo danh tính địa chỉ, xóa sạch mọi hình thái tiền tố của địa chỉ đó.
- Mặc định một tiền tố đích chỉ giữ một định tuyến; định tuyến được quản lý trên Linux phân biệt theo tiền tố đích cộng metric, macOS, Windows và thiết bị mô phỏng khử trùng theo tiền tố đích.
- Khi dùng bảng toàn bộ của kernel ghi đè, chỉ loại các mục trùng hoàn toàn, nên trong kernel các định tuyến cùng đích nhiều metric vẫn hiện, cho đến khi back-end xóa dòng cũ.
- Sau khi xóa địa chỉ, định tuyến ghim nó chỉ xóa nguồn ưu tiên, bản thân dòng vẫn giữ.

### Vòng đời mạng ảo

`Vnet` quy định bốn giai đoạn: gắn, nhận gói, poll phát gói và gỡ. Câu điều khiển truyền vào theo mỗi gọi chứ không lưu trong mạng, do đó mạng không thể giữ câu vượt quá tuổi thọ thiết bị.

Vùng dự phòng đầu, vùng dự phòng cuối và MTU mà `VnetSpec` khai báo chỉ được nhỏ hơn hoặc bằng giá trị cấu hình của `TunCfg`. Hình học vùng đệm nhận gói do thiết bị quyết định; `run_pinned` sẽ từ chối khai báo rộng hơn trước khi mở thiết bị, `serve_local` không có `TunCfg` để so sánh, do người gọi chịu trách nhiệm.

### Mô tả gói tin và kiểu địa chỉ

`PktMeta` cố định không quá 16 byte, mang băm luồng, `NetId`, kích thước đoạn GSO, vị trí và trạng thái tổng kiểm. Gói GSO chia ba trạng thái: không offload và tổng kiểm đầy đủ, không offload nhưng tổng kiểm còn thiếu, có offload phân đoạn; khi có offload, ô tổng kiểm được suy ra từ loại offload, `needs_csum` không còn là giá trị quyết định.

`Ipv6Cidr` giữ các bit host khi xây dựng, vì khai báo địa chỉ phải đưa nguyên dạng vào kernel; chỉ `network` và `Ipv6Route::masked` coi mạng sau mask là danh tính. `is_claimable` chỉ kiểm tra địa chỉ, từ chối link-local, multicast, loopback và địa chỉ chưa chỉ định; chiều dài tiền tố do người gọi xác định, back-end thống nhất trả `NotSupported` cho các khai báo này.

`pref_src` của `Ipv6Route` có hiệu lực trên Linux, macOS; dòng forward trên Windows không có trường này, chỉ tham gia chênh lệch cache; `metric` có hiệu lực trên Linux, Windows; gói tin định tuyến macOS không có trường này, cũng chỉ tham gia chênh lệch cache.

Giá trị mặc định của `TunCfg` đã có thể mở trực tiếp một NIC IPv6 đơn hàng đợi: MTU 1500, dự phòng đầu 128 byte, dự phòng cuối 32 byte, lọc nhiễu link-local và multicast, bật `vnet_hdr`. Tên giới hạn trong 15 byte, chỉ gồm chữ, số, `_`, `-`, `.`, và không được kết thúc bằng dấu chấm hoặc khoảng trắng.

## Triển khai tối thiểu

Triển khai một mạng chỉ làm trống lô nhận gói, và khai báo một địa chỉ khi gắn:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Ghi địa chỉ IPv6 ảo khi gắn; thất bại sẽ chấm dứt lần chạy này.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Lô sẽ được tái sử dụng, nếu mạng muốn giữ gói phải tự sao chép ra ngoài.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Khi không có gói chờ phát, trả về 0, đường phát chờ sự kiện thiết bị tiếp theo mới poll.
    Ok(0)
  }
}
```

## Giao diện

### `Vnet`

Cổng duy nhất cho vòng đời mạng. `on_attach` và `on_detach` mặc định thành công; `on_tun_rx` và `poll_tun_tx` phải triển khai. Runtime sẽ poll song song nhận gói và `poll_tun_tx`, khi nhận hoàn thành trước thì vứt future phát, do đó mạng có thể đặt gói vào lô trước, nhưng mỗi gói đã trong lô đều phải có thể phát độc lập.

### `VnetSpec`

Khai báo vùng dự phòng đầu, vùng dự phòng cuối và độ dài gói tối đa mà mạng cần. Giá trị mặc định khớp `TunCfg`.

### `TunQueue`

Hàng đợi thiết bị. `recv_batch` chỉ được hủy ở giai đoạn chờ gói; `send_batch` không đảm bảo an toàn khi hủy, chỉ vứt bỏ khi tháo thiết bị.

### `TunCtl`

Câu điều khiển đồng bộ. `apply_cmd` phân phái `CtlCmd` đến phương thức cụ thể; `sync_addr_li` và `sync_route_li` cung cấp đối soát chênh lệch tối thiểu; `norm_route` định nghĩa hình thái thiết bị lưu định tuyến.

### `CtlSink`

Cổng nộp bất đồng bộ điều khiển. `submit` nộp một lệnh và hoàn tất sau khi thiết bị áp dụng; các phương thức khác là wrapper tiện ích cho thao tác cùng tên trên `TunCtl`. Đồng bộ toàn bảng cũng là đối soát toàn thiết bị, khi nhiều mạng chia sẻ một thiết bị nên thêm/bỏ từng dòng.

### `CtlCache`

Snapshot địa chỉ và định tuyến dùng chung cho back-end. `addr_li` / `route_li` trả về danh sách chỉ đọc đã sắp xếp và khử trùng; `replace_addr_li` / `replace_route_li` ghi đè bằng bảng toàn bộ của kernel; `record_addr` / `forget_addr` duy trì một tiền tố theo danh tính địa chỉ, `addr` lấy hình dạng đầu tiên của địa chỉ đó, `contains_addr` kiểm tra hình dạng chính xác có tồn tại hay không; `record_route` / `forget_route` duy trì một định tuyến theo tiền tố đích, `record_route_at` / `forget_route_at` cho Linux duy trì theo tiền tố đích cộng metric; `route_other_metric` tìm dòng cũ cùng đích, metric khác; `clear_pref_src` sau khi xóa địa chỉ thì xóa nguồn ưu tiên của định tuyến ghim. Syscall và xử lý errno không nằm trong kiểu này.

### `CtlCmd`

Enum lệnh điều khiển: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Giao diện chỉnh sửa tại chỗ đầu/cuối cho đơn gói. Mỗi thao tác hoặc thành công hoặc giữ gói không đổi: khi dự phòng không đủ trả về `false` hoặc `None`, không cắt payload.

### `TunBatch`

Lô container có thứ tự: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` dùng để loại các gói đầu thiết bị đã nhận.

### `TunCfg`

Cấu hình thiết bị. `validate` kiểm tra trước khi mở: MTU tối thiểu, số hàng đợi khác không và tên interface hợp lệ; nền tảng vẫn có thể từ chối giá trị mà kiểu này chấp nhận, do back-end cụ thể báo.

### `Ipv6Cidr`

Địa chỉ kèm chiều dài tiền tố. Hỗ trợ `FromStr`: địa chỉ trần phân tích thành `/128`, `addr/prefix` phân tích thành tiền tố tương ứng; tiền tố vượt 128 trả `InvalidCidr`. `is_claimable` xác định địa chỉ có thể khai báo được không.

### `Ipv6Route`

Tiền tố đích, nguồn ưu tiên và metric. `masked` mask đích về địa chỉ mạng, và gập nguồn ưu tiên không chỉ định về `None`.

### `NetId`

Định danh mạng ảo, đi kèm gói vào `PktMeta`, cho bộ phân luồng phân biệt mạng mà không cần phân tích payload lại.

### `TunError`

Lỗi thống nhất của hợp đồng. Back-end ánh xạ thất bại hệ điều hành thành các biến thể ngữ

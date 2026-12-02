# itun_bench

Bộ chuẩn hiệu năng xử lý gói tin và đầu-cuối của `itun`.

Thu thập thống nhất thông lượng, độ trễ P50/P99 mỗi đơn vị, RSS, số đếm chuyển ngữ cảnh và dấu vân tay đầu ra xác định; vận hành được trên thiết bị bộ nhớ trong không đặc quyền và trên thiết bị TUN thực để so sánh với các triển khai khác.

Đây là công cụ dùng nội bộ trong workspace, không phát hành ra bên ngoài; điểm vào là `examples/bench.rs` và hai mục `[[bench]]` với `harness = false`.

## Đánh giá hiệu năng

${ ./bench.md }

## Cách dùng cơ bản

```sh
# Chạy hai bộ chuẩn và xuất ra JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Chỉ đo xử lý gói tin
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Thêm vòng lặp TUN thực; cần quyền mở /dev/net/tun, utun hoặc Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Cũng có thể chạy trực tiếp một harness riêng lẻ:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Bộ chuẩn

### Bộ chuẩn xử lý gói tin

Không mở thiết bị, đo trực tiếp đường nóng của `itun_pkt` và `itun_mux`.

| Kịch bản | Nội dung | Đơn vị |
| --- | --- | --- |
| `ipv6_parse` | Phân tích định dạng IPv6 cố định và lọc theo địa chỉ đích, pha trộn gói định tuyến được, liên kết cục bộ và đa phát | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Viết lại tổng kiểm tra TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Tập hợp nhận các phân đoạn cùng luồng trong một lô | `batch` |
| `gso_tcp` / `gso_udp` | Phân đoạn gửi một siêu gói | `split` |
| `mux_cache_hit` | Định tuyến sau khi cache luồng trúng | `batch` |
| `mux_lpm_miss` | Sau khi xóa cache, dùng khớp tiền tố dài nhất | `batch` |

### Bộ chuẩn đầu-cuối

Kịch bản mặc định `serve_local` chạy vòng lặp hoàn chỉnh trên `MockTunPair`: đầu kia tiêm yêu cầu, mạng ảo hoán đổi địa chỉ và cổng rồi gửi lại, đầu kia tiêu thụ phản hồi. Một lượt đi-đủ bao gồm nhận gói trên thiết bị, lọc, cấp phát pool, phân phối mạng và gửi trên thiết bị.

`--real-tun` thêm kịch bản `real_tun`, chạy cùng vòng lặp trên thiết bị thực:

- Linux: hai cấu hình `itun+vnet_hdr` và `itun`.
- macOS: `itun` trên `utun`.
- Windows: `itun` trên Wintun.

Khi bật tính năng `cmp`, kịch bản thực còn chạy thêm hàng đối chiếu `tun-rs`.

### Khung đo

Mỗi kịch bản trước tiên hiệu chuẩn một lô khối lượng công việc để một mẫu gần cửa sổ mục tiêu, rồi thu thập 31 mẫu.

Cả hai bộ chuẩn đều thống kê theo số byte tải thực tế mà thiết bị chuyển, do đó hàng trên các nền tảng khác nhau có thể đọc đối chiếu trực tiếp.

Mỗi hàng báo cáo:

- `p50_ns` / `p99_ns`: thời gian trung vị và phân vị 99 cho mỗi đơn vị công việc.
- `mpps` / `throughput_gbps`: suy ra từ số gói và số byte của mẫu trung vị.
- `rss_kib`: bộ nhớ cư trú đỉnh của tiến trình.
- `sys_cnt` / `ctx_sw`: chuyển ngữ cảnh tự nguyện và phi tự nguyện; Windows không có bộ đếm tương ứng, hai cột luôn bằng zero.
- `parity`: dấu vân tay xác định của đầu ra kịch bản này.

Dấu vân tay của cả hai kịch bản đầu-cuối đều lấy từ byte mà thiết bị thực sự gửi lại, do đó gửi lại sai gói sẽ thay đổi dấu vân tay, không gửi lại thì hàng đó thành bỏ qua.

Hàng chưa đạt số lượt đi-đủ mục tiêu, mở thiết bị thất bại hoặc lỗi trong đo lường được đánh dấu bỏ qua toàn hàng, không tham gia so khớp dấu vân tay báo cáo.

## Tham số dòng lệnh

Tham số thời gian chạy nằm sau `--`:

- Tham số vị trí `pkt`, `tun`, `all`: chọn bộ chuẩn, mặc định `all`.
- `--json`: in một báo cáo JSON ra đầu ra chuẩn để script thu thập đa máy chủ phân tích.
- `--real-tun`: thêm kịch bản thiết bị thực cần đặc quyền.
- `--sec <giây>`: cửa sổ mục tiêu cho một mẫu, phạm vi `0.001` đến `1.0`, mặc định `0.05`.
- `--filter <chủ_con>`: chỉ giữ hàng mà tên kịch bản hoặc tên triển khai chứa chủ con đó.
- `--bench`: cờ do Cargo truyền cho mục tiêu `harness = false`, chương trình bỏ qua.

`--features cmp` là tính năng thời gian biên dịch Cargo, không phải tham số thời gian chạy; nó biên dịch triển khai đối chiếu `tun-rs` vào nhị phân.

Tham số không xác định được in ra lỗi chuẩn rồi bỏ qua, script bọc có thể gắn thêm tham số của mình mà không dừng thu thập kéo dài.

## Báo cáo JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "Mô hình CPU"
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

Trường số chỉ nêu vị trí, không phải kết quả đo.

Mô tả trường:

- `parity`: chỉ bao phủ hàng chưa bỏ qua ở dạng `kịch_bản/triển_khai:dấu_vân_tay_đầu_ra`, băm sau khi sắp xếp, không liên quan thời gian, do đó khác máy chủ, khác build chỉ cần đầu ra giống nhau là được cùng giá trị.
- `meta`: hệ điều hành, kiến trúc, độ song song khả dụng và mô hình CPU phát hiện theo khả năng.
- `unit`: số lần thực thi một đơn vị thời gian, ví dụ một gói, một lô hoặc một lần phân đoạn.
- `iter`: số đơn vị trong một mẫu.
- `skip`: khác rỗng nghĩa là hàng đó chưa đo, các trường số còn lại bằng zero.

Hàng bỏ qua không vào dấu vân tay báo cáo: một lần thất bại đặc quyền hoặc thiết bị bận không đồng nghĩa đầu ra không xác định, script thu thập sẽ so sánh riêng các kịch bản bị bỏ qua cùng lý do.

## Thu thập đa máy chủ

`bench/bench.js` biên dịch native và thu thập dữ liệu lần lượt trên từng host theo danh sách host trong `~/.config/action/bench.js`, ghi báo cáo thô vào `bench/data/<host>.json`, xác thực fingerprint xuyên host rồi tải biểu đồ lên, đồng thời render phần tóm tắt và chi tiết trong `i18n/zh/bench.md` và `bench/detail.md` của mỗi crate được đánh giá: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` cùng `itun_linux`, `itun_mac`, `itun_win` tương ứng với dòng card mạng thực.

```sh
./itun_bench/bench/bench.js                 # Tất cả máy chủ trong danh sách
./itun_bench/bench/bench.js --local         # Chỉ máy hiện tại
./itun_bench/bench/bench.js --host n1,winyx # Chỉ định máy chủ
./itun_bench/bench/bench.js --real-tun      # Thêm hàng thiết bị thực và dùng --features cmp
./itun_bench/bench/bench.js --render        # Không thu thập, render lại theo bộ nhớ đệm
./itun_bench/bench/bench.js --offline       # Giữ liên kết SVG hiện có, không tải lên
./itun_bench/bench/bench.js --timeout 1800  # Giới hạn đồng hồ tường mỗi máy chủ, mặc định 1800 giây
```

Thu thập viết qua thư mục tạm, do đó máy chủ lỗi hoặc hết giờ giữ kết quả tốt lần trước, không trộn tệp viết dở vào vòng này.

- Máy chủ lỗi bị loại khỏi gộp vòng này, các máy chủ còn tiếp tục xác minh và render; chỉ khi không còn máy nào mới dừng toàn vòng.
- So khớp tập bỏ qua, dấu vân tay báo cáo, dấu vân tay hàng dùng chung giữa họ vòng lặp và họ thiết bị thực, cùng dấu vân tay nội bộ hàng thiết bị thực.
- `--render --offline` chỉ đọc bộ nhớ đệm để tạo lại bảng và biểu đồ.

## Thiết bị thực và đối chiếu

Kịch bản thực cần quyền mở `/dev/net/tun` (Linux), `utun` (macOS) hoặc Wintun (Windows), và sẽ thay đổi bảng địa chỉ cùng bảng định tuyến của máy chủ. Nên chạy trên máy chủ chuyên dụng hoặc không gian tên cách ly.

- Linux thường cần `CAP_NET_ADMIN`, macOS cần root, Windows cần quyền quản trị viên.
- Máy chủ chưa cấp quyền sẽ đánh dấu hàng thực là bỏ qua, chứ không dừng toàn vòng thu thập.
- Cả hai triển khai phía Windows đều tự phân tích `wintun.dll`; cần vị trí không mặc định thì đặt `ITUN_WINTUN_DLL`, script thu thập sẽ truyền nó vào môi trường chạy xa.

Đối chiếu `tun-rs` chỉ tồn tại khi bật tính năng `cmp`. Nó dùng cùng địa chỉ IPv6, MTU và lưu lượng vòng lặp UDP, khung đo khớp hàng `itun`, do đó hàng trên cùng máy chủ có thể đọc đối chiếu trực tiếp.

Xem tổng quan của bộ công cụ này ở mục «Đánh giá hiệu năng» đầu bài, chi tiết đầy đủ các kịch bản và card mạng thực ở mục «Chi tiết đánh giá hiệu năng» cuối bài; các mục tương ứng của từng crate được tạo từ cùng một lượt dữ liệu.

## Kiểm thử

Phép tính dễ lỗi âm thầm nhất trong báo cáo được `tests/` bao phủ: nội suy P50/P99, chuyển đổi tốc độ, và hàng bỏ qua không tham gia dấu vân tay báo cáo. Bật tính năng `test-util` rồi chạy:

```sh
cargo test -p itun_bench --features test-util
```

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }

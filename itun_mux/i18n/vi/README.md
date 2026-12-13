# itun_mux

Cho phép nhiều mạng ảo độc lập dùng chung cùng một thiết bị TUN.

Mặt phẳng điều khiển trước tiên chứng minh tiền tố địa chỉ và định tuyến của từng mạng không chồng lấn nhau, sau đó nén mỗi thay đổi thành gia tăng tối thiểu; mặt phẳng dữ liệu định tuyến theo khớp tiền tố dài nhất của địa chỉ đích, và dùng bộ đệm luồng có giới hạn để cố định các luồng đã xác thực vào mạng tương ứng.

Áp dụng cho kịch bản chạy nhiều mạng phủ trên cùng một máy chủ, đồng thời mong muốn tất cả lưu lượng chia sẻ cùng một card mạng ảo và một vòng lặp gửi/nhận gắn nhân.

## Đánh giá hiệu năng

${ ./bench.md }

## Khả năng cốt lõi

### Tuyên bố loại trừ

`MuxClaim` mô tả các địa chỉ cục bộ, định tuyến và MTU mà một mạng sẽ chiếm dụng. Danh sách ở cả hai phía đều được xử lý như tập hợp: sắp xếp, loại trùng trước khi so sánh; thứ tự do bên gọi đưa ra không ảnh hưởng đến gia tăng.

Trong cùng một tuyên bố, một địa chỉ chỉ giữ tiền tố rộng nhất, một tiền tố đích chỉ giữ metric thấp nhất; điều này nhất quán với mục mà kernel cuối cùng giữ lại.

`ClaimTable::upsert` thực hiện toàn bộ kiểm tra trước, sau đó ghi nhận một lần:

- Địa chỉ phải có thể khai báo; các địa chỉ chỉ liên kết, đa hướng, vòng lặp và chưa chỉ định sẽ trả về `NotSupported`.
- Nguồn ưu tiên của định tuyến phải thuộc địa chỉ của mạng này, nếu không sẽ trả về `Conflict`. Kernel sẽ gỡ nguồn ưu tiên của định tuyến khi địa chỉ biến mất; nếu mạng khác xóa địa chỉ đó sẽ khiến bản tuyên bố này vĩnh viễn tiến trước thiết bị, và không có gia tăng nào sau đó có thể sửa được.
- Tuyên bố mới không được chồng lấn địa chỉ, tiền tố định tuyến của các mạng còn lại, nếu không sẽ trả về `Conflict`; tuyên bị từ chối sẽ không ghi nhận một phần.

Thay tiền tố của địa chỉ sẽ viết lại cùng với định tuyến đang ghim nó, để nguồn ưu tiên được khôi phục sau khi địa chỉ được gắn lại; khi địa chỉ bị xóa vĩnh viễn, định tuyến của mạng đó đang ghim nó sẽ xóa nguồn ưu tiên.

### Gia tăng tối thiểu và sửa lỗi khi thất bại

`MuxDelta` chỉ mang các mục thực sự thay đổi: thêm/xóa địa chỉ, thêm/xóa định tuyến, MTU nhỏ nhất mới, hoặc cờ "mạng cuối cùng tuyên bố MTU đã rời đi".

`ClaimTable::sync_ctl` phát lại gia tăng lên tay cầm thiết bị đồng bộ, tham số thứ ba là MTU khi thiết bị mở: dùng để khôi phục khi mạng cuối cùng tuyên bố MTU rời đi.

- Trước khi phát lại, kiểm tra gia tăng vẫn tương ứng với bảng hiện tại, bao gồm MTU chia sẻ. Trong thời gian đó nếu có tuyên bố mới tạo ra gia tăng, gia tăng cũ sẽ trả về `Superseded`, không đẩy thiết bị về trạng thái cũ.
- Địa chỉ và định tuyến được ghi nhận trước, MTU phát xuống cuối cùng; khi thiết bị từ chối một MTU nào đó sẽ không làm tắc cả địa chỉ và định tuyến trong cùng gia tăng.
- Xóa thực hiện trước thêm, địa chỉ sẽ không xuất hiện hai lần trong thời gian ngắn; các mục thiết bị đã khớp sẽ bỏ qua, do đó phát lại cùng gia tăng là hằng đẳng.
- Xóa địa chỉ sẽ xóa nguồn ưu tiên của định tuyến ghim, nên ảnh chụp định tuyến được đọc sau giai đoạn địa chỉ, để bước thêm sau đó có thể viết lại hàng đó.

Bất kỳ bước nào thất bại đều đánh dấu bảng là cần sửa. Thay đổi tuyên bố tiếp theo sẽ báo lại toàn bộ mục hiện tại và bổ sung các thao tác xóa chưa hoàn thành của gia tăng thất bại; nếu không, địa chỉ hoặc định tuyến của mạng đã tháo sẽ ở lại thiết bị vĩnh viễn.

`ClaimTable::submit` gửi qua `CtlSink` không đồng bộ, tái sử dụng cùng bộ kiểm tra độ mới và ghi nhận thất bại. `MuxDelta::submit` là lối vào gửi trần khi không có bảng: nó không thể so sánh ảnh chụp thiết bị hoặc kiểm tra gia tăng có còn hiện tại hay không, chỉ áp dụng ở nơi không có `ClaimTable`.

### Định tuyến không khóa

`MuxRouter` tạo bucket băm theo độ dài tiền tố, truy vấn từ tiền tố dài nhất đến ngắn nhất; nếu địa chỉ nguồn của cùng một luồng không nằm trong tiền tố đích, nó còn phải thuộc mạng đã khớp.

Cả đường nhận và gửi đều không lấy khóa, không chạm biến nguyên tử, không phân bổ heap theo từng gói, và không đi qua lô trung gian:

- `dispatch_rx` chọn mạng theo địa chỉ đích, xác thực sự thuộc về của địa chỉ nguồn, ghi vào `PktMeta::net_id`, sau đó chuyển cho callback theo thứ tự gốc.
- `collect_tx` chỉ kiểm tra địa chỉ đích thuộc mạng gửi. Mạng ảo là mã cùng tiến trình giữ tay cầm thiết bị, giả mạo địa chỉ nguồn không phải biên giới lớp này có thể bảo vệ; chỉ tra đích cũng cho phép mạng dùng hợp lệ địa chỉ nguồn liên kết cục bộ.

`FlowCache` dùng cặp địa chỉ của `itun_pkt::FlowKey` làm khóa, dùng `addr_hash` chọn nhóm, kiến trúc 4-way set-associative, giới hạn cố định `FLOW_CACHE_LIMIT` (4096 mục), mục hết hạn sau `FLOW_TTL_SEC` (180 giây) không hoạt động. Kiểu được `itun_pkt` định nghĩa, `itun_mux` không còn xuất loại cùng tên. Xóa toàn bảng hoàn thành trong thời gian hằng qua số thế hệ, không chạm heap.

Nóng cập nhật khi danh sách tiền tố không đổi (ví dụ chỉ điều chỉnh MTU) giữ bộ đệm luồng; bất kỳ thay đổi tiền tố nào cũng xóa bộ đệm, vì mạng trong bộ đệm có thể đã không còn sở hữu địa chỉ đích ghim nó.

### Cổng

`Mux` đồng thời giữ `ClaimTable` và `MuxRouter`. Một thay đổi tuyên bố sẽ cập nhật đồng thời bảng điều khiển, tiền tố định tuyến và gia tăng, tránh chỉ cập nhật bảng mà quên định tuyến, khiến lưu lượng vẫn được chuyển đến mạng đã tháo.

Hai đối tượng cũng giữ khả năng sử dụng độc lập: khi cần điều khiển mặt phẳng điều khiển và mặt phẳng dữ liệu từ các nhân khác nhau, chỉ cần kết hợp `ClaimTable` và `MuxRouter`.

## Sử dụng

Quy trình bên dưới nhất quán với `examples/claim_router.rs`: tuyên bố hai tiền tố không chồng, xác thực tuyên bố xung đột bị từ chối, sau đó chuyển gói theo tiền tố đích đến mạng tương ứng.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Tạo một gói IPv6/UDP; định tuyến chỉ đọc địa chỉ, không kiểm tra tổng kiểm tra tầng truyền tải.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} địa chỉ +{} định tuyến; net_b +{} địa chỉ +{} định tuyến; MTU hiệu lực={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Một địa chỉ hoặc định tuyến chỉ có thể thuộc một mạng, tuyên bố chồng lấn bị từ chối trước khi ghi nhận.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Định tuyến đến {net:?}, tải {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Khi ghi gia tăng xuống thiết bị, dùng tay cầm đồng bộ:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Tham số thứ ba là MTU khi thiết bị mở, dùng để khôi phục khi tuyên bố MTU cuối cùng rời đi.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Giao diện

### `ClaimTable::upsert`

Thay thế tuyên bố đầy đủ của một mạng và trả về gia tăng tối thiểu. Khi kiểm tra thất bại, bảng và thiết bị đều không đổi.

### `ClaimTable::add_addr` / `del_addr`

Thêm/xóa một địa chỉ trên tuyên bố hiện có và trả về gia tăng. Khi địa chỉ đã trong tuyên bố hoặc đã không tồn tại, trả về gia tăng rỗng, không tạo gọi hệ thống.

### `ClaimTable::add_route` / `del_route`

Thêm/xóa một định tuyến trên tuyên bố hiện có và trả về gia tăng. Định tuyến được chuẩn hóa theo địa chỉ mạng trước, sau đó tham gia so sánh.

### `ClaimTable::remove`

Tháo một mạng, trả về toàn bộ địa chỉ và định tuyến mà nó giải phóng.

### `ClaimTable::claim` / `effective_mtu`

Đọc tuyên bố hiện tại của một mạng, và MTU nhỏ nhất trong các tuyên bố của tất cả mạng đã gắn.

### `ClaimTable::sync_ctl`

Phát lại gia tăng lên `TunCtl`. Kiểm tra độ mới trước, khi thất bại ghi nhận trạng thái cần sửa; MTU phát xuống cuối cùng.

### `ClaimTable::submit`

Gửi gia tăng qua `CtlSink` không đồng bộ, kiểm tra và ghi nhận thất bại như `sync_ctl`.

### `MuxDelta::is_empty`

Xác định gia tăng có không chứa thao tác thiết bị nào hay không.

### `MuxDelta::submit`

Gửi gia tăng trực tiếp khi không có `ClaimTable`: xóa trước, thêm sau, MTU cuối cùng. Không thể kiểm tra độ mới, gửi lặp chỉ dựa vào tính hằng đẳng của thao tác thiết bị để hội tụ.

### `MuxRouter::upsert`

Cài đặt hoặc thay thế tiền tố đích mà một mạng sở hữu. Danh sách tiền tố so sánh sau khi chuẩn hóa; chỉ khi danh sách thay đổi mới xây lại bucket và xóa bộ đệm luồng.

### `MuxRouter::remove`

Tháo mạng và xóa các luồng bị ghim.

### `MuxRouter::dispatch_rx`

Khớp tiền tố dài nhất theo địa chỉ đích, xác thực sự thuộc về của địa chỉ nguồn, ghi vào `net_id` rồi chuyển cho callback. Gói không khớp hoặc nguồn không thuộc mạng đó sẽ bị loại.

### `MuxRouter::collect_tx`

Hợp nhất các gói có địa chỉ đích thuộc `net` vào lô xuất card mạng, ghi vào `net_id`; các gói còn lại bị loại.

### `MuxRouter::flow_len`

Trả về số luồng đang ghim hiện tại, dùng để quan sát biến động bộ đệm.

### `FlowCache::get` / `insert`

Giao diện truy vấn và ghi bộ đệm công khai, kiểu khóa từ `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Chỉ chứa cặp địa chỉ; các trường khác là cài đặt nội bộ của itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` không làm mới dấu thời gian, `insert` khi nhóm đầy sẽ ghi đè mục hết hạn hoặc mục cũ nhất.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` đồng thời cập nhật bảng tuyên bố và tiền tố định tuyến; khi bị từ chối, cả hai phần đều không đổi.

## Phụ thuộc

- [itun_trait](https://crates.io/crates/itun_trait): địa chỉ, định tuyến, `TunCtl`, `CtlSink` và `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): phân tích IPv6, lô gói và khóa bộ đệm luồng `FlowKey`.
- [ihash](https://crates.io/crates/ihash): băm bảng tiền tố và bộ đệm luồng.
- [coarsetime](https://crates.io/crates/coarsetime): đồng hồ độ hạt thô cho bộ đệm luồng.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }

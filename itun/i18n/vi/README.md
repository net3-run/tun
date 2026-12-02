# itun

Thư viện facade thẻ mạng ảo IPv6 đa nền tảng, xây dựng trên [hio](https://atomgit.com/net3/hio).

Che giấu sự khác biệt giao diện kernel giữa Linux, macOS và Windows khỏi mã nghiệp vụ; cung cấp vòng lặp gửi/nhận gắn với nhân, hồ gói đơn nhân, điều khiển địa chỉ và định tuyến thời gian chạy, cùng khả năng một thẻ mạng ảo phục vụ nhiều mạng ảo.

Để triển khai các giao thức mạng, đường hầm và truyền dẫn, chỉ cần phụ thuộc vào crate này, không cần trực tiếp chọn nền tảng backend.

## Đánh hiệu năng

${ ./bench.md }

## Cấu trúc module

- [itun_trait](https://crates.io/crates/itun_trait)：điều khiển thiết bị IPv6, thay đổi địa chỉ/định tuyến động, hợp đồng bất đồng bộ `TunQueue` và `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt)：`PktPool` đơn nhân không phân bổ lại (mặc định dự phòng 128 byte đầu và 32 byte cuối), giải tích & lọc IPv6, tổng kiểm tra RFC 1071 và engine GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux)：hàng đợi độc lập mỗi nhân của `IFF_MULTI_QUEUE`, offload GSO/GRO TCP/UDP qua `IFF_VNET_HDR`, điều khiển `AF_NETLINK` và `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` kết hợp `recvmsg_x` / `sendmsg_x` gửi/nhận vector hóa theo lô và `ioctl` / `PF_ROUTE` kiểu BSD.
- [itun_win](https://crates.io/crates/itun_win)：vòng đệm bộ nhớ chia sẻ Wintun tiếp cận IOCP chờ gói, IP Helper cấu hình `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock)：thẻ mạng mô phỏng hai chiều xác định, không cần đặc quyền.
- [itun_mux](https://crates.io/crates/itun_mux)：bảng kiểm tra trùng lặp tiền tố, mức tăng điều khiển tối thiểu và bộ phân lưu theo bộ nhớ đệm luồng đơn nhân (mặc định kích hoạt với đặc trưng `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：nâng cấp đặc quyền và dịch vụ hệ thống đa nền tảng, giám sát cập nhật nóng thư viện động và tệp thực thi cùng thu hồi bất đồng bộ phiên bản cũ (kích hoạt với đặc trưng `hot`).

Backend nền tảng được chọn bởi alias thời gian biên dịch `PlatCtl`, `PlatQueue`, `open_plat`; cả đường dẫn gói lẫn đường dẫn điều khiển đều không dùng phân phát `dyn`.

## Mối quan hệ với hio

Runtime, kênh và xử lý tín hiệu đã được thống nhất vào [hio](https://atomgit.com/net3/hio), phân bổ khối gói thống nhất vào [hio_buf](https://crates.io/crates/hio_buf).

Crate này kích hoạt đặc trưng `chan` và `signal` của hio:

- `CtlHandle` sử dụng kênh MPMC không lock của `hio::chan` cùng đơn vị phản hồi dùng một lần, gửi lệnh điều khiển từ bất kỳ nhân nào đến nhân thiết bị.
- `stop::ctrl_c` sử dụng quan sát dừng một lần của `hio::signal`, chia sẻ cùng một latch với backend tín hiệu tiến trình.

Mỗi backend nền tảng kích hoạt đặc trưng `watch`, dùng `hio::watch::wait_raw_fd` để chờ mô tả TUN, socket điều khiển hoặc sự kiện Wintun sẵn sàng, không quay vòng rỗng.

Mã nghiệp vụ chỉ phụ thuộc vào `itun`, không cần trực tiếp chọn hay cấu hình driver nền tảng của hio.

## Cách vận hành

`run_pinned` nhận `&TunCfg` và một closure "tạo mạng ảo theo chỉ mục"; `serve_local` nhận hàng đợi đã mở, mặt điều khiển, hồ gói và một mạng ảo.

### `serve_local`

Thread hiện tại độc chiếm một hàng đợi, gửi/nhận xen kẽ trong cùng một vòng, phù hợp với chuyển tiếp đơn nhân, kiểm thử hoặc khi người gọi tự quản lý thread.

Kênh điều khiển được điều khiển song song trên cùng một nhân, do đó lệnh điều khiển gửi từ cục bộ hay giữa các nhân đều đánh thức nhân điều khiển, không phụ thuộc vào quay vòng định kỳ.

### `run_pinned`

Chạy gắn nhân theo `queue_cnt`. Mạng ảo của mỗi nhân được closure tạo theo chỉ mục; closure được gọi hai lần: trước khi mở thiết bị chỉ đọc `Vnet::spec` để từ chối hình học không vừa, sau đó tạo thêm instance chạy thực trên nhân đó. Hàm khởi tạo không được chiếm tài nguyên độc quyền, vì instance dò sẽ bị hủy ngay lập tức.

Quan hệ giữa số hàng đợi và số nhân:

- Khi số hàng đợi backend trả về bằng số nhân, mỗi nhân độc chiếm một hàng đợi, điều khiển thiết bị trực tiếp.
- Khi backend chỉ lộ một hàng đợi (`utun`, Wintun), nhân số 0 giữ thiết bị và phân tán gói theo băm luồng đến các nhân còn lại.
- Số hàng đợi không bằng số nhân và cũng không bằng 1 (bằng 0, hoặc nhiều hơn một nhưng không bằng số nhân) được coi là backend không hỗ trợ, báo lỗi trực tiếp thay vì ép chia hàng đợi còn lại cho nhiều nhân.

Khóa định tuyến phân tán là băm ngũ tuple một chiều, hai hướng của cùng một kết nối sẽ rơi vào các nhân khác nhau, do đó trạng thái mỗi luồng phải tách theo hướng.

Khi kênh liên kết phân tán đầy, xử lý như rơi gói của thẻ mạng, không chặn nhân điều khiển. Phản hồi lên mỗi lô tối đa chiếm khoảng `64 - 64/(số nhân+1)`, chừa không gian cho lối ra của chính nhân này.

Lối ra của kết nối trực tiếp, owner phân tán và nhân worker đều quay vòng song song với nhận gói/xuống: khi `poll_tun_tx` `Pending` lâu vẫn nhận gói và phản hồi dừng; nó phải hủy được. Sau khi trả về `Ok(0)`, phải chờ sự kiện nhận gói, trả gói hay xuống lần tiếp theo mới quay vòng lại.

### Kiểm tra hình học

Hình học bộ đệm nhận gói do `TunCfg` quyết định, `Vnet::spec` chỉ có thể yêu cầu ít hơn. Khi dự phòng đầu, dự phòng cuối hoặc MTU vượt giá trị cấu hình, `run_pinned` từ chối mạng đó trước khi mở thiết bị, không giao khối hẹp hơn cam kết cho nó.

`serve_local` không lấy được `TunCfg`, việc so sánh này do người gọi chịu trách nhiệm.

### Dừng và lỗi

Bất kỳ nhân nào kết thúc (báo lỗi hoặc stop) đều phát sóng dừng các nhân còn lại, hành vi trực tiếp và phân tán nhất quán.

Sau khi tất cả kết thúc, trả về lỗi của nhân thất bại có chỉ mục nhỏ nhất, không phải nhân lỗi sớm nhất về thời gian; `Closed` chỉ làm phương án dự phòng, khi có lỗi thực sẽ trả về lỗi thực.

`run_pinned` bản thân không có tham số dừng, nguồn stop không bao giờ hoàn tất, do đó chỉ kết thúc bằng lỗi. Cần dừng sạch thì dùng `run_pinned_with_stop`, sau khi kết thúc các nhân thực thi `on_detach` bình thường và trả về `Ok(())`.

## Dừng lịch sự

`run_pinned_with_stop` nhận một nhà máy dừng. Nhà máy được gọi một lần cho mỗi nhân, nhưng chỉ cần **bất kỳ** future nào hoàn tất, runner sẽ phát sóng sự kiện dừng đến các nhân còn lại; giấy phép lưu trữ của `Notify::notify_one` đủ bao phủ cửa sổ "chưa poll", trong khi `notify_waiters` sẽ mất sự kiện khi không có người chờ.

`itun::stop::ctrl_c` hoàn tất khi Ctrl+C lần đầu, trên Unix đồng thời phản hồi `SIGTERM`. Nó phải được poll lần đầu trong runtime hio mới được trang bị; backend không thể trang bị tín hiệu sẽ để future treo vĩnh viễn, từ đó giữ thiết bị chạy, thay vì biến hạ tầng tín hiệu thiếu thành dừng im lặng.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // Nhà máy được gọi một lần cho mỗi nhân; bất kỳ future nào hoàn tất sẽ dừng toàn bộ nhân.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Mặt điều khiển chỉ tồn tại trên nhân giữ handle điều khiển. Nhân đó sẽ tiếp tục xử lý lệnh cho đến khi `on_detach` của các nhân còn lại kết thúc; chờ cổng đóng có giới hạn 5 giây, do đó mọi nhân đều có thể dọn địa chỉ và định tuyến trong detach. Nhưng việc gọi trả về vẫn phụ thuộc vào future của mỗi nhân có kết thúc hay không, khi bản thân mạng không bao giờ trả về sẽ không bị hủy ép.

`serve_local` cũng nhận future `stop`. Ví dụ dừng mô phỏng cục bộ đầy đủ xem `examples/ctrl_c.rs`.

Khi cần quay vòng trong vòng lặp render mà không chờ future, sử dụng latch `CtrlC` của [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Trang bị Ctrl+C và SIGTERM Unix trong runtime hio.
  if !sig.watch_shutdown() {
    // Thread hiện tại không nằm trong runtime hio, tín hiệu chưa được trang bị.
    return;
  }
  loop {
    // Render một khung; mỗi khung chỉ đọc nguyên tử một lần, không tạo future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` và `hio_ctrl_c` dùng chung cùng một backend tín hiệu. Miễn là không gọi `watch` / `watch_shutdown`, việc giữ latch bản thân không cài đặt bộ xử lý tiến trình, cũng không gây tác dụng phụ toàn cục.

## Điều khiển động

Mỗi cổng vào đều giao `CtlHandle` có thể nhân bản cho mạng ảo. Tác vụ phía dưới có thể thêm/xóa địa chỉ IPv6 ảo và định tuyến trong khi thiết bị đang chạy, hoặc điều chỉnh MTU.

Handle gửi một lệnh và chờ nhân điều khiển áp dụng: toàn trình không lock, bản thân lệnh được di chuyển chứ không nhân bản, hàng đợi chỉ phân bổ khi mở rộng.

- Handle tạo cho một lần chạy đã kết thúc trả về `Closed` ngay lập tức.
- Handle tạo khi chưa có runner nào giữ dịch vụ điều khiển sẽ chờ lần chạy tiếp theo, vì đó mới là thời điểm nhân điều khiển tồn tại và xử lý lệnh.
- Dịch vụ điều khiển đóng thế hệ hiện tại và mở thế hệ mới trống khi chạy kết thúc, do đó lệnh gửi đến muộn trong cuộc đua cũng nhận được `Closed`, chứ không phải không bao giờ được phản hồi.

## Demo sử dụng

### Mạng ảo tùy chỉnh và điều khiển động

Triển khai `Vnet` để xử lý gói IPv6 từ kernel, và thông qua `CtlSink` thêm/xóa địa chỉ, định tuyến hoặc điều chỉnh MTU trong thời gian chạy:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // Ghi địa chỉ IPv6 ảo ban đầu khi mount.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Thêm nhãn đóng gói vào phần đuôi dự phòng tại chỗ, không cần di chuyển dữ liệu tải.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Ở gói đầu, thêm địa chỉ, định tuyến và điều chỉnh MTU một lần, các lô sau không lặp lại gọi hệ thống.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

Ví dụ chạy đầy đủ xem `examples/echo_mock.rs`.

### Chạy cục bộ

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` nằm trong `itun::mock`, không được xuất lại ở gốc crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` thì import trực tiếp từ gốc `itun`.

### Phân lưu nhiều mạng ảo dùng chung một thẻ mạng

Module `mux` (kích hoạt mặc định) dùng `ClaimTable` kiểm tra trùng lặp tiền tố và phát mức tăng điều khiển tối thiểu, qua `MuxRouter` phân phát theo bộ nhớ đệm luồng đến mạng ảo tương ứng:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // Tham số thứ ba là MTU của chính thiết bị: khi mạng cuối cùng khai báo MTU rời đi, dùng nó để khôi phục.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

Ví dụ đầy đủ xem `examples/mux_demo.rs`.

## Giao diện

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

Điều khiển một hàng đợi và một mạng ảo trên nhân hiện tại. Trước tiên kiểm tra `Vnet::spec` có thể được khối hồ gói chứa, sau đó mount mạng, gửi/nhận xen kẽ, sau khi dừng hoặc lỗi thì thực thi `on_detach`. Lỗi vòng lặp được báo cáo ưu tiên, nếu không thì báo lỗi unmount.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

Chạy gắn nhân theo `queue_cnt`, mỗi nhân một mạng ảo. `Placement` chọn CPU, mặc định ưu tiên nhân hiệu năng vật lý. Không có nguồn dừng thì chỉ trả về khi thiết bị lỗi hoặc nhân worker phân tán kết thúc.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

Tương tự `run_pinned`, nhưng mỗi nhân nhận một future dừng; bất kỳ future nào hoàn tất sẽ phát sóng dừng và kết thúc bằng `Ok(())`. Số nhân, topolog và hình học đều được kiểm tra trước khi mở thiết bị.

### `CtlServer::new`

Bao đóng một handle điều khiển thiết bị đồng bộ đã mở. Mỗi nhân thiết bị chỉ nên có một instance dịch vụ.

### `CtlServer::handle`

Tạo `CtlHandle` trỏ đến thế hệ điều khiển hiện tại. Sau khi chạy kết thúc, handle này gửi lệnh sẽ trả về `Closed`; handle tạo trước khi chạy bắt đầu sẽ chờ lần chạy tiếp theo.

### `CtlServer::ctl`

Mượn handle thiết bị đồng bộ do dịch vụ giữ, dùng để cấu hình trước khi chạy hoặc đọc lại sau khi chạy.

### `CtlHandle`

Triển khai `CtlSink`, `'static + Send + Sync + Clone`. `submit` đưa `CtlCmd` vào hàng đợi không lock và hoàn tất sau khi nhân điều khiển áp dụng; phương thức nhanh cho địa chỉ, định tuyến và MTU do `CtlSink` cung cấp.

### `stop::ctrl_c`

Chờ Ctrl+C lần đầu, trên Unix đồng thời chờ `SIGTERM`. Dùng làm nhà máy cho `run_pinned_with_stop` hoặc future stop cho `serve_local`. Khi không có backend tín hiệu khả dụng sẽ treo vĩnh viễn.

### `open_plat`

Mở thiết bị theo nền tảng đích và trả về `(PlatCtl, Vec<PlatQueue>)`. Linux sẽ đưa giao diện lên; macOS mở hàng đợi trước rồi dùng tên của nó để xây dựng mặt điều khiển; Windows mở hoặc tạo adapter và phiên Wintun.

### `PlatCtl` / `PlatQueue`

Handle điều khiển và kiểu hàng đợi nền tảng được chọn ở thời gian biên dịch: Linux là `LinuxTunCtl` / `LinuxTunQueue`, macOS là `MacTunCtl` / `MacTunQueue`, Windows là `WinTunCtl` / `WinTunQueue`. Hai loại lần lượt triển khai `TunCtl` và `TunQueue<Batch = PktBatch>`.

### `Error`

Lỗi tầng facade: `Tun(TunError)` chuyển tiếp lỗi hợp đồng, `Io(std::io::Error)` chuyển tiếp lỗi hệ điều hành của runtime hoặc thiết bị.

### `Result`

`Result<T>` là alias của `std::result::Result<T, Error>`, được `serve_local`, `run_pinned` và `run_pinned_with_stop` sử dụng.

## Đặc trưng tùy chọn

- `mux` (mặc định): xuất lại `itun_mux` thành `itun::mux`, dùng một thẻ mạng phục vụ nhiều mạng ảo.
- `mock`: xuất lại `itun_mock` thành `itun::mock`, cung cấp thiết bị kiểm thử không cần đặc quyền. `MockTunPair` chỉ có thể import từ đây.
- `hot`: xuất lại `elev` nguyên dạng; xuất lại `hotup` thành `itun::hot`, xuất lại `hotup::abi` thành `itun::abi`, dùng cho nâng cấp đặc quyền, dịch vụ hệ thống, cập nhật nóng thư viện động và tệp thực thi.
- `full`: đồng thời kích hoạt `mux`, `hot` và `mock`.

## Chi tiết đánh hiệu năng

${ ./bench/detail.md }

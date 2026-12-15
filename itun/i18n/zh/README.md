# itun

基于 [hio](https://atomgit.com/net3/hio) 的跨平台 IPv6 虚拟网卡外观库。

向业务代码屏蔽 Linux、macOS 与 Windows 的内核接口差异，提供绑定到核心的收发循环、单核包池、运行时地址与路由控制，以及一条虚拟网卡承载多个虚拟网络的能力。

覆盖网络、隧道和传输协议实现只需依赖本 crate，不需要直接选择平台后端。

## 性能评测

${ ./bench.md }

## 模块结构

- [itun_trait](https://crates.io/crates/itun_trait)：IPv6 设备控制、动态地址/路由变更、`TunQueue` 与 `Vnet` 异步契约。
- [itun_pkt](https://crates.io/crates/itun_pkt)：零清零单核 `PktPool`（默认 128 字节头预留与 32 字节尾预留）、IPv6 解析过滤、RFC 1071 校验和与 GRO/GSO 引擎。
- [itun_linux](https://crates.io/crates/itun_linux)：`IFF_MULTI_QUEUE` 每核独立队列、`IFF_VNET_HDR` TCP/UDP GSO/GRO 卸载、`AF_NETLINK` 控制与 `IFA_F_NODAD`。
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` 配合 `recvmsg_x` / `sendmsg_x` 批量向量化收发与 BSD `ioctl` / `PF_ROUTE`。
- [itun_win](https://crates.io/crates/itun_win)：Wintun 共享内存环接入 IOCP 等待包，IP Helper 配置 `DadTransmits = 0`。
- [itun_mock](https://crates.io/crates/itun_mock)：无特权确定性双向模拟网卡。
- [itun_mux](https://crates.io/crates/itun_mux)：前缀重叠校验表、最小控制增量与单核流缓存分流器（默认随 `mux` 特性启用）。
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：跨平台提权与系统服务、动态库与可执行文件热升级监督及旧版本异步回收（随 `hot` 特性启用）。

平台后端由编译期别名 `PlatCtl`、`PlatQueue`、`open_plat` 选择，包路径和控制路径都没有 `dyn` 分发。

## 与 hio 的关系

运行时、通道与信号处理已经统一到 [hio](https://atomgit.com/net3/hio)，包块分配统一到 [hio_buf](https://crates.io/crates/hio_buf)。

本 crate 打开 hio 的 `chan` 与 `signal` 特性：

- `CtlHandle` 使用 `hio::chan` 的无锁 MPMC 通道与一次性应答单元，把控制指令从任意核送到设备核。
- `stop::ctrl_c` 使用 `hio::signal` 的一次性停机观察，与进程信号后端共享同一个闩锁。

平台后端各自打开 `watch` 特性，用 `hio::watch::wait_raw_fd` 等待 TUN 描述符、控制套接字或 Wintun 事件就绪，不空转轮询。

业务代码只依赖 `itun`，无需直接选择或配置 hio 的平台驱动。

## 运行方式

`run_pinned` 接收 `&TunCfg` 与一个“按下标创建虚拟网络”的闭包；`serve_local` 接收已经打开的队列、控制面、包池与一个虚拟网络。

### `serve_local`

当前线程独占一条队列，收发在同一轮里交错，适合单核转发、测试或由调用方自行管理线程的场景。

控制通道在同一核心上并发驱动，因此本地或跨核提交的控制指令都能唤醒控制核心，不依赖定时轮询。

### `run_pinned`

按 `queue_cnt` 绑核运行。每个核的虚拟网络由闭包按下标创建；闭包会被调用两次：打开设备前只读取 `Vnet::spec` 以拒绝装不下的几何，随后在该核上再创建真正运行的实例。构造函数不能占用独占资源，因为探测实例会立即丢弃。

队列数量与核数的对应关系：

- 后端返回的队列数等于核数时，每核独占一条队列，直接驱动设备。
- 后端只暴露一条队列时（`utun`、Wintun），0 号核持有设备，并按流的哈希把包扇出到其余核。
- 队列数既不是核数也不是 1（0，或多于一条又不等于核数）视为后端不支持，直接报错，而不是把剩余队列硬拆给多个核。

扇出的路由键是单向五元组哈希，同一条连接的两个方向会落到不同核，因此每流状态要按方向分开。

扇出链路的通道满时按网卡丢包处理，不阻塞控制核。上行回复每批最多占用约 `64 - 64/(核数+1)`，给本核自身的出口留出空间。

直连、扇出 owner 与工作核的出口都与收包/下行并发轮询：`poll_tun_tx` 长期 `Pending` 时仍能收包并响应停机；它必须可取消。返回 `Ok(0)` 后，要等下一次收包、回包或下行事件才重新轮询。

### 几何校验

收包缓冲的几何由 `TunCfg` 决定，`Vnet::spec` 只能要得更少。头部预留、尾部预留或 MTU 超过配置值时，`run_pinned` 在打开设备前就拒绝该网络，不会把比承诺更窄的块交给它。

`serve_local` 拿不到 `TunCfg`，这项比较由调用方负责。

### 停机与错误

任一核结束（报错或 stop）都会广播停止其余核，直连与扇出行为一致。

全部结束后返回下标最小的失败核的错误，而不是时间上最早的那个；`Closed` 只作兜底，存在真实错误时返回真实错误。

`run_pinned` 本身不带停机参数，stop 源永不完成，因此只能以错误结束。需要干净停机时用 `run_pinned_with_stop`，结束后各核走正常 `on_detach` 并返回 `Ok(())`。

## 优雅停机

`run_pinned_with_stop` 接收一个停机工厂。工厂每核调用一次，但只要**任一个** future 完成，runner 就会把停止事件广播给其余核；`Notify::notify_one` 的存储许可足以覆盖“尚未 poll”的窗口，而 `notify_waiters` 在无等待者时会丢事件。

`itun::stop::ctrl_c` 在第一次 Ctrl+C 时完成，Unix 上同时响应 `SIGTERM`。它必须在 hio 运行时内首次 poll 才会武装；无法武装信号的后端会让 future 永久挂起，从而保持设备运行，而不是把缺失的信号设施变成静默停机。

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
  // 工厂每核调用一次；任一 future 完成就会停止全部核心。
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

控制面只存在于持有控制句柄的核上。该核会一直处理命令，直到其余核的 `on_detach` 结束；等待端口关闭有 5 秒上限，因此各核都能在 detach 里清理地址与路由。但调用返回仍取决于各核 future 是否结束，网络自身永不返回时不会被强行取消。

`serve_local` 同样接受 `stop` future。完整的本地模拟停机示例见 `examples/ctrl_c.rs`。

需要在渲染循环里轮询而不等待 future 时，使用 [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) 的 `CtrlC` 闩锁：

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // 在 hio 运行时内武装 Ctrl+C 与 Unix SIGTERM。
  if !sig.watch_shutdown() {
    // 当前线程不在 hio 运行时内，信号未武装。
    return;
  }
  loop {
    // 渲染一帧；每帧只做一次原子读取，不创建 future。
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` 与 `hio_ctrl_c` 共用同一个信号后端。只要不调用 `watch` / `watch_shutdown`，持有闩锁本身不安装进程处理器，也不会产生全局副作用。

## 动态控制

每个入口都会把可克隆的 `CtlHandle` 交给虚拟网络。下游任务可以在设备运行期间增删虚拟 IPv6 地址与路由，或调整 MTU。

调用方提交指令后等待控制核返回执行结果。控制核按入队顺序分批处理指令，即使没有数据包到达，也能响应跨核请求。

在 hio 运行时内，监听任务只暂存最早的一条指令，等控制核处理后再通过 `hio::sync::Notify` 继续接收。其余指令留在跨核队列中。手动驱动时，调用方直接轮询该队列。两种方式在指令持续到达时都会定期让出执行权。

- 为已经结束的运行创建的句柄立即返回 `Closed`。
- 在尚无 runner 持有控制服务时创建的句柄会等待下一次运行，因为那才是控制核存在并处理指令的时刻。
- 控制服务在运行结束时关闭当前世代并打开空的新世代，因此竞态中晚到的提交也会得到 `Closed`，而不是永不应答。

## 使用演示

### 自定义虚拟网络与动态控制

实现 `Vnet` 处理来自内核的 IPv6 数据包，并通过 `CtlSink` 在运行时增删地址、路由或调整 MTU：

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
    // 挂载时写入初始虚拟 IPv6 地址。
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // 在预留尾部就地追加封装标记，无需搬移负载数据。
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // 首包时一次性添加地址、路由并调整 MTU，后续批次不再重复系统调用。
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

完整可运行示例见 `examples/echo_mock.rs`。

### 本地运行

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

`MockTunPair` 位于 `itun::mock`，不在 crate 根重导出；`CtlServer`、`serve_local`、`run_pinned_with_stop` 则直接从 `itun` 根导入。

### 多虚拟网络共享单网卡分流

默认开启的 `mux` 模块使用 `ClaimTable` 校验前缀重叠并下发最小控制增量，通过 `MuxRouter` 按流缓存分发到对应虚拟网络：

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
  // 第三个参数是设备自身的 MTU：最后一个声明 MTU 的网络离开时用它复原。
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

完整示例见 `examples/mux_demo.rs`。

## 接口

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

在当前核心驱动一条队列与一个虚拟网络。先校验 `Vnet::spec` 能由池块承载，再挂载网络，交错收发，停止或出错后执行 `on_detach`。循环失败优先报告，否则报告卸载失败。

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

按 `queue_cnt` 绑核运行，每核一个虚拟网络。`Placement` 选择 CPU，默认优先物理性能核。没有停机源时只能在设备错误或扇出工作核结束时返回。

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

与 `run_pinned` 相同，但每核获得一个停机 future；任一完成即广播停止，并以 `Ok(())` 结束。核心数、拓扑与几何都会在打开设备前检查。

### `CtlServer::new`

包装一个已打开的同步设备控制句柄。每个设备核只应有一个服务实例。

### `CtlServer::handle`

创建指向当前控制世代的 `CtlHandle`。运行结束后该句柄提交指令返回 `Closed`；运行开始前创建的句柄等待下一次运行。

### `CtlServer::ctl`

借用服务持有的同步设备句柄，可用于运行前配置或运行后回读。

### `CtlHandle`

实现 `CtlSink`，`'static + Send + Sync + Clone`。`submit` 把 `CtlCmd` 送入无锁队列并在控制核应用后完成；地址、路由与 MTU 的快捷方法由 `CtlSink` 提供。

### `stop::ctrl_c`

等待第一次 Ctrl+C，Unix 上同时等待 `SIGTERM`。作为 `run_pinned_with_stop` 的工厂或 `serve_local` 的 stop future 使用。没有可用信号后端时永久挂起。

### `open_plat`

按目标平台打开设备并返回 `(PlatCtl, Vec<PlatQueue>)`。Linux 会把接口拉起；macOS 先开队列再由其名字建立控制面；Windows 打开或创建 Wintun 适配器与会话。

### `PlatCtl` / `PlatQueue`

编译期选定的平台控制句柄与队列类型：Linux 为 `LinuxTunCtl` / `LinuxTunQueue`，macOS 为 `MacTunCtl` / `MacTunQueue`，Windows 为 `WinTunCtl` / `WinTunQueue`。两者分别实现 `TunCtl` 与 `TunQueue<Batch = PktBatch>`。

### `Error`

外观层错误：`Tun(TunError)` 转发契约失败，`Io(std::io::Error)` 转发运行时或设备的操作系统失败。

### `Result`

`Result<T>` 是 `std::result::Result<T, Error>` 的别名，`serve_local`、`run_pinned` 与 `run_pinned_with_stop` 使用它。

## 可选特性

- `mux`（默认）：重导出 `itun_mux` 为 `itun::mux`，用一条网卡承载多个虚拟网络。
- `mock`：重导出 `itun_mock` 为 `itun::mock`，提供无特权测试设备。`MockTunPair` 只能从这里导入。
- `hot`：原样重导出 `elev`；把 `hotup` 重导出为 `itun::hot`，把 `hotup::abi` 重导出为 `itun::abi`，用于提权、系统服务、动态库与可执行文件热升级。
- `full`：同时开启 `mux`、`hot` 与 `mock`。

## 性能评测明细

${ ./bench/detail.md }

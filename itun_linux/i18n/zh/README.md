# itun_linux

Linux 原生多队列与卸载加速 TUN 后端。

通过 `IFF_MULTI_QUEUE` 为每颗核心绑定独立队列描述符，通过 `IFF_VNET_HDR` 在包头的预留区原地读写 virtio 卸载头，并通过原生 `AF_NETLINK` 管理 IPv6 地址与路由。

适合在 Linux 上构建每核独占队列、需要 GSO/GRO 卸载与低系统调用开销的覆盖网络或转发程序。

端到端吞吐、延迟与竞品对比见 [itun 的性能评测](https://atomgit.com/net3/tun/blob/main/itun/i18n/zh/README.md#性能评测)。

## 核心能力

### 设备与队列

`LinuxTun::open` 创建一块 TUN 接口，返回控制句柄与按配置数量打开的队列。第一条队列负责创建接口并由内核分配名字，其余队列附加到同一接口；队列数上限为 256。

启用 `vnet_hdr` 时，每条队列在包头预留区中读写 10 字节 `virtio_net_hdr`，头部预留必须至少 10 字节。

设备打开时协商卸载能力：

- 请求 `TUN_F_CSUM`、`TUN_F_TSO6` 与 `TUN_F_USO6`。
- 老内核拒绝 `TUN_F_USO6` 时回退为仅 TCP 卸载，设备仍可正常打开；`LinuxTunCtl::udp_gso` 报告 UDP 分段卸载是否可用。
- 关闭 `vnet_hdr` 时把设备级卸载掩码清零，避免持久接口沿用上一个进程的配置。

打开时用 `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` 把设备聚合上限压到“池块 − 头部预留 − 尾部预留”，避免接近 64 KiB 的聚合读后没有载体。老内核不接受该属性时跳过，只损失极近上限的一个聚合，不影响打开。

### 收包

队列描述符以 `O_NONBLOCK` 打开。每次收包尝试一次非阻塞读；空队列把描述符交给 `hio` 的 `wait_raw_fd`，就绪后再读，不空转轮询。

启用 `vnet_hdr` 时使用两段 `readv`：第一段直接读进包头预留区，第二段接一个可复用的 64 KiB 溢出缓冲区。超过首个 iovec 的 GSO 超级包只复制一次到能容纳它的池块，然后正常提交。

收到包后：

- 解码 virtio 头，剥离 10 字节框架；无法解析的框架直接丢弃。
- 带 GSO 描述符的包按队列几何拆成普通段，拆失败时回滚已追加的段。
- `needs_csum` 的包就地补全校验和并清除标记。
- 按目的地址做链路本地/组播过滤，再计算流哈希。

刚收到过包的队列会额外做几次立即重试，再挂起等待，以减少每批一次的调度往返；空闲队列在第一次空读后就挂起。

没有 `hio` 运行时，队列返回 `NotSupported`，不会 panic。

### 发包

未启用 `vnet_hdr` 时，先用 `wire_ready` 把 GSO 与待补校验和的包改写成可直接上线的普通包。

启用 `vnet_hdr` 时：

- 先剔除内核会拒绝的坏描述符，避免一个包让整轮写失败。
- 批内至少两个包时做同流合并，小段合成超级包，由内核一次分段。
- UDP 合并只在 `TUN_F_USO6` 协商成功后启用。
- 每包用常驻的 10 字节 scratch 头做 `writev`，不修改原包。

发送遇到 `EAGAIN` 时挂起等待写就绪。短写说明部分字节已经上线，该包随错误一起丢弃，不会重试。

### 控制面

`LinuxTunCtl` 通过原生 `AF_NETLINK` 增删 IPv6 地址与静态路由，不调用 `ip` 或 `ifconfig`。

- 注入地址时启用 `IFA_F_NODAD`，跳过重复地址检测延迟。
- 地址与路由快照在打开、接口启停和前缀冲突时刷新；普通添加按内核确认记账，删除地址后重读路由快照，因为内核会同时解开钉住路由的首选源。
- 一个地址只保留一种前缀；同一地址的另一前缀会先删后加，删除会清掉钉住路由的首选源。
- metric `0` 归一化为内核默认优先级 `1024`。
- 只删除快照中记录的路由；系统或其他进程建立的同目的路由不会被误删。
- 关闭卸载时清零设备掩码。

## 使用

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // 地址与路由要在接口处于 up 状态后才生效。
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // 内核未协商 UDP 分段卸载，发送侧不会合并 UDP 数据报。
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // 每条队列应绑定到自己的核心；这里只演示单条队列的收包调用。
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

控制面增删地址与路由：

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // 首选源必须是已在本接口上声明的地址。
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## 权限

打开 `/dev/net/tun`、`TUNSETIFF`、修改接口 MTU 与标志、通过 netlink 增删地址和路由都需要 `CAP_NET_ADMIN`，通常以 root 运行。

权限不足时操作系统错误会映射为 `TunError::PermissionDenied`。crate 不会自行提权；需要提权或服务化时，可配合 `itun` 的 `hot` 特性使用 [elev](https://crates.io/crates/elev)。

## 接口

### `LinuxTun::open`

创建设备并返回 `(LinuxTunCtl, Vec<LinuxTunQueue>)`。配置非法、队列数超过 256、头部预留装不下 virtio 头、几何超过池块或操作系统调用失败时返回错误。

### `LinuxTunQueue`

实现 `TunQueue<Batch = PktBatch>`，提供 `queue_idx`、`recv_batch`、`send_batch`。队列应各自绑定到独立核心。

### `LinuxTunCtl::set_up`

用 `SIOCGIFFLAGS` / `SIOCSIFFLAGS` 只切换 `IFF_UP`，保留其他标志，并刷新地址与路由快照。

### `LinuxTunCtl::udp_gso`

报告设备是否接受 `TUN_F_USO6`。只有为真时，发送侧才合并 UDP 分段。

### `LinuxTunCtl` 的 `TunCtl` 实现

提供 `name`、`if_idx`、`mtu`、`set_mtu`、`add_addr`、`del_addr`、`addr_li`、`add_route`、`del_route`、`route_li`、`norm_route`。MTU 不能高于打开值；地址与路由删除按设备身份匹配，已不存在视为成功。

## 依赖

- [itun_trait](https://crates.io/crates/itun_trait)：队列、控制面与地址类型。
- [itun_pkt](https://crates.io/crates/itun_pkt)：池、IPv6 解析、校验和与 GRO/GSO。
- [hio](https://atomgit.com/net3/hio)：`watch` 特性提供的文件描述符就绪等待。
- [libc](https://crates.io/crates/libc)：TUN ioctl 与 netlink 系统调用。

# itun_mac

macOS `utun` 批量向量收发与原生 BSD 控制后端。

通过 XNU 的 `recvmsg_x` / `sendmsg_x` 单次系统调用搬运最多 64 个数据包，并用两段 `iovec` 把 4 字节协议族头与 IPv6 负载分开，接收路径不搬移也不清零负载。

控制面直接使用 BSD `ioctl` 与 `PF_ROUTE` 路由报文，不启动 `ifconfig` 或 `route` 进程。

## 性能评测

${ ./bench.md }

## 核心能力

### 批量收发

一条 `utun` 控制套接字就是一条队列，无论配置的队列数是多少；需要多核时由上层在单队列上按流哈希扇出。

`MacTunQueue` 在打开时探测私有符号 `recvmsg_x` 与 `sendmsg_x`：

- 符号可用时，一次调用移动最多 64 个包。
- 沙箱隐藏符号时，自动回退为每包一次 `recvmsg` / `sendmsg`。

接收槽位预分配池包，第二个 iovec 直接指向包负载，第一个指向 4 字节协议族 scratch 区。内核写完后只提交实际长度，不复制、不清零。

发送每个槽位恢复 IPv6 族标记，再用两段 iovec 发送；一个接收轮次会覆盖这些 scratch 槽，所以每次发送都重新写入。

空队列通过 `hio` 的 kqueue 就绪等待挂起；刚收到过包的队列先做几次立即重试再挂起。没有 `hio` 运行时返回 `NotSupported`。

接收槽位能容纳的帧长由池块减去头部与尾部预留决定，因此 `mtu_bound` 可能小于块大小；超过界限的帧不会被接收。

### 控制面

`MacTunCtl` 管理接口启停、MTU、IPv6 地址与路由：

- 接口标志与 MTU 走 `SIOCGIFFLAGS` / `SIOCSIFMTU`。
- 地址走 `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`，添加时带 `IN6_IFF_NODAD`。
- 路由走 `PF_ROUTE` 套接字上的 `RTM_ADD` / `RTM_DELETE`。

地址换前缀会先删旧形状再添加，因为 Darwin 接受二次 alias 但保留旧掩码。删除地址不会改写内核路由行，只在快照中清掉钉住它的首选源：内核会保留该行并让系统另选源地址，重写反而可能把路由删掉。

地址换前缀时，钉住它的路由会先被捕获，地址装回后重装：

- 删除失败：快照改为无源形态。
- 删除成功但重加带源失败：尽力重加一条无源路由，避免目的地黑洞；只有这次回退也失败才从快照移除该条。

路由快照每个目的前缀只保留一条，因为路由套接字按目的地加掩码匹配。添加遇到 `EEXIST` 表示已有路由拥有该前缀，但不保证是本句柄安装的，因此不记入快照；删除也只下发快照中记录的目的地，避免误删宿主自己的路由。

## 使用

`utun` 由内核分配单元名，所以先打开队列拿到名字，再把名字、MTU 与队列能承受的上界交给控制面：

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // 控制面先应用 MTU 并把接口拉起来。
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

收发包与其他后端一致：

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

## 权限

创建 `utun` 控制套接字、修改接口标志与 MTU、增删地址和路由都需要 root 权限。

权限不足时错误会映射为 `TunError::PermissionDenied`。crate 不会自行提权；需要以系统服务运行或提权时，可配合 `itun` 的 `hot` 特性使用 [elev](https://crates.io/crates/elev)。

## 接口

### `MacTunQueue::open`

按 `TunCfg` 打开一条 `utun` 队列。空名字或 `utun` 让内核分配单元，`utun<N>` 请求指定单元。配置非法、收包几何装不进池块或套接字设置失败时返回错误；缓冲区调优失败不影响打开。

### `MacTunQueue::name`

返回内核分配的接口名。

### `MacTunQueue::mtu_bound`

返回当前池块与预留下能接收的最大 MTU。控制面用它拒绝会在接收时被截断的 MTU。

### `MacTunCtl::open`

打开控制面、应用 MTU 并把接口拉起来。`max_mtu` 通常传 `queue.mtu_bound()`；MTU 低于 IPv6 最小值返回 `InvalidMtu`，高于上界返回 `NoSpace`。

### `MacTunCtl` 的 `TunCtl` 实现

提供 `name`、`if_idx`、`mtu`、`set_mtu`、地址与路由增删和回读。地址与路由的删除都是幂等的；路由按目的地匹配。

## 依赖

- [itun_trait](https://crates.io/crates/itun_trait)：队列、控制面与地址类型。
- [itun_pkt](https://crates.io/crates/itun_pkt)：池、IPv6 解析、校验和与分段。
- [hio](https://atomgit.com/net3/hio)：`watch` 特性提供的 kqueue 就绪等待。
- [hio_mac](https://crates.io/crates/hio_mac) / [hio_reactor](https://crates.io/crates/hio_reactor) / [hio_posix](https://crates.io/crates/hio_posix)：XNU `recvmsg_x` / `sendmsg_x` 探测、`MsghdrX` 报文头与 `set_cloexec_nonblock` 封装。
- [libc](https://crates.io/crates/libc)：Darwin 控制套接字、ioctl 与路由报文。

## 性能评测明细

${ ./bench/detail.md }

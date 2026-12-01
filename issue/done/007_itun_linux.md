# 007 实现 `itun_linux` 高性能 Linux TUN 后端与原生 Netlink 控制面

目标包: `itun_linux`
目标文件: `itun_linux/src/{lib.rs, error.rs, queue.rs, netlink.rs, ctl.rs}`, `itun_linux/tests/main.rs`
前置依赖: `002`, `004`

## 一、背景与动机

对标并超越 `../tun-rs` 与 `../wireguard-go/tun/tun_linux.go`，在 Linux 上压榨用户态 TUN 极限性能：
1. 开启 `IFF_TUN | IFF_NO_PI | IFF_MULTI_QUEUE | IFF_VNET_HDR` 与 `TUNSETOFFLOAD`（`TUN_F_CSUM | TUN_F_TSO6 | TUN_F_USO6`，兼容老内核回退 TCP-only），允许单次 64KB 级 GRO/GSO 超大包穿过内核边界，大幅降低系统调用密度。
2. 规避 `/dev/net/tun` 上 `IORING_OP_READ` 已知的 `-EAGAIN` 空转风暴：采用 `O_NONBLOCK` 紧循环批量 `read`/`write` 排空（最高 64 包/轮）+ 队列空时交给 `hio` `WatchDriver::raw_fd_wait`（在 `io_uring` 下走 `IORING_OP_POLL_ADD`，在 `epoll` 下走 `EPOLLONESHOT`）。
3. 借助 `PktBuf` 预留 `headroom`，将 10 字节 `virtio_net_hdr` 直接原位读写于 `headroom` 区域，实现零 `memmove`。
4. 控制面采用纯 Rust 原生 `AF_NETLINK`（`NETLINK_ROUTE`）+ `ioctl`，零外部进程调用，设置 `IFA_F_NODAD` 消除动态添加 IPv6 地址时的 1~2 秒 DAD 丢包窗口，并支持 `RTA_PREFSRC` 源地址提示。

## 二、核心设计与规范要求

1. `queue.rs`（`LinuxTun` 与 `LinuxTunQueue`）：
   - `LinuxTun::open(cfg: &TunCfg) -> Result<(LinuxTunCtl, Vec<LinuxTunQueue>)>`：
     - 打开 `/dev/net/tun`（`O_RDWR | O_CLOEXEC | O_NONBLOCK`），不存在时尝试 `mknod(10, 200)`。
     - 首队列通过 `TUNSETIFF` 创建网卡并取回系统分配的 `ifname`；若 `queue_cnt > 1` 且开启 `IFF_MULTI_QUEUE`，再打开 `queue_cnt - 1` 个绑定相同 `ifname` 的队列 fd（每核独占 1 个队列 fd）。
     - 根据 `cfg.vnet_hdr` 配置 `TUNSETOFFLOAD`；关闭时显式清零 `tunsetoffload(fd, 0)` 防止持久化网卡残留 GSO 状态（参考 `../tun-rs/src/platform/linux/device.rs`）。
   - `LinuxTunQueue` 实现 `itun_trait::TunQueue`：
     - `recv_batch`：从 `PktPool` 分配带 `headroom` 块，设置读指针偏移为 `headroom - VIRTIO_NET_HDR_LEN`（开启 `vnet_hdr` 时），循环非阻塞 `libc::read` 最多 `64` 包直到 `EAGAIN`；首包遇 `EAGAIN` 时调用 `driver.raw_fd_wait(raw_fd, RawPollKind::Read).await` 后继续读取。解析 `virtio_net_hdr` 写入 `PktMeta`，通过 `pull_head(VIRTIO_NET_HDR_LEN)` 零拷贝暴露纯 IPv6 载荷并应用 `FilterCfg` 过滤，若需要则在读取后或发送前配合 `GroTable`。
     - `send_batch`：若 `vnet_hdr` 开启则将 `PktMeta` 编码为 10B `virtio_net_hdr` 通过 `push_head(10)` 写入 headroom；若 `vnet_hdr` 关闭而包携带 GSO 元数据则先走 `itun_pkt::gso_split`。循环非阻塞 `libc::write`，遇 `EAGAIN` 则 `raw_fd_wait(raw_fd, RawPollKind::Write).await`。
   - 严禁在热路径使用 `Arc`/`Mutex`/`RwLock`。
2. `netlink.rs` & `ctl.rs`（`LinuxTunCtl` 实现 `itun_trait::TunCtl`）：
   - 纯 Rust `NETLINK_ROUTE` 报文编解码（不引入重型第三方 netlink 框架），支持 `NLM_F_ACK` 错误码校验。
   - `set_up` / `set_mtu`（`SIOCSIFFLAGS` / `SIOCSIFMTU`）。
   - `add_addr` / `del_addr`（`RTM_NEWADDR` / `RTM_DELADDR`，设置 `IFA_F_NODAD`）。
   - `addr_li`（`RTM_GETADDR` 转储本网卡所有 IPv6 地址与前缀）。
   - `add_route` / `del_route`（`RTM_NEWROUTE` / `RTM_DELROUTE`，支持 `RTA_DST`、`RTA_OIF`、`RTA_PRIORITY` 与 `RTA_PREFSRC`）。

## 三、相对参考路径

- `./skill/rust.md`
- `../../io/hio/trait/src/watch.rs`
- `../tun-rs/src/platform/linux/device.rs`
- `../tun-rs/src/platform/linux/offload.rs`
- `../wireguard-go/tun/tun_linux.go`
- `../easytier/easytier/src/common/ifcfg/netlink.rs`
- `../easytier/easytier/src/common/ifcfg/netlink_wire.rs`

## 四、验收标准与执行命令

1. 编写无特权单测（`socketpair` 模拟 fd 收发、Netlink 报文编解码校验）+ 带 `#[ignore = "requires CAP_NET_ADMIN / sudo"]` 或环境检测的真实 Linux TUN 集成测试（验证创建多队列网卡、动态增删多个 IPv6 地址与路由、真实 IPv6 UDP/ICMP 环回通信与 `IFF_VNET_HDR` 大包收发）。
2. `./sh/clippy.sh -p itun_linux` 零警告通过。
3. `./test.sh -p itun_linux` 全部通过；在本机使用 `sudo -n -E` 执行真实网卡集成测试通过。

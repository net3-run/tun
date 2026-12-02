# 008 实现 `itun_mac` 高性能 macOS utun 后端与原生 BSD IPv6 控制面

目标包: `itun_mac`
目标文件: `itun_mac/src/{lib.rs, error.rs, queue.rs, ctl.rs}`, `itun_mac/tests/main.rs`
前置依赖: `002`, `004`

## 一、背景与动机

macOS 的 `utun` 是每包前置 4 字节协议族头（`AF_INET6 = 30` 大端 `0x00, 0x00, 0x00, 0x1e`）的 BSD 控制套接字。参考 `../mycelium/mycelium/src/tun/darwin.rs` 可发现其每包都做了 `copy_within(4.., 0)` 的内存搬移，且只用单包 `read`/`write`。本包利用 Darwin XNU 原生批量系统调用 `recvmsg_x` / `sendmsg_x`（单次系统调用批量收发多包）+ `iovec` 分散聚集（4 字节头单独指向栈上切片或 headroom，彻底消除 `memmove`）+ `hio` `kqueue` `raw_fd_wait`，并采用原生 BSD `ioctl`（`SIOCAIFADDR_IN6` + `IN6_IFF_NODAD`）和 `PF_ROUTE` 套接字管理多虚拟 IPv6 与路由。

## 二、核心设计与规范要求

1. 平台门控与交叉编译友好：
   - 所有 Darwin 系统调用代码置于 `#[cfg(target_os = "macos")]` 模块内，保证在 Linux 上 `cargo check --workspace` 正常，同时用 `cargo check -p itun_mac --target aarch64-apple-darwin` 完整校验 macOS 编译与 clippy。
2. `queue.rs`（`MacTunQueue`）：
   - 通过 `socket(AF_SYSTEM, SOCK_DGRAM, SYSPROTO_CONTROL)` + `CTLIOCGINFO("com.apple.net.utun_control")` + `connect(sockaddr_ctl)` 打开 `utun`（支持 `utun` 自动分配或 `utun<N>`），设置 `O_NONBLOCK` 与 `FD_CLOEXEC`，调优 `SO_RCVBUF` / `SO_SNDBUF` 与 `UTUN_OPT_MAX_PENDING_PACKETS`（兼容失败不致命）。
   - 动态探测/声明 Darwin `msghdr_x`（`#[repr(C)]`）与 `recvmsg_x` / `sendmsg_x` 外部符号（若运行时符号不可用则优雅降级为 `recvmsg`/`sendmsg` 批量循环）。
   - 每个包准备 2 段 `iovec`：`iov[0]` 指向 4 字节头缓冲区、`iov[1]` 直接指向 `PktBuf` payload 缓冲区，零 `memmove`；空队时通过 `hio` `WatchDriver::raw_fd_wait` 挂载至 `kqueue`。
3. `ctl.rs`（`MacTunCtl`）：
   - 使用 `SIOCSIFFLAGS` / `SIOCSIFMTU` 控制链路状态与 MTU。
   - 使用 `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`（设置 `IN6_IFF_NODAD`）动态增删 IPv6 地址，用 `getifaddrs` 查询 `addr_li`。
   - 使用原生 `PF_ROUTE`（`RTM_ADD` / `RTM_DELETE`）报文增删 IPv6 路由（零 `route` / `ifconfig` 子进程调用）。
   - 注意 macOS 自发到自身虚拟 IP 的回环规则（可配置按需处理）。

## 三、相对参考路径

- `./skill/rust.md`
- `../../io/hio/mac/src/watch.rs`
- `../tun-rs/src/platform/macos/device.rs`
- `../tun-rs/src/platform/macos/sys.rs`
- `../wireguard-go/tun/tun_darwin.go`
- `../mycelium/mycelium/src/tun/darwin.rs`

## 四、验收标准与执行命令

1. 编写跨平台协议头与 `msghdr_x` 布局/路由报文编码测试（在所有平台可跑），以及 `#[cfg(target_os = "macos")]` 实机测试。
2. `cargo +nightly clippy -p itun_mac --target aarch64-apple-darwin --tests -- -D warnings` 零警告通过。
3. `./sh/clippy.sh -p itun_mac` 与 `./test.sh -p itun_mac` 通过。

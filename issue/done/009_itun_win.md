# 009 实现 `itun_win` 高性能 Windows Wintun 共享环后端与 IP Helper 控制面

目标包: `itun_win`
目标文件: `itun_win/src/{lib.rs, error.rs, wintun.rs, queue.rs, ctl.rs}`, `itun_win/tests/main.rs`
前置依赖: `002`, `004`

## 一、背景与动机

Windows 下的 SOTA 方案是 Wintun 共享内存无锁环形缓冲区。`../tun-rs` 与 `../wireguard-go` 为等待 `WintunGetReadWaitEvent` 通常阻塞线程或占用工作线程；而 `../../io/hio/win` 已经通过 `ntdll` `NtCreateWaitCompletionPacket` 原生支持将任意可等待 `HANDLE` 零线程开销接入 IOCP（`WatchDriver::raw_fd_wait`）。本包结合 Wintun 共享内存环的批量零系统调用读写与 `hio_win` IOCP 等待包，并使用 Windows 原生 IP Helper API（`DadTransmits = 0`）动态管理多 IPv6 地址与路由。

## 二、核心设计与规范要求

1. `wintun.rs`（动态加载 `wintun.dll`）：
   - 使用 `LoadLibraryW` / `GetProcAddress` 解析 `WintunCreateAdapter`、`WintunOpenAdapter`、`WintunCloseAdapter`、`WintunDeleteDriver`、`WintunStartSession`、`WintunEndSession`、`WintunGetReadWaitEvent`、`WintunReceivePacket`、`WintunReleaseReceivePacket`、`WintunAllocateSendPacket`、`WintunSendPacket`。
   - 支持显式传入 `wintun.dll` 路径或按默认搜索顺序从程序同级目录加载。
2. `queue.rs`（`WinTunQueue`）：
   - `recv_batch`：紧循环调用 `WintunReceivePacket` 批量取包（最多 64 包或环空 `ERROR_NO_MORE_ITEMS`），过滤后拷贝到 `PktPool` 缓冲并立即 `WintunReleaseReceivePacket`；首包即遇环空时，将 `WintunGetReadWaitEvent` 传给 `driver.raw_fd_wait(event_handle, RawPollKind::Read).await` 挂入 IOCP 等待，零额外阻塞线程。
   - `send_batch`：对批内每个包（若含 GSO 先经 `gso_split`），调用 `WintunAllocateSendPacket` 直接获得共享环写指针，写入载荷并调用 `WintunSendPacket` 提交；若环满（`ERROR_BUFFER_OVERFLOW`）记录已发送数或按策略处理。
3. `ctl.rs`（`WinTunCtl`）：
   - 使用 `ConvertInterfaceLuidToIndex` / `SetIpInterfaceEntry`（设置 IPv6 接口 MTU 与 `NlMtu`）、`InitializeUnicastIpAddressEntry` + `CreateUnicastIpAddressEntry` + `DeleteUnicastIpAddressEntry`（强制设置 `DadTransmits = 0`、无限生存期，避开 DAD 延迟）、`GetUnicastIpAddressTable` 查询 `addr_li`，以及 `CreateIpForwardEntry2` / `DeleteIpForwardEntry2` 管理 IPv6 路由。
4. 跨平台编译门控与 `itun_win/clippy.toml`：
   - 仅在 `#[cfg(target_os = "windows")]` 编译 Win32 调用，使 Linux 宿主工作区检查畅通；并通过远程 `winyx` Windows 主机实机验证。

## 三、相对参考路径

- `./skill/rust.md`
- `../../io/hio/win/src/watch/driver.rs`
- `../../io/hio/win/src/wait_packet.rs`
- `../wintun/README.md`
- `../tun-rs/src/platform/windows/ffi.rs`
- `../tun-rs/src/platform/windows/tun/mod.rs`
- `../easytier/easytier/src/common/ifcfg/windows.rs`

## 四、验收标准与执行命令

1. `cargo check -p itun_win --target x86_64-pc-windows-msvc --tests` 与 `cargo +nightly clippy -p itun_win --target x86_64-pc-windows-msvc --tests -- -D warnings` 零警告通过。
2. 在远程 Windows 主机 `winyx` 上通过 `rs.test` 或 SSH 运行 `itun_win` 测试（含无特权结构校验及管理员可用时的真 Wintun 测试）。
3. `./sh/clippy.sh -p itun_win` 与 `./test.sh -p itun_win` 通过。

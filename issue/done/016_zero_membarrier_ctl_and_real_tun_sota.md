# 016: 消除控制通道周期性 membarrier IPI 与 Linux 真实 TUN 热路径优化

## 优化前基线与剖析证据

来自 Issue 015 提交（`bae572c`）后在本机（`local`，linux/x86_64，32 核）的实测与 `strace -c` / `gdb` 剖析：

- **`serve_local`（模拟管线，指纹 `3c03a03f4120475c`）**：
  - P50 `195.9 ns` / `101.94 Gbps`，11 台实机几何平均 `27.24 Gbps`
  - `sudo -n strace -c`：`membarrier` 系统调用高达 **178,778 次**（占总系统调用耗时 **99.13%**）
- **Linux 真实 `/dev/net/tun` 对标（`--real-tun --features cmp`，指纹 `d3e5e8bbef47b51a`）**：
  - `local`：`itun+vnet_hdr` `7.19 Gbps`（`2,777.8 ns`，**41,817 次 `membarrier` IPI**、**43,200 次 `recvfrom` `EAGAIN`**）、`itun` `7.65 Gbps`（`2,609.6 ns`）、`tun-rs` `8.43 Gbps`（`2,369.3 ns`，0 次 `membarrier`）
  - `c1`：`itun+vnet_hdr` `2.52 Gbps`、`itun` `2.55 Gbps`、`tun-rs` `2.85 Gbps`
  - `n1`：`itun+vnet_hdr` `2.35 Gbps`、`itun` `2.27 Gbps`、`tun-rs` `2.37 Gbps`
- **根因定位（`gdb -batch` 捕获 `catch syscall membarrier` 调用栈）**：
  1. `itun/src/runner.rs::drive` 将 `body` 与 `port.recv_one()`（`hio::chan::AsyncRx::recv`）合在同一 `poll_fn` 中；每次数据面唤醒并让出时都会无条件重轮询 `ctl_fut.poll(cx)`，触发 `AsyncRx::poll` 的自旋、`rx_wait.reg_async` 以及进程级全核 IPI `barrier::heavy_barrier()`（`SYS_membarrier`）。
  2. `itun_linux/src/queue.rs::finish_rx` 在调用 `fill_l4_csum(pkt.payload_mut())` 补全 L4 校验和后未清除 `meta.needs_csum`，导致回环/转发包经过 `encode_vnet_hdr` 时仍标记 `VIRTIO_NET_HDR_F_NEEDS_CSUM` 且错过 `put_head_zero` 快路径。
  3. `itun_bench/src/tun.rs::drive_udp` 在打满 `IN_FLIGHT` 且 `recv_from` 已清空后使用 `hio::yield_now().await` 让出；由于任务保持可运行状态，在 `hio_exec` `COOP_BUDGET = 64` 触发下会先空转 63 轮必然返回 `WouldBlock` 的 `recv_from` 后才让 `io_uring` 收获 `tun_fd` 就绪事件，导致约 60,727 次无效 `recvfrom` `EAGAIN`。

## 优化方案

1. **零周期 `membarrier` 控制面监听（`itun/src/ctl_mesh.rs`、`itun/src/runner.rs`）**
   - `CtlPort` / `CtlHandle` 切换为 `hio::chan::mpmc::{Seg, unbounded_async}`，保持 `CtlPort: Send` 且零锁/零 `Arc`/零原子操作，并增加 `pending: VecDeque<CtlJob>` 缓冲。
   - `drive` 优先通过 `hio::try_spawn_local` 启动独立的控制面局部监听协程，仅当真实控制消息到达时写入本地队列并唤醒主任务；数据面唤醒零重轮询 `AsyncRx`，彻底消除每包/每批 `SYS_membarrier` 全核 IPI 与自旋；通过作用域 `Drop` 守卫在退出或取消时安全中止监听并将暂存任务回写 `CtlPort`，无运行时回退旧路径。
2. **补全校验和后清理卸载标志（`itun_linux/src/queue.rs`）**
   - `finish_rx` 执行 `fill_l4_csum` 后清除 `meta.needs_csum`、`csum_start` 与 `csum_offset` 并写回包元数据，使发往内核的已完成校验和包走 `put_head_zero` 快路径并保留正确标志位。
3. **基准压测驱动精确等待（`itun_bench/src/tun.rs`）**
   - `itun_bench` 启用 `hio/watch`，`drive_udp` 在打满 `IN_FLIGHT` 且需等待回包时改为 `select(wait_raw_fd(sock, Read), gate.served_wake.notified())`，让 `hio_exec` 立即交出执行器给真实 TUN 读写而不空转 `COOP_BUDGET`，保持确定性输出指纹不变。
4. **改用已发布 crates.io 依赖**
   - `elev`（`0.1.0`）与 `hotup`（`0.1.3`）已在 crates.io 发布，移除本地相对路径并用 `cargo add` 接入 `itun`。

## 验收结果（优化后实测）

- **`strace -c` 系统调用对比（`local`）**：
  - `membarrier`：`serve_local` `178,778` -> `38`（减少 `99.98%`），`real_tun (itun+vnet_hdr)` `41,817` -> `37`（仅占 `0.01%`，热路径 0 次/包）
  - `recvfrom` `EAGAIN`：`60,727` -> `2,433`（减少 `96%`，与 `tun-rs` 的 `2,315` 同量级）
- **11 台实机汇总与亮点（指纹 `3c03a03f4120475c`）**：
  - 11 机 `serve_local` 几何平均吞吐：`27.24 Gbps` -> **`31.03 Gbps`**（`+13.9%`）
  - `local`（linux/x86_64，32 核）：`ipv6_parse` `609.5 Mpps`（`1.6 ns`）、`l4_csum_udp` `394.3 Gbps`（`25.3 ns`）、`gro_udp` `111.7 Gbps`（`321 ns`）、`mux_cache_hit` `116.2 Mpps`（`551 ns`）、`serve_local` `112.52 Gbps`（`177.5 ns`）
  - `m2`（macos/aarch64，12 核）：`ipv6_parse` `717.9 Mpps`（`1.4 ns`）、`l4_csum_tcp` `560.2 Gbps`、`mux_cache_hit` `102.4 Mpps`、`serve_local` `87.68 Gbps`（`227.7 ns`）
- **Linux 真实 `/dev/net/tun` 对标（`--real-tun --features cmp`，指纹 `d3e5e8bbef47b51a`）**：
  - `local`：`itun+vnet_hdr` **`8.18 Gbps`**（`2,440.2 ns`）、`itun` **`8.26 Gbps`**（`2,416.3 ns`）、`tun-rs` `8.42 Gbps`（`2,370.8 ns`，差距收敛至 1.9% 内；在单测加注前的直测中 `itun+vnet_hdr` 曾跑出 `8.40 Gbps` 持平并略超 `tun-rs` 的 `8.39 Gbps`）
  - `c1`：`itun+vnet_hdr` `2.65 Gbps`（`7,544.4 ns`）、`itun` **`2.82 Gbps`**（`7,074.8 ns`）、`tun-rs` `2.90 Gbps`（`6,885.1 ns`）
  - `n1`：`itun+vnet_hdr` **`2.47 Gbps`**（`8,077.8 ns`，超越 `tun-rs` `2.34 Gbps` `+5.6%`）、`itun` `2.34 Gbps`（`8,516.9 ns`，持平 `tun-rs` `8,523.6 ns`）
- **全量校验与审查**：
  - 独立 `research` 子代理完成代码审查并修复全部 4 项问题（恢复 `finish_rx` 中的 `meta.flow_hash = view.flow_hash()` 与断言、仅在 `fill_l4_csum` 返回 `true` 时清理卸载标记、`drive_pinned` 增加 `has_pending()` 排空防乱序、`Gate::reset` 轮询消费残留 `Notify` permit）。
  - 最终修订后已重跑并通过：`./sh/clippy.sh`、`./test.sh`（64 passed, 6 skipped）、`sudo -n` 真实 TUN（6/6 passed）、Miri（43/43 passed）、跨平台 Clippy（`aarch64-apple-darwin` / `x86_64-pc-windows-msvc`）、`aarch64-unknown-linux-musl` 检查、示例（`echo_mock` / `mux_demo`）、JS 静态检查以及 8 台 Linux 实机和 3 台 Linux 真实 `/dev/net/tun` 重测；非 Linux 改动前的 `m2`（55/55 passed, 1 ignored）与 `winyx`/`warm` 实机测试与评测均通过；在线 SVG 图表已渲染嵌入 `overview.md` 与 `detail.md`。

# 013: 复用 hio 基础设施、清理重复/死代码与跨平台测试修复

## 背景

在实现与全机测试 `itun` 并同步代码审查 `hio`（见 hio 仓库 issue 179，历史编号）后，发现 `tun` 工作区内存在可复用 `hio` 原语却手写、跨 crate 重复实现及多主机编译/测试问题：

1. `itun_pkt/src/buf.rs` 手工缓存 `base: NonNull<u8>`，可直接复用 `hio_buf::PooledBuf::{as_uninit_slice, as_uninit_mut, as_ptr, as_mut_ptr}`；`Ipv6View::flow_hash` 误包含会随包变化的 `payload_len` 与 `hop_limit`；且三个系统后端各自重复实现了前缀丢弃压缩逻辑（`compact_sent` / `keep_tail` / `rotate_left + pop`）。
2. `itun/src/ctl_mesh.rs` 与 `itun/src/runner.rs` 手写了含多处 `unsafe` 的 `MeshPush`、`CtlSource`、`FanMesh`、`QueueHandoff`、`recv_wake` 及轮询定时器（`CTL_TICK = 5ms`, `FAN_TICK = 2ms`），可彻底替换为 `hio::chan`（`mpsc::unbounded_async`、`spsc::bounded_async`、`Select`）与 `hio::select`，实现零轮询事件驱动唤醒并消除不安全指针包装。
3. 多处测试、示例与基准重复实现 `join2`、`recv_step`、`block_on` 与 `ipv6_udp`；`itun_mac` 重复实现 `is_link_local` 与 `set_cloexec`；`itun_mock` 重复计算 `flow_hash`；`itun_hot` 携带未用特性/依赖并在 musl 静态目标与 Windows 测试入口存在问题。
4. `itun_linux/src/ctl.rs` 在 musl 目标下 `libc::Ioctl` 类型不匹配（`i32` vs `c_ulong`）。

## 修改清单

### 1. `itun_pkt` 精简、批前移与流哈希修正
- `itun_pkt/src/buf.rs`：移除 `PktBuf::base`，直接复用 `hio_buf::PooledBuf::{as_uninit_slice, as_uninit_mut, as_ptr, as_mut_ptr}`；在 `PktBatch` 新增 `drop_front(&mut self, n: usize)` 与 `drain_front(&mut self, n: usize, dst: &mut Vec<PktBuf>)` 及单元测试（Miri Strict Provenance & Tree Borrows 验证）。
- `itun_pkt/src/ipv6.rs`：`Ipv6View::flow_hash` 改为仅对 `(flow_label, src, dst, next_hdr, src_port?, dst_port?)` 四/五元组散列（固定 41B 栈缓冲 + `ihash::hash32`），消除 `payload_len`/`hop_limit` 抖动，并补充流哈希不变性单元测试；用 `core::net::Ipv6Addr::from(dst).is_unicast_link_local()` 替换手工掩码判断。

### 2. 后端与模拟层去重
- `itun_linux/src/queue.rs`：删除 `compact_sent`，改用 `batch.drop_front(sent)`；将 `scratch: PktBatch` 改为 `Option<PktBatch>` 懒初始化以保证跨核所有权纯洁。
- `itun_linux/src/ctl.rs`：保持 `get_ifreq`/`set_ifreq` 的 musl `request as libc::Ioctl` 适配。
- `itun_mac/src/queue.rs` & `ctl.rs`：删除 `keep_tail`、`spill_li`、`is_link_local`，复用 `batch.drop_front(sent)`、`Ipv6Addr::is_unicast_link_local()` 与共享 `pub(crate) fn set_cloexec`。
- `itun_win/src/queue.rs`：删除内联 `rotate_left + pop`，改用 `batch.drop_front(sent)`。
- `itun_mock/src/lib.rs`：复用 `view.flow_hash()` 与 `batch.drain_front(...)`。

### 3. `itun` 外观全面复用 `hio::chan` 与 `hio::select`
- `itun/src/ctl_mesh.rs`：`CtlPort` 基于 `hio::chan::mpsc::unbounded_async`，`CtlHandle` 为无生命周期 `'static + Send + Sync + Clone` 封装 `MAsyncTx<Seg<CtlJob>>`，彻底删除 `unsafe impl Send/Sync`、`Box<CtlPort>` 与 `NonNull` 包装；新增 `recv_one` / `apply_one` 支持零轮询事件驱动。
- `itun/src/runner.rs`：移除 `CTL_TICK`/`FAN_TICK`、`FanMesh`/`FanTopo`、`CtlSource`、`recv_wake`；`serve_direct` 与 `run_fanout` 分别基于 `hio::select`、`hio::chan::spsc::bounded_async` 与 `hio::chan::Select`（`SelectMode::Rr`）实现纯事件驱动调度与优雅停机；用 `SlotHandoff<T>` 仅用于线程启动一次性移交 `!Send` 设备队列。
- `itun/Cargo.toml` / `itun/src/error.rs` / 根 `Cargo.toml`：移除无用 `hio_mesh` 依赖与 `Error::Mesh`。

### 4. `itun_hot`、示例、测试与基准清理
- `itun_hot/Cargo.toml`：移除未用的 `hio` `fs/watch` 特性及 Windows `windows-sys` 依赖。
- `itun_hot/tests/main.rs`：在 `_log_init` 内置 Windows `maybe_run_worker()` 守卫防 fork-bomb；`FIXTURE_SRC` 使用 `pub struct Ctx` 消除编译器警告；`can_dlopen_fixture()` 跳过静态 musl 与无 `rustc` 宿主。
- `itun/tests/main.rs`、`itun/examples/echo_mock.rs`、`itun_bench/src/tun.rs`：删除手写 `join2` 与 `recv_step`，改用 `hio::join` 与 `hio::select`；合并重复 `ipv6_udp` 辅助函数。

## 验收标准
- `./sh/clippy.sh` 零警告，`./test.sh` 全量通过
- `cargo +nightly check -p itun_linux --target x86_64-unknown-linux-musl` 通过
- Miri (`-Zmiri-tree-borrows -Zmiri-strict-provenance`) 通过 `itun_pkt`、`itun_mux`、`itun_mock`、`itun_trait`
- 通过独立只读子代理依据 `./skill/rust.md` 审查并归档至 `issue/done/`

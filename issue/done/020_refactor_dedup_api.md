# 020：模块梳理、去重、接口收敛与竞品复评

## 背景

`itun` 已从 `qio` 迁移到 `hio`，但多轮迭代后出现以下问题：

- 若干单文件过大，读改成本高：`itun/src/runner.rs` 1930 行、`itun_bench/src/tun.rs` 1147 行、`itun_linux/src/queue.rs` 1086 行、`itun_mac/src/ctl.rs` 969 行、`itun_mac/src/queue.rs` 946 行。
- 同一逻辑存在多套写法： facade 的直连/扇出/绑核路径、后端队列的收发骨架、控制面的快照与对账、基准的 mock/real 驱动。
- 部分仅测试使用的 `pub` 项直接暴露在库接口上；部分测试替身写在 `src` 内。
- 需要重新与 `tun-rs` 在同一台主机上复评性能，并确认迁移 `hio` 后热路径没有回退。

本次不做向下兼容，允许收敛/删除冗余接口；优先复用 `hio` 与 `itun` 低层已有能力。

## 当前调用拓扑

```text
itun_bench
  └─ itun
       ├─ itun_linux / itun_mac / itun_win   （按 target 静态择一）
       ├─ itun_mux
       ├─ itun_mock（feature）
       ├─ itun_pkt
       ├─ itun_trait
       └─ hio（Runtime / chan / sync / watch）

itun_linux / itun_mac / itun_win
  └─ itun_pkt + itun_trait + hio

itun_mux
  └─ itun_pkt + itun_trait

itun_mock
  └─ itun_pkt + itun_trait + hio(sync)

itun_pkt
  └─ hio_buf

itun_trait
  └─ 无内部依赖
```

依赖方向固定为「契约 ← 包处理 ← 设备/复用 ← facade」，不允许反向依赖。

## 模块拆分目标

| 文件 | 现状 | 目标 |
|---|---:|---|
| `itun/src/runner.rs` | 1930 | `runner/{mod,direct,fan,pinned,ctl,test}.rs` |
| `itun_bench/src/tun.rs` | 1147 | `tun/{mod,mock,real,udp}.rs` |
| `itun_linux/src/queue.rs` | 1086 | `queue/{mod,rx,tx,virtio}.rs` |
| `itun_linux/src/netlink.rs` | 814 | `netlink/{mod,msg,addr,route}.rs` |
| `itun_mac/src/ctl.rs` | 969 | `ctl/{mod,addr,route}.rs` |
| `itun_mac/src/queue.rs` | 946 | `queue/{mod,rx,msg,probe}.rs` |
| `itun_win/src/ctl.rs` | 619 | `ctl/{mod,addr,route}.rs` |
| `itun_win/src/wintun.rs` | 417 | `wintun/{mod,load,session}.rs` |
| `itun_mux/src/claim.rs` | 781 | `claim/{mod,delta,table}.rs` |
| `itun_pkt/src/gro.rs` | 714 | `gro/{mod,tcp,udp}.rs` |

拆分只移动代码，不改变热路径行为；每个新模块保持单一职责，注释用英文。

## 去重与删除清单（审查时逐项确认）

1. `itun/src/runner.rs`
   - `run_pinned` / `run_pinned_with_stop`、`serve_direct` / `serve_fan_owner` / `serve_fan_worker`、`drive` / `drive_pinned`：抽出共用启动、停止、控制面、每轮调度骨架。
   - `IdleCtl`、`IdleQueue`、`BusyQueue`、`CountingEgress`、`SlowEgress` 等测试替身移出 `src`，只保留 `#[cfg(test)]` 或 `tests/`。
   - 检查 `FanPkt`、`SlotHandoff`、`StopBus`、`Shutdown` 是否有单套实现可以合并。
2. 后端队列（linux / mac / win）
   - 收发骨架（空队列挂起、背压重试、stop 轮询、批前移）抽成各 crate 内共享辅助或 `itun_trait` 提供的默认组合。
   - `wait_readable` / `wait_raw_fd` 的“探测执行器 → 无执行器返回 NotSupported”模式统一。
   - Linux 的 `virtio_gso_type`、`virtio_scratch`、`gso_seg_cnt`、`gso_hdr_len` 与 `itun_pkt::gso` / `wire` 的职责边界重新划线，避免重复的 GSO 头解析。
3. 控制面
   - `add_addr` / `del_addr` / `add_route` / `del_route` 的快照、回滚、错误映射（`EADDRNOTAVAIL` / `ESRCH` / Win32 gone）可抽公共快照结构。
   - `norm_route`、`sync_addr_li`、`sync_route_li` 已是 `TunCtl` 默认实现，禁止后端再写一套完全相同的逻辑。
4. `itun_bench`
   - `SockWait` 的 unix/windows 两套实现、`tune_sock_buf` 两套实现、`MockCase` / `RealItunCase` / `RealTunRsCase` 的驱动循环抽公共壳。
   - 报告字段/指纹逻辑只保留一份。
5. `itun_pkt`
   - `csum` / `gso` / `wire` / `ipv6` 中重复的 IPv6 头、L4 偏移、校验和字段计算合并。
6. `itun_mux`
   - `MuxClaim::normalize`、`MuxDelta`、`ClaimTable` 的排序/去重/差量逻辑合并；`sorted_diff` 与 `sync_diff` 是否重复。

## 接口收敛

- 每个 crate 只导出上层真正使用的类型；仅测试使用的导出统一放到 `test-util` feature（`itun_mac` 当前缺少该 feature）。
- `itun_pkt` 的底层 `csum` / `gso` 函数按使用方收敛；未使用的 `pub` 直接删除或降为 `pub(crate)`。
- `itun_mux` 的 `FlowCache` / `FlowKey` / 常量仅保留 bench 与 facade 使用的部分。
- `itun` facade 不二次导出无用的内部模块；保留 `mock` / `mux` / `hot` / `elev` 的 feature 门面。
- 为各 crate 增加 `#![warn(unreachable_pub)]` 或在 CI 中检查。

## 任务拆分与验收

每个任务在独立 worktree 中完成，先跑本 crate 的 clippy 与测试，再提交。

| 任务 | 范围 | 验收 |
|---|---|---|
| A | `itun_trait` + `itun_pkt` | `cargo clippy -D warnings`、`nextest`、Miri（pkt/mock 相关） |
| B | `itun_mux` | clippy、单测、bench 中 mux 用例 parity 不变 |
| C | `itun_linux` | Linux 目标 check/clippy，单测（可运行部分） |
| D | `itun_mac` | macOS 目标 check/clippy，单测 + `sudo` 真机用例 |
| E | `itun_win` | Windows 目标 check/clippy，交叉测试；真机交给远程主机 |
| F | `itun` facade | 三目标 clippy、nextest 全绿、真机 `serve_local` / `run_pinned` |
| G | `itun_bench` | bench 编译、报告 parity 稳定、本机复评 |
| H | 文档与 manifest | 每个 crate `readme = "README.md"`；中文 README 按 `skill/doc.md`；不生成翻译 |

## 性能复评

- 重构前后使用同一台主机、同一 profile 采集 `--json all` 与 `tun --real-tun --json`，保存原始 JSON。
- 对比 `serve_local`、`ipv6_parse`、`l4_csum_udp`、`gro_udp`、`gso_udp`、`mux_cache_hit`、`real_tun` 与 `tun-rs`。
- parity 若变化必须解释；纯重构不允许改变输出指纹。
- 结果写入 `itun/i18n/zh/bench/` 并更新 `itun/i18n/zh/README.md` 的性能概述。

## 完成情况

任务 A–H 均已合并到 `main`。

### 模块拆分

- `itun`：`runner/{mod,direct,fan,pinned,ctl,test}.rs`，并新增 `stop` 模块。
- `itun_bench`：`tun/{mod,mock,real,sock,udp}.rs`。
- `itun_linux`：`queue/{mod,rx,tx,virtio}.rs`、`netlink/`。
- `itun_mac`：`ctl/`、`queue/`；`test-util` 特性承载仅供测试的报文辅助。
- `itun_win`：`ctl/{mod,addr,route}.rs`、`wintun/{mod,load,session}.rs`。
- `itun_mux`：`claim/`、`router/`。
- `itun_pkt`：`gro/`、`buf/`。

### 去重与接口收敛

- 直连、扇出与绑核共用一套启动、停止、控制面与每轮调度骨架。
- 后端快照、错误映射、`is_gone`、表遍历与 sockaddr/LUID 转换集中实现。
- 基准的 mock/real/tun-rs 驱动共用 `EchoCase` 与 `Backend`，unix/Windows 的 socket 等待与缓冲调优各保留一套。
- 测试替身移出库源码；仅测试使用的报文构造器收进 `test-util`。
- 新增 `itun::stop::ctrl_c`，并把停机 future 的 `Send` 约束放宽为“在运行核上创建并轮询”。
- `itun_bench` 保持 CLI、JSON schema、场景名、实现名与 parity 规则不变。

### 验证

- `./test.sh`：123 passed，7 skipped。
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`：macOS 通过。
- 同一命令加 `--target x86_64-unknown-linux-gnu` 与 `--target x86_64-pc-windows-msvc`：通过。
- `cargo fmt --all --check`、`cargo doc --workspace --all-features --no-deps`、`git diff --check`：通过。
- 三个新增示例 `pkt_pool`、`claim_router`、`pair_echo` 与 `ctrl_c` 均实际运行通过。

### 性能复评

回环报告 parity `3c03a03f4120475c` 与基线一致；本机关键 P50（重构前 → 重构后）：

| 场景 | 重构前 | 重构后 |
| --- | ---: | ---: |
| `ipv6_parse` | 1.306 ns | 1.3 ns |
| `l4_csum_tcp` | 19.479 ns | 19.0 ns |
| `l4_csum_udp` | 19.454 ns | 19.6 ns |
| `gro_tcp` | 500 ns | 500 ns |
| `gro_udp` | 458 ns | 458 ns |
| `gso_tcp` | 411.122 ns | 410.4 ns |
| `gso_udp` | 393.498 ns | 396.3 ns |
| `mux_cache_hit` | 667 ns | 667 ns |
| `mux_lpm_miss` | 1166 ns | 1166 ns |
| `serve_local` | 134.543 ns | 129 ns |

多主机几何平均回环吞吐 `47.93 Gbps`；本机真机中位 `itun` 10060.7 ns / 1.98 Gbps，`tun-rs` 15285.5 ns / 1.31 Gbps。图表与明细已写入 `itun/i18n/zh/bench/`。

### 文档与 hio

- 9 个 crate 的中文 README 按 `skill/doc.md` 重写；`README.mdt` 徽章与语言导航未改，未生成翻译。
- `itun` 增加“与 hio 的关系”“优雅停机”章节；`hio_ctrl_c::CtrlC` 作为渲染循环闩锁写入文档。
- 不需要修改 `/Users/z/rs/io/hio`；直接复用 `hio::signal`、`hio::watch` 与 `hio_buf`，只在 `itun` 打开 `signal` 特性。

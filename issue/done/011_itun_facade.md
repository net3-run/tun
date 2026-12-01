# 011 实现 `itun` 静态门面、CPU 绑核多核编排与跨核控制句柄

目标包: `itun`
目标文件: `itun/src/{lib.rs, error.rs, plat.rs, ctl_mesh.rs, runner.rs}`, `itun/tests/main.rs`
前置依赖: `002`, `004`, `006`, `007`, `008`, `009`, `010`, `005`

## 一、背景与动机

参照 `../../io/hio/hio` 的静态门面模式，`itun` 对外提供无 `dyn` 的跨平台静态接口，同时面向 `itun_trait::Vnet<PktBatch, CtlHandle>` 提供完整的设备生命周期驱动（`spec` 协商、`on_attach`、`on_tun_rx`/`poll_tun_tx`、`on_detach`），并将 `CtlHandle`（`Clone`）暴露给下游异步任务，以便随时动态增删虚拟 IPv6 地址、路由或调整 MTU。

## 二、核心设计与规范要求

1. `plat.rs`：
   - 按 `#[cfg(target_os = "linux")]` / `macos` / `windows` 定义静态别名 `PlatCtl`、`PlatQueue` 与 `open_plat(cfg: &TunCfg) -> Result<(PlatCtl, Vec<PlatQueue>)>`。
   - 按 feature 导出 `mock`（`MockTunPair`）、`mux`（`itun_mux`）、`hot`（`itun_hot` + `itun_abi`）。
2. `ctl_mesh.rs`（无锁跨核动态控制句柄）：
   - `CtlHandle`：底层基于 `hio_mesh::MpscPush<CtlMsg>` + `hio_chan` 一次性响应通知，实现 `itun_trait::CtlSink`（且支持单核本地直连模式与多核 mesh 模式），`Clone` 后可由任意任务在任意时刻动态提交 `CtlCmd`。
   - `CtlServer`：运行在 0 号核，顺序消费 `CtlMsg` 并调用 `TunCtl::apply_cmd`。
3. `runner.rs`（多核绑核运行器与 `Vnet` 驱动循环）：
   - `serve_local<Q, C, V>(queue: Q, ctl: C, pool: PktPool, vnet: V, stop: ...)`：根据 `vnet.spec()` 配置包池 headroom/tailroom，先调用 `vnet.on_attach(&ctl).await`，再并发驱动 `recv_batch -> vnet.on_tun_rx` 与 `vnet.poll_tun_tx -> send_batch`，退出前调用 `vnet.on_detach(&ctl).await`。
   - `run_pinned<F, V>(cfg: TunCfg, place: hio::topo::Placement, mk_vnet: F)`：基于 `hio::run_each` 绑核：
     - Linux 多队列模式下每核独占 1 个 `LinuxTunQueue` fd。
     - macOS / Windows 或单队列多核模式下由 0 号核直驱原生队列，按 `PktMeta::flow_hash` 经 `hio_mesh` 无锁 SPSC 矩阵扇出到各工作核。
4. 严格遵循 `./skill/rust.md` 与极简 `pub` 导出原则。

## 三、相对参考路径

- `./skill/rust.md`
- `../../io/hio/hio/src/lib.rs`
- `../../io/hio/hio/src/rt/mod.rs`
- `../../io/hio/mesh/src/lib.rs`

## 四、验收标准与执行命令

1. `itun/tests/main.rs` 验证：
   - 基于 `itun_mock` 跑通 `serve_local` + 自定义异步 `Vnet` + `CtlHandle` 运行时动态增删多个虚拟 IPv6 与路由、头尾零拷贝加解封装。
   - 基于 `itun_mux` 验证多 `Vnet` 共用单网卡的隔离与分流。
   - 在 `--no-default-features`、`--features mux`、`--features hot`、`--features full` 下分别编译测试通过。
   - 在 Linux 下使用 `sudo -n -E` 执行真网卡集成测试通过。
2. `./sh/clippy.sh -p itun` 零警告通过。
3. `cargo nextest run -p itun --all-features` 全部通过。

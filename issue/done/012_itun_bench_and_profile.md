# 012 构建 `itun_bench` 基准测试套件、Profile 热点分析与竞品对标优化

目标包: `itun_bench`
目标文件: `itun_bench/Cargo.toml`, `itun_bench/benches/{pkt_bench.rs, tun_bench.rs}`, `itun_bench/src/{lib.rs, base.rs}`, `action.js`
前置依赖: `011`

## 一、背景与动机

遵循 `./skill/bench.md` 与 `./skill/loop.md` 第 3 步，通过真实数据与真实网卡（Linux 多队列 + `IFF_VNET_HDR` GRO/GSO）横向对比 `itun` 与 `../tun-rs`（可选开关对照），采集吞吐（Gbps / Mpps）、单批 P50/P99 延迟、系统调用次数与 RSS 内存占用，结合 `perf` 与汇编剖析消除热点瓶颈并完成奥卡姆剃刀瘦身。

## 二、核心设计与规范要求

1. 微基准（`pkt_bench`）：
   - IPv6 头部解析与过滤吞吐（Mpps）。
   - TCPv6 / UDPv6 校验和与 `GroTable` 聚合 + `gso_split` 切分吞吐（Gbps）。
   - `itun_mux` LPM 查表与 `FlowCache` 命中延迟（ns/pkt）。
2. 全链路端到端基准（`tun_bench`）：
   - 无特权通道/Mock 模式：衡量 `hio` + `itun` + `Overlay` 流水线在单核与多核绑核下的纯框架开销。
   - 真实 TUN 网卡模式（对比 `itun` 含 `IFF_VNET_HDR` + 多队列 vs `itun` 无 offload vs `tun-rs`）：输出结构化结果、确定性 `parity` 指纹、吞吐、延迟与内存统计。
3. Profile 剖析与优化闭环：
   - 在本机使用 `cargo bench`（带符号表）+ `perf stat` / `perf record` / `objdump` 检查热点函数内联与边界检查消除效果，若发现热点瓶颈回溯修订对应 crate。
4. 按 `./skill/bench.md` 配置工作区/基准 `action.js` 与 `bench/bench.js` 采集结构，确保 `rs.bench` 规范兼容。

## 三、相对参考路径

- `./skill/bench.md`
- `./skill/loop.md`
- `./skill/rust.md`
- `../../io/hio/bench/src/base.rs`
- `../../io/hio/action.js`
- `../tun-rs/benches/io_hot_paths.rs`

## 四、验收标准与执行命令

1. `./sh/clippy.sh -p itun_bench` 零警告通过。
2. `cargo bench -p itun_bench --bench pkt_bench` 与 `sudo -n -E` 真实 TUN 基准运行成功，输出真实对比数据与热点分析报告。
3. 所有工作区测试 `./test.sh` 与 `./sh/clippy.sh` 全部通过。

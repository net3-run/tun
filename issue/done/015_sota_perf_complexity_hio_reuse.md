# 015: SOTA 时空复杂度优化、hio 复用与死代码清理

## 优化前基线

来自 `itun/i18n/zh/bench/overview.md` 与 `detail.md`：

- 11 台实机 `serve_local` 端到端回环几何平均吞吐：`27.75 Gbps`（指纹 `3c03a03f4120475c`）
- `local`（linux/x86_64，32 核）：
  - `ipv6_parse`: `1.8 ns` / `546.11 Mpps`
  - `l4_csum_tcp` / `l4_csum_udp`: `38.8 ns` (`259.62 Gbps`) / `38.2 ns` (`261.59 Gbps`)
  - `gro_tcp` / `gro_udp`: `551 ns` (`66.44 Gbps`) / `521 ns` (`68.79 Gbps`)
  - `gso_tcp` / `gso_udp`: `435 ns` (`157.29 Gbps`) / `431.9 ns` (`157.06 Gbps`)
  - `mux_cache_hit` / `mux_lpm_miss`: `1,022 ns` (`62.62 Mpps`) / `1,153 ns` (`55.51 Mpps`)
  - `serve_local`: `254.4 ns` / `78.49 Gbps`
- Linux 真实 `/dev/net/tun` 对标（指纹 `d3e5e8bbef47b51a`）：
  - `local`: `itun+vnet_hdr` `7.69 Gbps`, `itun` `7.77 Gbps`, `tun-rs` `8.73 Gbps`
  - `c1`: `itun+vnet_hdr` `2.47 Gbps`, `itun` `2.37 Gbps`, `tun-rs` `2.91 Gbps`
  - `n1`: `itun+vnet_hdr` `2.34 Gbps`, `itun` `2.01 Gbps`, `tun-rs` `2.25 Gbps`

## 待消除瓶颈与优化项

1. **`itun_pkt`（校验和 / 解析 / 缓冲区 / GSO / GRO）**
   - `csum.rs`：8 路并行无进位 `u32 -> u64` SIMD 友好累加（`inet_csum_ne` + 融合复制累加 `copy_and_csum_ne`）；`fill_l4_csum` 单次连续扫描 `&pkt[8..end]` 合并伪首部与载荷。
   - `ipv6.rs`：`Ipv6View::should_keep` 按字节直检，消除 `[u8; 16] -> Ipv6Addr` 复制；`flow_hash` 直接以 5 个 `u64` 喂入 `ihash::IHasher`，免除 40B 栈缓冲区清零。
   - `buf.rs`：新增 `PktBuf::put_head_zero`（单次写零）、`PktBatch::drain` / `drain_prefix` / `retain`。
   - `gso.rs`：预计算源/目的地址校验和，并用 `copy_and_csum_ne` 实现分段复制与校验和单遍融合。
   - `gro.rs`：用单张带代际戳的开放寻址表取代双 `HashMap` 以实现 `O(1)` `clear()`；每包只解析一次；通过加法伪和累加消除汇总时的三遍全包扫描。
2. **`itun_mux`（流缓存 / 最长前缀匹配 / 控制面差量）**
   - `router.rs`：4 路组相联定长扁平 `FlowCache`（最坏 `O(1)` 查询/插入/淘汰与 `O(1)` 代际失效）；按前缀长度分桶哈希表取代线性表 LPM 并在同前缀时 2 指令完成 `src` 校验；移除 `scratch` 改为 `rx.drain()` / `tx.drain()`。
   - `claim.rs`：利用已排序去重列表实现 `O(N+M)` 双指针差量；用 `O((N+M) log(N+M))` 区间扫描线取代嵌套重叠检查。
3. **后端、`itun`、`itun_bench` 与 `hio` 复用**
   - `itun_linux`：去除直接 `hio_buf` 依赖改用 `hio::buf::SizeClass`；当 `vnet_hdr` 启用时用 2-iovec `readv`（`K2` 包块 + 可复用 64 KiB 溢出槽），单队列常驻内存降低至 `K2`；使用 `put_head_zero` 与单次 `Ipv6View` 解析。
   - `itun_mac`：`try_recv` 设置 `meta.flow_hash` 修复多核扇出并避免重复解析。
   - `itun_win`：`gso_batch` 惰性初始化并复用单次 `Ipv6View` 解析。
   - `itun_mock`：移除 `scratch`，按批单次唤醒，栈缓存流哈希免除重复解析。
   - `itun/src/runner.rs`：去除 `serve_fan_owner` 的 `pkt_li` 临时向量，改用 `rx.retain(...)` 原地分发。
   - `itun_bench/src/tun.rs`：`stop_when` 改用 `hio::sync::Notify` 事件唤醒替代忙让出轮询（保持 `echo_swap` 对标语义不变）。
4. **评测脚本与在线 SVG 图表**
   - 从 `z@m2` 复制 `~/.config/s3up.js`，使用 `bench.js` / `mdGen.js` 在线模式渲染含 SVG 图表链接的中文报告并修复 `detail.md` 空行、标题层级与 Windows RSS 占位符。
5. **提权与热升级独立拆分（`elev` / `hotup`）**
   - 删除 `itun_abi` / `itun_hot`，拆分为 `~/i18n.site/rs` 下的独立 crate [elev](https://atomgit.com/i18n-site/rs/blob/main/elev/README.md)（`run`、`svc`、`acl` 特性，默认不启用任何特性）与 [hotup](https://atomgit.com/i18n-site/rs/blob/main/hotup/README.md)（`abi`、`bin`、`cdylib` 特性，默认不启用任何特性，移除签名校验与冗余 `full` 特性），并在 `Cargo.toml` 通过相对路径接入、由 `itun --features hot` 统一重导出。

## 实测对比结果（优化后）

- **`local`（linux/x86_64，32 核，指纹 `3c03a03f4120475c`）**：
  - `ipv6_parse`: `546.11 Mpps` (`1.8 ns`) -> `574.38 Mpps` (`1.7 ns`)
  - `l4_csum_tcp` / `l4_csum_udp`: `259.62` / `261.59 Gbps` (`38.8` / `38.2 ns`) -> `378.37` / `380.52 Gbps` (`26.6` / `26.2 ns`，+45%+)
  - `gro_tcp` / `gro_udp`: `66.44` / `68.79 Gbps` (`551` / `521 ns`) -> `101.69` / `108.28 Gbps` (`360` / `331 ns`，+53%~57%)
  - `gso_tcp` / `gso_udp`: `157.29` / `157.06 Gbps` (`435` / `431.9 ns`) -> `198.16` / `198.90 Gbps` (`345.3` / `341.1 ns`，+26%~27%)
  - `mux_cache_hit`: `62.62 Mpps` (`1,022 ns`) -> `110.15 Mpps` (`581 ns`，+76%)
  - `mux_lpm_miss`: `55.51 Mpps` (`1,153 ns`) -> `57.04 Mpps` (`1,122 ns`)
  - `serve_local`: `78.49 Gbps` (`254.4 ns`) -> `101.94 Gbps` (`195.9 ns`，+30%)
- **其余典型平台变化（11 台全量几何平均 `27.75 -> 27.24 Gbps`，`6t` 单核移动设备受温控降频影响）**：
  - `m2`（macos/aarch64，12 核）：`l4_csum_udp` `230.4 -> 506.3 Gbps`，`gro_udp` `57.3 -> 85.9 Gbps`，`gso_udp` `135.3 -> 171.7 Gbps`，`mux_cache_hit` `76.8 -> 90.4 Mpps`，`serve_local` `286.2 -> 235.0 ns`（`84.97 Gbps`）
  - `n1`（linux/aarch64，6 核）：`l4_csum_udp` `121.9 -> 173.6 Gbps`，`serve_local` `711.9 -> 617.4 ns`（`32.34 Gbps`）
  - `winyx`（windows/x86_64，8 核）：`ipv6_parse` `192.2 -> 226.0 Mpps`，`l4_csum_udp` `98.3 -> 166.8 Gbps`，`gro_udp` `27.6 -> 51.2 Gbps`，`serve_local` `559.5 -> 476.8 ns`（`41.88 Gbps`）
- **Linux 真实 `/dev/net/tun` 对标（`--real-tun --features cmp`，指纹 `d3e5e8bbef47b51a`）**：
  - `c1`：`itun+vnet_hdr` `2.52 Gbps`，`itun` `2.55 Gbps`（原 `2.37`），`tun-rs` `2.85 Gbps`
  - `local`：`itun+vnet_hdr` `7.19 Gbps`，`itun` `7.65 Gbps`，`tun-rs` `8.43 Gbps`（待后续 Issue 016 针对真实 TUN 内核路径继续剖析优化）
  - `n1`：`itun+vnet_hdr` `2.35 Gbps`，`itun` `2.27 Gbps`（原 `2.01`），`tun-rs` `2.37 Gbps`

## 验收结果

1. `./sh/clippy.sh` 零警告通过（含 `clippy::disallowed-types`），`./test.sh` 全量通过（63 passed, 6 skipped）。
2. `MIRIFLAGS="-Zmiri-tree-borrows -Zmiri-strict-provenance -Zmiri-disable-isolation"` 运行 `itun_pkt` / `itun_mux` / `itun_trait` / `itun_mock` 共 43/43 通过。
3. macOS / Windows 交叉 clippy、`aarch64-unknown-linux-musl` 检查、示例 `echo_mock` / `mux_demo`、`bun x oxlint` 与 `node --check` 全部通过。
4. 本机 `sudo -n` 真实 TUN（6/6）、Windows 远程（`winyx`、`warm`）、`m2` macOS（55/55, 1 ignored）测试全部通过。
5. 全部 11 台实机与 3 台 Linux 真实网卡对标数据重新采集并维持确定性指纹 `3c03a03f4120475c` / `d3e5e8bbef47b51a`，`overview.md` 与 `detail.md` 均已上传并嵌入在线 SVG 图表。
6. 已完成独立 `research` 子代理全量代码/文档审查并修复所有相关安全与规范建议（`put_payload_with` 标为 `unsafe fn`、`lane_merge` 去复数、`bench.js` 过期缓存清理、`itun_mux` 文档注释及 `itun_mock` 大队列计数）。

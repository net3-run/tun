# 017: macOS 真机 utun 对标、Linux 发送侧 GRO、mock 零拷贝与全仓清理

## 基线与证据

来自 Issue 016 后本机（macos/aarch64，12 核）与各探索代理的全量审读：

- **macOS 真机 utun 首次对标**（新增 `--real-tun --features cmp`，指纹 `f9dc6a7ff6eb24dc`）：
  - `real_tun itun` `1.19 Gbps`（16.8 µs/rt）、`real_tun tun-rs` `1.31 Gbps`（15.2 µs/rt）
  - `sample` 剖析：~90% 采样位于内核态（`sendto`/`recvfrom`/`readv`/`recvmsg_x`/`writev`/`sendmsg_x`/`kevent64`），`itun` 的 `recvmsg_x` 每包内核开销低于竞品 `readv`；差距主要是竞品单线程忙泵无任务唤醒，而 `itun` 每批多付一次调度往返。
- **竞品审读（tun-rs 2.8.18）**：macOS 为每包 `readv`/`writev`（4 字节 AFI 头），Linux 为每包 `read`/`write`（`IFF_NO_PI`），`send_multiple` 聚合后仍逐包 `write`。
- **论文/工程实践**（wireguard-go PR#64、sing-tun #81/#90/#100/#108、XDP CoNEXT'18、PacketMill ASPLOS'21、SIGCOMM'21）：Linux tun fd 一次 read 只有一包，合法批量化只有 vnet_hdr GSO 一条路；**写 tun 前做用户态 GRO** 是 wireguard-go 实测 +29% 的最大单项；GRO 探测失败仅在 `EINVAL` 时判不支持；数据面每包固定成本必须摊薄。
- 各代理审读发现的缺陷与热点：GRO 错误路径残留半合并聚合、GRO 聚合超 64 KiB 直接报错（ burst 常态化）、`collect_tx` 未走 LPM、控制面任意变更清空全表流缓存、mock 回环每包 2 次 memcpy、mac 空转唤醒预分配 64 池块、Linux TX 每包 memset+push_head 簿记、`gso_split` 硬编码 128/32 头预留违反队列几何契约、vnet TX 空包检查顺序、`encode_vnet_hdr`/`write_partial_csum`/`csum_hint` 双重解析、netlink 每次调用新分配 64 KiB、Windows `del_route` 全字段构造、以及多处死代码与 4 份重复的测试包构造器。

## 改动

1. **itun_bench：macOS 真机 utun 对标**
   - `real` 模块门控扩展至 macOS：`itun` 经 `open_plat` + `serve_local` 驱动真实 utun，`tun-rs` 以同步非阻塞泵对拍；`SockWait` 复用 unix 级触发（epoll/kqueue 同语义）。
2. **itun_linux：发送侧 GRO 与 writev 帧**
   - 队列常驻 `GroTable`，`send_batch` 在写设备前合并同流小段为超级包，内核一次分段；UDP 仅在 `TUN_F_USO6` 协商成功后合并（`GroTable::coalesce_with` 新增门控参数）。
   - TX 由"清 10 字节头 + push_head + write"改为常驻 scratch 头 + `writev(hdr, payload)`：每包省 10 字节 memset 与头簿记，失败路径不再需要回滚包头（`revert`/`drop_sent` 删除）。
   - `gso_split_with` 尊重队列几何（修复 headroom 契约不一致）；vnet TX 空包检查移到编码之前；`virtio_scratch` 单次解析替代 `csum_hint`+`write_partial_csum` 双重解析。
3. **itun_pkt：GRO 修复与共享线格式**
   - 修复错误路径半合并：失败时仍终接已合并聚合的校验和，再复位状态并返回错误（调用方必须弃批，已写入契约）。
   - 聚合尊重 IPv6 16 位负载上限：超限自动开新聚合（此前直接 `BadLen` 失败）。
   - 删除 coalesce 末尾冗余 `clear`；恒真条件 `entry.idx < idx` 改为 debug_assert。
   - 新增私有 `wire` 模块集中 gro/gso/csum 三处重复的线格式常量与 `tcp_hdr_len`/`udp_hdr_len` 解码。
   - 新增 `test-util` 特性：`udp6` / `tcp6` / `echo_swap` 校验和正确构造器，替换 itun_bench/itun/示例中 4 份复制（其中 mux_demo 原版漏写端口、多数漏写校验和）。
   - 死代码清理：`PktBatch::drain_vec`、`Ipv6View::traffic_class`/`hop_limit`、`TunError as Error` 别名。
4. **itun_mock：零拷贝移交**
   - 收包不再复制负载：inbox 直接移交 `PktBuf`（块归还时自动回出生池），删除 `alloc_rx` 与队列侧 `PktPool`；往返每方向省一次 1200 字节 memcpy + 一次池取还。
5. **itun_mux：upsert 保缓存**
   - 前缀列表未变更的 `upsert`（如仅 MTU 热更）不再重建桶表、不再清空 4096 条流缓存。
6. **itun_mac：热路径自适应自旋**
   - `recv_batch` 仅在上一轮收到数据时重试至多 `HOT_SPIN=3` 次再挂起，省去突发负载下每批一次 kqueue 调度往返；空闲零开销。删除从未接线的 `set_echo_li`/`echo_send`/`echo_hit_view` 回环死路径与未用的 `fd()`。
7. **itun_trait / itun / itun_win**
   - `TunCtl::sync_diff` 统一地址/路由两份同构 diff；`CtlPort::apply_pending` 委托 `apply_pending_with`；`FanPkt` 文档化有界环丢尾语义；Windows `del_route` 只构造 `GetIpForwardEntry2` 识别键、`del_addr` 去除冗余属性。
   - itun_linux netlink 接收缓冲常驻复用（每次调用省 64 KiB 分配）。
8. **测试**
   - `itun_mac`：真实 utun UDP 往返 `#[ignore]` 测试（覆盖 `recvmsg_x` 批量、AFI 校验、回写与本地投递）。
   - `itun/tests`：`real` 模块扩展至 macOS（内核分配 utun 单元），补齐 fan-out 编排在此前的覆盖空白。
   - `itun_pkt`：GRO 上限自动开新聚合、UDP 门控不合并两组回归。
   - `itun_mux`：前缀未变 upsert 保留流缓存。
   - `itun_mock`：`queue_cnt=65` 唤醒表分支与 RSS 单流不变性。

## 结果

- **验证**（hio HEAD 干净 worktree 隔离环境）：`cargo check --workspace --all-targets` 零警告；`nextest` 60/60 通过（4 个 `#[ignore]` 真机用例单列）；`sudo` 真机 4/4——新增 `itun_mac utun_udp_round_trip`、itun 门面 `serve_local_round_trip` 与 `run_pinned_round_trip` 首次在 macOS 真机通过（fan-out 编排首次获得真机回归）；`itun_win` 交叉 `x86_64-pc-windows-msvc` clippy 零警告；`itun_pkt` 默认与 `test-util` 两套特性 clippy 零警告；itun_mock Miri 11/11（itun_mux 一例失败为 verify 环境重解析的 `ctor 1.0.14` 与 strict-provenance 不兼容，主仓 lock 无此问题）。
- **macOS（12 核 M 系列，指纹 `3c03a03f4120475c` / `f9dc6a7ff6eb24dc` 均不变）**：
  - `serve_local`：`240.6 ns`（`82.99 Gbps`）→ **`117.1 ns`（`170.46 Gbps`）**，吞吐 ×2.05
  - `mux_lpm_miss`：`1,167 ns`（p99 `13,221 ns`）→ `625 ns`（p99 `667 ns`）
  - `gro_tcp` `625→500 ns`、`mux_cache_hit` `708→625 ns`、`gso_udp` `414.5→392.1 ns`
  - `real_tun`：`itun` `16.8 µs`（`1.19 Gbps`，落后 tun-rs `10%`）→ **`11.9 µs`（`1.67 Gbps`，领先 tun-rs `9.3%`）**；`itun` 非自愿切换 `48,954→27,205`
- **审查循环**：九轮子代理审查累计修复 37 项（P0×5、P1×4、P2×12、P3 若干）。关键项：`gso_split_with` 漏导出、GRO 聚合上限报错、`echo_swap` 契约、virtio_scratch Linux 目标借用冲突（macOS 上 crate 被 cfg 裁空导致的检查盲区——教训：Linux 专属代码必须用 `--target x86_64-unknown-linux-gnu` 单独检查）、NEEDS_CSUM 标志回归、mac 噪音洪水回转上限、毒批契约、`mux_lpm_miss` 基准被 upsert 优化静默退化为命中路径、WinTunCtl 路由缓存播种修复重启后 `sync_route_li` 撞 `AlreadyExists`、GRO TCP 合并对齐内核 `tcp_gro_receive` 的 flush 条件（ack_seq + flag word/window）、mac/win 打开期池几何校验、多处死代码/死依赖。每轮修复后重跑全矩阵（macos/linux-gnu/windows-msvc 三目标 clippy 零警告 + nextest 61 用例 + sudo 真机 4 用例 + Miri）确认零回归。
- **已知接受限制（作者决策）**：mac `write_route` 不读 `PF_ROUTE` 内核应答、`MacTunCtl` 无路由快照（与前者耦合）、mac `sendmsg_x` 非白名单错误时未知进度按零已发（已文档化）、`itun_win` 带 `pref_src` 路由重开后显式 `AlreadyExists`（平台限制，已文档化）、hio 上游极低频跨线程唤醒边缘（已归因上游并留证）。
- **待办**：多机真机测试与在线 SVG 报告依赖外部 hio 仓库编译恢复与 `bun install` 后按 `~/.config/action` 流程补采。

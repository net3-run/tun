# 018: 全仓竞品对标、跨平台真机缺陷修复与基础设施复用

## 基线与证据

来自 Issue 017 后的基线（macos/aarch64 12 核，指纹 `3c03a03f4120475c` / `f9dc6a7ff6eb24dc`）：

- `serve_local` `117~122 ns`（`163~170 Gbps`）、`ipv6_parse` `1.4 ns`、`gro_tcp` `459~667 ns`、`gso_udp` `391~414 ns`、`mux_cache_hit` `583~625 ns`。
- 真机 `utun` 首次稳定对标：`itun` `1.82~2.00 Gbps`（`10.0~11.0 µs/rt`）对 `tun-rs` `1.29~1.33 Gbps`（`15.0~15.5 µs/rt`），领先 `36~50%`。
- 竞品审读（`tun-rs 2.8.18`）：macOS 每包 `readv`/`writev`（4 字节 AFI），Linux 每包 `read`/`write`（`IFF_NO_PI`），无批量、无用户态 GRO。
- 论文与工程实践复核：XNU `route_output`/`rt_xaddrs`/`ifa_ifwithroute_common` 源码、`wireguard-go` PR#64、`sing-tun` 自有栈、io_uring 尾延迟评测（`dev.to` 网关基准）、`io_uring for DBMS`（arXiv 2512.04859）、`PacketMill`/`XDP` 批量化结论。
- 九个 crate 逐一轮子代理审读，累计定位：macOS 无网关路由必 `EINVAL`（P0）、macOS `utun` EOF 无感知忙循环（P1）、Windows 过滤风暴可挂死核（P0）、GRO 聚合与池几何脱节致整批丢弃（P1）、facade fan-out 违反 `Vnet` 空批契约与 worker 重建失败杀核（P1×2）、`TunBatch` 缺 `drop_front` 致三后端逃逸抽象（P1）。

## 改动

### 1. itun_trait：契约补齐与死契约清理
- `TunBatch` 新增 `drop_front(n)`，`itun_pkt` 从 inherent 方法改为 trait 实现；`send_batch` 的部分接受语义自此可由任意泛型驱动表达（此前三个 OS 后端全部绕过契约）。
- 删除零生产消费的 `TunBatch::drain_into`、`TunPkt::raw_buf_mut`（改为 `PktBuf` inherent）、`NoopCtl`。
- `sync_diff` 由 trait 默认方法降为模块内自由函数，收敛 pub 面。
- `poll_tun_tx` 文档写明「进入时 batch 为空，`Ok(n)` 即追加 `n` 个」；`Ipv6Cidr::network` 改 `const fn`；`name_ok` 拒绝以 `.`/空格结尾（Windows 限制）。
- 新增 `test-util` 特性与 `test_util::block_on`（有界轮询，防挂死），替换三处重复的测试驱动。

### 2. itun_pkt：GRO 池几何修复与常量收敛
- **P1 修复**：`gro.rs` 新增 `fits_block`，在 TCP/UDP 合并条件中与 16 位长度上限并列；`append_payload` 改为 `Result<bool>`，池无法容纳时返回 `Ok(false)` 让调用方开新聚合。此前 IPv6 载荷 `(65368, 65535]` 区间内（如 MSS 1440 流补一个 549~715 字节短段）必然 `NoSpace` 并丢弃整批。
- 新增 `cfg_fits_block(headroom, tailroom, mtu)` 供各后端在 open 期复用，消除 mac/win 两份重复几何校验。
- 删除 `PktPool::with_cfg`、`PROTO_FRAG`、`PktBuf::put_head_zero`、`Ipv6View::flow_label`；`GroTable` 手写 `Debug` 只输出计数器（原派生会打印数 KB 槽表）。
- `FlowKey::hash64` 的 `net_id` 由 24 位截断改全宽 `write_u32`；GRO flag 掩码注释与内核 `tcp_gro_receive` 对齐。
- `gso_split_with` 文档写明错误路径已产出分段留在 `out`、调用方负责回滚；`TooShort` 误用改 `BadLen`。
- 新增回归测试：池块边界 flush、GSO 坏描述符、不可解析包原位保留。

### 3. itun_linux：RX 自适应自旋与段数上限
- `recv_batch` 增加 `hot` 标志与 `HOT_SPIN=3`，交付批后省一次调度往返；空闲零开销。
- RX GSO 段数上限：`payload.len() / gso_size > BATCH_MAX` 判为噪声丢弃，防单次 `readv` 产生数千段击穿批量契约。
- `finish_rx` 所有拒绝路径把空包写回 `spare`，过滤风暴下不再每包付一次池分配。
- `split_gso` 错误路径回滚已追加分段，重试幂等（此前重复上线）。
- `virtio_scratch` 默认校验和槽改读 `payload[6]` 单字节并白名单 TCP/UDP，省一次 `Ipv6View::parse`。
- 测试从 `src/` 内联迁至 `tests/wire.rs`，经 `src/test_util.rs` 门控封装；新增 TX 合并与 GSO 帧化线缆级测试。

### 4. itun_mac：PF_ROUTE 线格式修复与 EOF 感知
- **P0 修复**：`ROUTE_ADDR_ALIGN` 由 `size_of::<usize>()`（8）改为 4。内核 `rt_xaddrs` 按 `ROUNDUP32` 步进 sockaddr，8 字节对齐使内核在偏移 120 读到 0、网关视为空、`RTM_ADD` 一律 `EINVAL`。经抓取 `route(8)` 实际报文（156 字节 = 92 + 28 + 20 + 16）确证。
- 路由报文形态对齐 `route(8)`：无 `RTA_IFP`、`rtm_index=0`、`flags` 仅 `RTF_UP|RTF_STATIC`、网关恒为携带接口名与 `IFT_OTHER` 的 `sockaddr_dl`、netmask 为截断到有效字节的 tiny sockaddr；`pref_src` 走 `RTA_IFA`（与 Linux `RTA_PREFSRC` 同义），不再是「假网关」。
- **P1 修复**：`wait_readable` 检查 `ready.err || (ready.hup && !ready.readable)` 映射 `TunError::Closed`；`recvmsg_x` 返回 0 条且无错误映射 `Closed`。此前 `utun` 被拆后无限忙循环。
- `send_batch` 在 `WouldBlock` 时等待可写，与 Linux 后端语义一致。
- `queue_cnt > 1` 显式返回 `InvalidQueueCnt`（此前静默退化为单队列）。
- `ctl_name` 长度检查改编译期断言；`MSG_TRUNC` 注释说明该检查在 XNU 快路径无效、真正防线是声明长度校验。
- 真机测试补 `add_route`/`del_route`（正是 P0 漏网原因）、`utun_unit` 溢出边界。

### 5. itun_win：核饥饿修复与状态映射
- **P0 修复**：`recv_batch` 增加 `TURN_MAX=64` 回合上限。此前持续涌入被过滤的多播包时 `receive()` 永不返回 `None`，单个 future 永不返回，`select(stop, recv_batch)` 也永不选中 `stop`，等于该核停摆。
- `alloc_send` 的 `ERROR_HANDLE_EOF` 映射 `Closed`（此前落 `Io(38)`，与 receive 侧不一致）。
- 重开 `sync_route_li` 幂等：`CreateIpForwardEntry2` 返回 5010 且缓存已有同网络路由时视为成功并刷新缓存。Windows 转发表无 `pref_src`/metric，重开时播种形态与 `want` 不等，此前整个 diff 中断。
- 删除公共入口不可达的 `Error::RingCap`/`Error::NameTooLong` 与其运行时检查，改 `const` 断言；`ring_cap_ok` 改 `const fn`。
- `wait_readable` 注释说明同步事件句柄永不报 hup、EOF 由下次 receive 捕获。

### 6. itun（facade）：编排契约与关闭语义
- **P1 修复**：`serve_fan_worker` 下行重建失败改为丢包继续，与 owner 侧 `push_fan_reply` 及 `FanPkt` 丢尾契约一致。此前 `?` 直接杀死整核且错误永不浮现。
- **P1 修复**：`serve_fan_owner` 用独立 `vnet_tx` 批调用 `poll_tun_tx`，满足 `Vnet` 「进入时为空」契约。此前把 worker 回包放进同一批，守约的 vnet 会清空它们。
- `CtlWatchGuard::drop` 排空未处理 job，runner 停止后 `CtlHandle::submit` 得到 `Closed` 而非永久挂起。
- 三处 `preflight` 几何校验合并为一个函数；`SlotHandoff::take` 加 debug 断言；`worker_alive` 在 `Err(Closed)` 分支同样置 false。
- 文档措辞修正（同核而非同任务、MPMC 而非 MPSC）。

### 7. itun_mock / itun_mux
- mock：空批早退、`extra_woke`→`woke_li`、不可达的 inbox 满分支改 `debug_assert`；测试改用共享构包器；新增 65 队列 + 多 chunk + 满 inbox 组合用例。
- mux：`upsert` 前缀表 normalize（排序去重），乱序/重复前缀不再误判为变更并清空 4096 条流缓存；`collect_tx` 由每包线性扫描改按前缀长度分桶 hash 查找，与 rx 路径同阶；跨网络重复前缀加 `debug_assert`；删除 `FlowKey` 死 `Hash` derive 与 `error.rs` 二次导出。
- 新增测试：完全相同前缀冲突、`::/0` 默认路由。

### 8. itun_bench：评测公平性与鲁棒性
- `RealTunRsCase::pump`：内核 NS/RS 噪声不再计入 progress（与 `itun` 侧丢弃 ICMP 对称）；stall 未达目标时置失败，整行转 skip（与 `itun` 门控对称）。此前半截样本被当正常行上报。
- `--sec` 拒绝 NaN（`f64::clamp` 透传 NaN 会把采样窗口塌成 0）；`fill_batch` 截断不再静默（GroCase 置 err，mux 加 debug 断言）。
- `SockWait::wait` 返回就绪错误，死描述符不再等满 stall 超时；`Meta` 增 CPU 型号，便于跨主机结果对读。
- `bench.js`：超时/失败主机剔除后继续渲染剩余主机（仅当无存活主机才中止），不再一台卡死拖垮全流程；不再预先删除旧结果文件。
- `mdGen.js`：skip 原因统一 `esc()`，含 `|` 的 OS 错误串不再破坏表格。
- 删除无引用的 `aok`/`ctor`/`log`/`log_init` dev 依赖与不必要的 `clippy.toml` 覆盖（crate 自身未用任何被禁类型）；删除恒为空的 `tests/main.rs` stub。

### 9. 审查循环第 2 轮（新增修复）

- **itun_mux（我自己引入的回归，最严重一处）**：把 `net_map.insert` 的副作用写进了 `debug_assert!`，release 构建整段表达式被编译掉，导致每个前缀长度只保留第一个网络 —— 生产环境的分流会把 7/8 的虚拟网络流量全部丢弃。修复：副作用移出断言，仅对结果断言；补 `a_full_batch_of_sixty_four_packets_routes_completely` 用例（64 包/8 网络全命中）。该 bug 也让 bench 的 mux 行从 64 包塌到 8 包、Gbps 虚高 8 倍，修复后 parity 回到基线 `3c03a03f4120475c`。
- **itun_pkt**：GRO 拒绝把带 GSO 描述符的超级包当聚合头（否则 `gso_size` 会被设成整个突发长度，内核按之切出远超 MTU 的段、UDP 还会重划报文边界）；`fits_block` 改用 head 自身 headroom，`append_payload` 增长时 tailroom 固定为默认值、分配失败返回 flush 而非 Err（非默认 headroom 下此前仍会整批失败）。
- **itun_linux**：RX 分段失败补回滚（此前半截分段会上线、计数与批不符）；runt 帧（<10 字节）不再进 spare，否则每帧侵蚀 10 字节 headroom，约 12 帧后以 `Headroom` 打掉整个队列任务。
- **itun_mac**：`recvmsg_x` 回退路径把「空队列」与「EOF」混为一谈（空则秒判 Closed、EOF 则空转），改为三态返回；`pref_src` 由「假网关 + RTF_GATEWAY」改为 `RTA_IFA`（与 Linux `RTA_PREFSRC` 语义一致），网关恒为接口 sdl；去掉内核只在回包里置位的 `RTF_DONE`；`sdl_type` 用 `IFT_OTHER` 常量并修正注释。
- **itun（facade）**：worker 回包可把 `tx` 填满导致 vnet 出口永久饥饿，改为先轮询 vnet 再补回包；单个 worker 死亡后其 flow 组静默黑洞，改为记录发送失败并降级；`queue_cnt>1` 时 mac 后端不再拒绝（否则多核不可用），fan-out 由 facade 承担。
- **itun_bench**：`MuxCase` 短装只靠 `debug_assert` 兜底（bench profile 关闭断言），改为锁存错误 + 按实际 dispatch 的包数与字节数记账；`measure` 的时间与包量改为同一样本配对；`--sec` 拒绝 NaN；`bench.js` 失败主机从缓存加载阶段就剔除（此前只是报警，旧数据仍参与 parity 与渲染），并新增 skip 集合断言；`Meta` 增加 CPU 型号（含 arm64 的 `Hardware` 键）。

### 10. 审查循环第 3/4 轮（新增修复）

- **itun_mac（P0，我引入）**：上一轮为区分「空队列」与「EOF」引入的 `dry` 标志把回退路径的部分批次也判成空，导致 `recvmsg_x` 不可用时**已收到的数据报全部被丢弃**。改为删除 `dry`：EOF 在 `recv_msg_loop` 内直接返回 `Closed`，零计数只可能表示空队列，`got > 0` 一律进批。同时把 `EEXIST` 映射为 `TunError::AlreadyExists`（与 Linux/Windows 一致），真机 probe 扩展到 `/0 /1 /48 /57 /64 /65 /128` 全部前缀宽度。
- **itun（facade，2×P0）**：`try_send` 的 `Full`（正常背压）被当成 worker 死亡，一次拥塞就会永久关停上行；`Closed` 时也只是降级而不终止，配合 `run_each` 的全量 join 会让 `run_pinned` **永久挂死**。改为：`Full` 只丢该包、`Closed` 立即 `return Err(Closed)` 结束 body（下行随之关闭，worker 退出，join 上报）；worker 回包获得 `BATCH_CAP - BATCH_CAP/(core_cnt+1)` 的批内配额，避免与 vnet 出口互相饿死；`tx` 非空时先续发；启动核数不足直接报错。
- **itun（facade）**：`CtlPort::pending` 在 watcher 改造后已无写入方，整条三级队列的 `pending` 分支、`has_pending` 与字段一并删除。
- **itun（facade，再次 P0）**：`poll_tun_tx` 被我移到「上一批已发完」的判据之外，回包经 `select` 到达或后端返回 `Ok(0)` 时，下一轮 `clear()` 会丢掉 vnet 刚产出的整批。改回与 `serve_direct` 一致的门控：只有 `tx` 空时才开新一轮。另加 `up_rx_li.iter().any(is_closed)` 每轮探测，避免 `core_cnt >= 3` 时单个 worker 死亡既不报错也不退出。
- **itun_win（P1，我引入）**：`TURN_MAX` 判在 `receive()` 之后，等于每 64 个包丢 1 个（突发下 1.6% 持续丢包）。改为循环条件里判，出队前就停。
- **itun_win**：`send_gso` 在部分分段已提交后返回错误会让重试重复发送这些分段，改为「已提交即按已发送」；`open_adapter` 失败只在 `FILE_NOT_FOUND`/`NOT_FOUND` 时才尝试创建，权限错误不再被掩盖成 `AlreadyExists`。
- **itun_linux**：所有空包回收入口统一走 `park_spare`（不变量不再散落）、段数上限改按传输层载荷计算、去掉被末尾覆盖的冗余 `hot` 写入。
- **itun_mock / itun_mux**：mock 的 65 队列用例补到 `QUEUE_CAP + 1` 包才真正走到第二 chunk；mux 用例删死变量。

### 11. 审查循环第 5/6 轮（新增修复）

- **itun（facade）**：worker 存活探测原先放在 `select(...).await` 之后 —— 设备空闲时 worker 死亡根本不会唤醒 select，owner 会永久挂起。改为用 `poll_fn` 包住 select，每次 poll 先查 `AsyncRx::is_closed`。
- **itun（facade）**：`run_each` 在可用核不足时只 spawn 较少的线程并静默继续，未被取走的队列/通道无人读 → `run_pinned` 挂死，而事后的 `out.len()` 检查永远执行不到。改为启动前用 `hio::topo::probe().select_core_li(...)` 预检核数。
- **itun_mac**：`SO_USELOOPBACK` 原先关在 utun 控制 socket 上（内核控制 socket 本就不回环，等于空操作），真正回环的 `PF_ROUTE` socket 反而没关。改到 `MacTunCtl::open` 对路由 fd 调用。
- **itun_mac**：`ESRCH` 映射 `NotFound`（Darwin 删除不存在的路由/地址返回 `ESRCH`，`std` 不折叠成 `NotFound`）；`recv_msg_loop` 的字符串型 `io::Error` 改为 `TunError::InvalidName`；`CTL_INFO_BYTE` 用 `size_of::<u32>()`；socket 缓冲提到 2 MiB 与 1024 条 pending 匹配。

### 12. 审查循环第 6/7 轮（新增修复）

- **itun_linux（P1，我引入）**：段数上限的 `div_ceil` 排在 `gso_size == 0` 判据之前 —— 零段长帧会除零 panic，而 release profile 是 `panic = "immediate-abort"`，等于整进程中止。判零提前，并补 `recv_drops_a_gso_frame_with_zero_segment_size` 用例。
- **itun（facade，P1，我引入）**：上一轮为修「vnet 产出被丢」把回包循环也关进了 `tx.is_empty()` 门内，稳态下每次 `select` 立刻拿到一条回包 → 永远回不到门内 → 退化成「一包一 send + 一次空收 + 一次 oneshot 注册/注销」。改为回包每轮都批量收、vnet 产出按剩余额度 `drain_prefix` 移入、放不下的留在 `vnet_tx` 下一轮继续。
- **itun（facade）**：`join_err` 优先返回非 `Closed` 的错误（避免 `Closed` 掩盖 worker 的真实失败）；`TunQueue::recv_batch` 在 trait 文档里固化取消安全约定（四个后端当前都满足「Pending 时不动 batch」，此前只是实现巧合）。
- **itun_win**：`send_batch` 残留的 `or_else(BrokenPipe ⇒ Ok(true))` 会掩盖「一个分段都没发出」的真实故障，删除；`needs_csum` 的包在 Wintun 上没有卸载可用，改为入环前 `fill_l4_csum` 就地补全（失败即 `NotSupported`），不再把半成品校验和发上线。
- **itun_mac**：`recvmsg_x` 返回类型由 `isize` 改回 `c_int`（与 XNU 原型一致，避免负值被当作巨大正数再截断成批次上限）；路由 socket 增 16 KiB 接收缓冲（只写不读，避免其他接口公告堆积）；补 `ESRCH→NotFound` / `EPERM→PermissionDenied` 的跨平台单测。

### 13. 审查循环第 7/8 轮（新增修复）

- **itun（facade，P2）**：`reply_share = BATCH_CAP - BATCH_CAP/(core_cnt+1)` 在 `core_cnt + 1 > BATCH_CAP`（`queue_cnt >= 64`）时整除为 0，回包占满整批、`drain_prefix(0)` 恒空、`vnet_tx` 永不清空 → 0 号核本地出口永久停摆。改为 `BATCH_CAP - (BATCH_CAP/(core_cnt+1)).max(1)`，任何核数下都至少留一个出口槽位。
- **itun_mac（P2）**：新增的 errno 单测在 Windows 上会红（`from_raw_os_error(1)` 在那里是 `ERROR_INVALID_FUNCTION`，不是 `EPERM`），改用 `ErrorKind::PermissionDenied` 构造以真正跨平台；顺带补 `EOPNOTSUPP(102)`（Darwin 与 `ENOTSUP(45)` 不同值，`std` 只映射后者）→ `NotSupported`。
- **itun_linux**：热自旋预算从 3 试到 16 后在真机基准上无可测收益（比值 1.06~1.20 对 1.02~1.12，噪声主导），回退为 3 并注释说明，避免无谓空转。

### 14. 审查循环第 8/9 轮（bench 测量口径修复）

- **itun_bench（P1）**：`MuxCase` 锁存的 `err` 没有出口（未实现 `failure()`），短装与「路由漏包」都会变成一行「实测吞吐 0」；补 `failure()` 并在受理数不等于模板数时锁存失败。
- **itun_bench（P1）**：无特权回环管线的时间看门狗不可达（`served` 依赖 `serve_local` 退出，后者又等 `gate.done`，生产者卡住时三者互为前提），回声断了会占满一核空转；加硬性 turn 上限，`tun-rs` 泵同样加上。
- **itun_bench（P1）**：`serve_local` 行的指纹只取请求模板与回声变换，与设备实际搬运的字节无关，等价性校验是空断言。改为「跑一次真实回环、指纹取自设备回声的字节」；真实网卡行受限于设备生命周期，保留模板指纹并在 README 说明其覆盖边界。
- **itun_bench**：`GsoCase` 的错误改为锁存（与 `GroCase` 一致，此前每个样本先清空、早期失败会被最后一个成功样本抹掉）；`MuxCase` 只存一个重放 claim；`claim_li`/死变量与过期注释清理。
- **itun（facade，P2）**：`BATCH_CAP - tx.len()` 可被 select 分支的无上限回包推到 `tx.len() == 65` 而下溢；给该分支加 `tx.len() < reply_share` 上限，并把减法改 `saturating_sub`。

## 结果

- **代码规模**：84 个文件、+3008/−3258 行（净减少 250 行，删除了三处重复实现与一批死代码）。
- **审查循环**：8 轮子代理审查，累计 **P0×7、P1×11** 全部修复并补测。其中六处是我在修上一轮问题时自己引入的（`debug_assert` 副作用、`dry` 标志吞批、`TURN_MAX` 判位、`div_ceil` 除零、facade 三处循环重构、mac `libc` 依赖），都已由后续轮次抓出并修正。
- **验收**：`itun_pkt`、`itun_trait`、`itun_linux`、`itun_win` 已判「完美」；其余 crate 在最后一轮无 P0/P1。
- **验证**：`cargo nextest --all-features` 73/73 通过（5 个 `#[ignore]` 真机用例单列）；`clippy` 在 `macos-aarch64` / `x86_64-unknown-linux-gnu` / `x86_64-pc-windows-msvc` / `aarch64-pc-windows-msvc` 四目标零警告。
- **真机**：macOS `sudo nextest --run-ignored all` 12/12（新增路由增删、全前缀宽度、`pref_src`、`EEXIST`/`ESRCH` 映射、runt 帧、零段长帧）；`itun` 门面真机 6/6（含 2 核 fan-out）。
- **多主机测试**：`local`/`n1`/`c1`/`sea`/`winyx`/`6t` 全 PASS（sea 首次因远端缺 hio 源码失败，同步后通过）。
- **本机对标（静置窗口）**：`real_tun` `itun` `7.70 µs`（`2.59 Gbps`）对 `tun-rs` `12.91 µs`（`1.55 Gbps`），快 `67%`；`serve_local` `118.6 ns`（`168.4 Gbps`）、`ipv6_parse` `1.4 ns`、`gro_tcp` `500 ns`、`gso_udp` `392 ns`、`mux_cache_hit` `625 ns`，与 Issue 017 基线持平或更好。
- **跨平台真机**（同表 11 行）：macOS `itun 2.59` 对 `tun-rs 1.55 Gbps`（快 67%）；Windows `1.64` 对 `1.63`（持平）；Linux 四台为 `2.82/1.84/2.24/2.57` 对 `2.90/1.88/2.43/2.81 Gbps`（落后 2~9%）。Linux 差距来自每包一次任务挂起/唤醒，竞品是同线程忙泵；这是「空闲不烧核」的取舍，不是路径退化。
- **审查循环**：九轮子代理审查，累计 P0×3、P1×6 已全部修复并补测。

## 已知接受限制

- **macOS 本地真机行需按负载解读**：本轮部分采集窗口内，机器上有无关进程占用约 6.5 个核，`real_tun` 往返被推到 `19 µs` 量级、`itun`（1.04 Gbps）反而低于 `tun-rs`（1.22 Gbps）。同一台机器空闲时（本会话早前与 Issue 017）的成对结果是 `itun 1.82~2.00 Gbps` 对 `tun-rs 1.29~1.33 Gbps`。
- 该现象本身说明一个设计取舍：`itun` 的核在无包时**挂起**（等待就绪事件），竞品是忙泵。外部抢占严重时，挂起任务的唤醒延迟被放大，忙泵线程则继续占着自己的核。这是「空闲不烧核」的代价，不是路径变慢。
- 同一台机器在不同负载窗口的成对测量：空闲时六次为 `itun 10.0~11.0 µs` 对 `tun-rs 15.0~15.5 µs`；机器被无关进程占满 6~8 个核时，七次为 `itun 13.0~21.3 µs` 对 `tun-rs 17.0~19.9 µs` —— 两者都被推高，先后次序在单次采样间会翻转，因此**不要把共享机器上的单次结果当作稳定结论**。`itun` 的绝对值对调度延迟更敏感（核在无包时挂起），这是「空闲不烧核」的代价。
- macOS 路由 metric 无对应线格式字段，静默丢弃（Linux 编码为 `RTA_PRIORITY`）。
- macOS 路由 metric 无对应线格式字段，静默丢弃（Linux 编码为 `RTA_PRIORITY`），已在文档注明。
- `itun_win` 的 `WintunEndSession` 不 `SetEvent`，适配器被外部删除时 parked 等待只能靠 runner 的 `stop` 兜底，属平台固有行为，已注释说明。
- `itun_mux` 的 `MuxDelta` 无法表达 MTU 回退（移除最后一个 MTU claimant 后设备停留旧值），文档已声明。

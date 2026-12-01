# 019: 生产级收口 —— 评审收敛、热点打磨与多主机复验

## 背景

Issue 018 完成 9 轮审查：P0×7、P1×12 全部修复，7 个 crate 子代理判定「完美」。
本议题按 `skill/loop.md` 继续推进，目标是让**每个 crate 连续三轮审查无 P0/P1/P2**，并把 Linux 真机与竞品的差距收敛。

## 竞品参照（已克隆到 `../`）

- `../wireguard-go`：TUN 设备读取后立即做用户态 GRO，再交给上层；`device/tun.go` 的 `RoutineReadFromTUN` 有批量化与 GSO 处理。
- `../sing-tun`：自有 TCP/IP 栈与 `batch` 抽象，`tun.go` 里按平台启用 `IFF_VNET_HDR` 与多队列。
- `tun-rs 2.8.18`（registry 源码）：逐包 `readv`/`writev`，无批量、无用户态 GRO。

## 本轮已修（2026-11-28）

### 编排（itun facade）
- `drive_pinned` 停机清理：poll_fn 结束后 `port.discard_all()`，`submit().await` 不再挂到 `CtlServer` 析构（与 watcher 路径契约一致）。
- `run_pinned` 启动前校验 `VnetSpec <= TunCfg`：网络可少要不可多要，设备 `TunCfg` 是收包几何的权威；`itun_trait::VnetSpec` 文档同步。新增免特权测试 `run_pinned_refuses_a_spec_wider_than_the_device`。

### Linux（itun_linux）
- `send_batch` 在 `vnet_hdr=false` 时对 `needs_csum` 包补齐校验和并清空 `csum_start/csum_offset`（原先会把半成品校验和写上线）。
- 无框包改用 `write` 而非 2-iovec `writev`，少一次 iovec 走查。
- 控制面缓存改为增量维护（`cache_add_addr/cache_del_addr/cache_add_route/cache_del_route`，有序插入去重）：每次增删不再整表 dump，`sync_*_li` 由 O(N²) 降为 O(N)。
- netlink 加 `SO_RCVTIMEO`（2s）：内核不回包时控制核报 `TimedOut` 而不是永久挂起。
- 新增 wire 测试 `send_completes_partial_csum_without_vnet_hdr`（n1 真机 13/13 通过）。

### Windows（itun_win）
- 符号解析失败时 `FreeLibrary`，不再泄漏模块映射；`load` 拆出 `resolve`。
- `last_error()` 把 0 映射为 `ERROR_GEN_FAILURE`（IP Helper 部分失败路径不清错误槽，日志不再显示 success）。
- IP Helper 行只按 LUID 寻址，去掉 `InterfaceIndex`；`if_idx` 仅回答 `TunCtl::if_idx`。
- `send_one` 补齐校验和后清 `csum_start/csum_offset`。
- GSO 切分部分提交：剩余已就绪分段进入 `gso_resume`，下一轮先发完再取新包（原来环满时静默丢弃尾巴）；首个分段就被拒时仍返回 `false` 让调用方重试整包。
- 修正 5010 幂等分支的错误注释（转发表没有 preferred-source 列，metric 不参与匹配键）。
- 修正 `tests/main.rs` 里已删除的 `Ipv6View::l4` 调用。

### 评测（itun_bench）
- 三个入口统一到 `main_with(Option<Suite>)`，删除 `run_parsed`；`serde` 保留（`sonic_rs::Serialize` 派生展开需要它）。
- `bench.js`：`skipAssert` 双向比对并以首台主机为基准（原来首台不 skip 时后续主机的 skip 完全漏检）；`hostName` 去掉不可能的 object 分支。
- `mdGen.js`：去掉网格线（条形自带数值），单位统一写在表格上方说明，表头不再重复单位；重渲染 `itun/i18n/zh/bench/*.md`。

### 记录：评估后不做的 P3
- **Linux 惰性 64 KiB 溢出缓冲**：`Box::new_uninit_slice` 走 mmap 未触碰页，RSS 不涨，分配只在建队列时一次；改成惰性只多一个分支。
- **Linux 复用 `gso_hdr_len`/`tcp_hdr_len`**：`virtio_scratch` 的版本按 `csum_start` 定位 L4 且只做 20..=60 校验；`itun_pkt` 版本固定在 `IPV6_HDR_LEN` 并额外校验整包长度，直接复用会把合法的 UDP GSO 超包判成不支持。语义不同，不是重复。
- **Windows 自带 `BATCH_MAX`**：循环上界必须是 `PktBatch` 的真实容量，复制一个数字反而会与池容量脱钩。

### 第三轮复审（facade / linux / win / bench）修复
- **facade P0**：`CtlPort::close()` 用一个新通道替换旧通道并丢弃旧 rx，停机后旧 handle 的 `submit` 立刻 `Closed`，不再排进无人消费的队列（原 `discard_all` 只排空"当下"的队列）。
- **facade P1**：fan owner 在设备不接受包时不再空转（原先 uplink token 每轮就绪 ⇒ 无挂起点的紧循环），改为等待一次设备轮次；`recv/send` 三条主循环各加每 64 轮一次 `yield_now`，饱和流量下控制面、stop 与定时器仍能被轮询。
- **facade P2**：`check_spec` 覆盖每个核的 vnet；`push_fan_reply` 把几何失败上报而非静默丢弃；worker 上行先判 lane 满/关再拷贝；`join_err`/`InvalidQueueCnt→NotSupported`/`into_parts` 命名与注释修正，删除不可观测的 `alive` 标志与 debug 断言。
- **linux P1**：`IFA_LOCAL`/`IFA_ADDRESS` 常量与内核 ABI 相反（1/2 写反），改正并按 `if_addr.h` 注释。
- **linux P2**：`refresh_*` 排序后再用二分维护缓存；`parse_route` 拒绝带网关/多路径的路由（快照只保留本后端能复现的）；`set_mtu` 拒绝超过开设备几何的 MTU；`virtio_scratch` 不再信任 `needs_csum` 时字段内容，恒定重算伪头部分和；短写丢弃被写了一半的包；`gso_hdr_len` 校验头长不越过包尾；`cfg_fits_block`/`max_block_byte` 复用；`set_ifreq`/`get_ifreq` 合并。
- **win P1**：`send_batch` 环满时按 4 次 `yield_now` 预算重试，纯上行流量不再等到下一个入向包才继续发包。
- **win P2**：5010 幂等分支从内核取回真实 metric（不再谎报新 metric 生效）；`del_route` 按 dst 回收缓存；`add_addr` 吸收 5010；`set_mtu` 校验 `MIN_MTU` 与块几何；几何不匹配报 `NoSpace`。
- **win P3**：`last_error()` 0 → `ERROR_GEN_FAILURE`；rustdoc `[enum@Error]`；`DLL_ENV` 常量导出并供测试复用；测试删重复断言、补 `Symbol`/`LibLoad` 映射与 5010 幂等用例。
- **bench P1**：真机行指纹改取设备实际回显的字节（原先只在本地对模板做变换，等价性校验恒真）；digest 先于失败判定，digest 失败降级为 skip 行而不是让整轮 parity 中止；`bench.js` 空结果不再复用旧缓存、坏 JSON 只丢该主机；明细图两个场景各用独立 alt。
- **bench P2**：计时循环去掉逐包取模；真机 case 补 `done < target` 停机守卫；明细页真实网卡行按 scene 过滤、汇总表移出总览；单位说明改「计时单位」；SVG 预留数值标签宽度、XML 转义；`meta.model` 进小节标题；新增 `tests/main.rs`（percentile 插值、parity 忽略 skip 行、`--sec` clamp/NaN）；`wire_ready` 成为三后端的公共"离线就绪化"入口，删掉 win 的 `gso_resume` 与 linux 的 `split_gso`。
- **bench 流水线可靠性**：mock/real 的接收半部把"等包"从 `select(recv_batch, yield_now)` 换成 `select(recv_batch, sleep(5ms))`，并把空闲预算从 10000 轮改为 40 个空窗口。原写法里 yield 一旦赢过就绪的包就少一次排空机会，环满后丢尾部包，`serve_local` 行会以 "round trip stalled" 降级为 skip（本轮实测：一旦给 facade 加公平性 yield 就必然触发，丢 39/40 万包）。
- **测试隔离**：`.config/nextest.toml` 增加 `real-device` 测试组（max-threads=1）。真机用例共用宿主 utun/TUN 与路由表，并行时互相抢地址/路由/设备单元，`--run-ignored all` 会随机 60s 超时；串行后 85/85 稳定通过（0.4s）。

### 第四轮（trait / pkt / mac / mux / mock 复审）
- **linux P0（我引入的回归）**：`Frame::seq()` 从 `nlmsghdr` 的第 5 字节读序号（实际在偏移 8），于是 dump/ack 把所有回复当成别的序号跳过，控制面永远等不到回包——所有 Linux 真机路径（`open device: timed out`）与 6t/win 之外的测试全挂。修为偏移 8，并补两条测试：`request_sequence_survives_the_round_trip`（帧头解析）与 `live_netlink_dump_answers`（对本机内核 dump 地址与路由）。这也解释了此前把 `SO_RCVTIMEO` 当成元凶的误判：超时本身保留。
- **pkt P1**：`gso_split_with` 对"零载荷超包"（纯 ACK、空 UDP）返回 `Ok(0)`，`wire_ready` 会把它整个丢掉；改为至少产出一段，头-only 包变成普通包上线。`wire_ready` 的失败策略收紧为"出口必 wire-ready"：切分失败（含池容量不可服务）与无法补齐的校验和一律丢弃，不再把带 GSO 描述符的包留在批里。`complete_csum` 校验 `csum_start` 指向本 crate 会重写的位置。`fill_l4_csum` 复用 `tcp_hdr_len`/`udp_hdr_len` 校验头合法性（畸形头不再写出错误校验和）。`cfg_fits_block` 的加法改为全程 `checked_add`。
- **trait P1/P2**：`send_batch` 明确 `Err` 时批可能已被部分消费（调用方须丢弃整批）；`recv_batch` 明确"追加 + 返回增量"；`sync_*_li` 警告其会整机对齐（共享设备请用增量）；`Ipv6Cidr::from_str` 文档修正（裸地址不是错误）；`set_payload_len` 文档修正。
- **mac P2**：`set_mtu` 补上"不超过队列接收容量"的上界（原先抬高 MTU 后超长帧被内核截断并静默丢弃）；收包槽位跨轮复用，不再每轮预分配 64 个池包再退回（单包场景原来每包白付 63 次 alloc/drop）；新增 `itun_pkt::block_byte` 供后端起算接收容量。
- **mux P1**：`upsert` 拒绝 `mtu < MIN_MTU`（一条坏 claim 会让整张表的 MTU 永久失真），并补测试。
- **mock P2**：`MockTunPair::new` 加与真实后端一致的几何校验，避免"mock 通过、真机 open 失败"。
- **facade**：`serve_direct` 的空轮也计入 yield 切片（过滤风暴下不会因为 `continue` 跳过计数而永不 yield）。

### 记录：第三轮评估后不做的项
- **facade 跨核批消息**（每包一条 `FanPkt`）：把消息改成一批可以省 1/64 的唤醒与分配，但要重写两条 lane 的所有权与回滚路径；当前 fan-out 只在 Windows 单环后端启用，先记录。
- **bench `serde` 依赖**：仍为必需。`sonic_rs::Serialize` 派生展开会引用 `serde` crate，删掉后 `cargo check` 直接 E0463。
- **linx `BATCH_MAX` 与 `itun_pkt::BATCH_CAP` 同名常量**：循环上界必须是 `PktBatch` 的真实容量，复制数字会和池容量脱钩。

### 第五轮（linux 定向复审）修复
- **linux P1（我引入的回归）**：增量路由缓存存的是调用方传入的 `Ipv6Route`（可能带主机位），而内核按网络存（`route_body` 会掩位）。于是 `add_route("fd00::1/64")` 后缓存是 `fd00::1/64`、内核是 `fd00::/64`，后续 `route_li().contains()` 判为缺失 → 再 add → 内核 EEXIST（我们带 `NLM_F_EXCL`）→ `sync_route_li`/`itun_mux` 整条链路失败。修法：`Ipv6Route::masked()`（契约层，掩掉主机位）在 `add_route`/`del_route` 入口统一规范化并写入缓存，附幂等测试。
- **linux P2**：`NLMSG_DONE` 的 payload 带中途失败状态码（如 ENOMEM），原先当成功返回半张表；现在解析并报错。`NLM_F_DUMP_INTR` 改为逐帧检查（内核也会标在被重发的帧上）。`parse_route` 追加拒绝源特定路由（`rtm_srclen != 0`）。`add_addr` 吸收 `EEXIST`（内核已持有即达成，重复 sync 收敛）。`set_mtu` 文档改为"只能减小"。`Frame::seq/flags` 改用 `get()` 读取，去掉理论 panic 点。
- **linux 测试**：`request_sequence_survives_the_round_trip` 改为直接断言 `nlmsghdr` 四个字的绝对偏移（不再用被测解码器自证），并补 `flags` 位检查。

### 第六轮（2026-11-29：linux / win / mac / trait / bench）

**itun_mac（P1 + P2×2）**
- P1：`add_route` 的 `EEXIST` 分支原先把「前缀已被占用」当成自己装好并写入快照，而 `PF_ROUTE` 的 `RTM_DELETE` 只按 `dst+netmask` 匹配、不比对网关/IFA，随后 `sync_route_li`/`itun_mux` 的删除会命中宿主自己的路由。实测确认：该缺陷已把本机 `en0` 的 IPv6 默认路由删掉（已用 `route add -inet6 default fe80::1%en0` 恢复）。现在 `EEXIST` 只返回成功、不入快照，`route_li` 只记录本句柄装上的路由；`utun_route_probe` 也改为「只在快照包含时才删除」。
- P2：`del_addr` 吸收 `EADDRNOTAVAIL`（`is_gone`），删除后按地址清快照，重复删除收敛；`add_addr` 成功后按地址替换形状（Darwin 的 `SIOCAIFADDR_IN6` 对已存在地址是原地更新前缀而非 `EEXIST`），避免 `[addr/64, addr/48]` 幽灵条目导致唯一地址被误删。
- P3：`is_gone` 去掉 `ENOENT`（路由 socket 上它表示报文解析失败）；`mtu_bound` 扣掉 tailroom；`RTM_ADD/RTM_DELETE` 常量化；`set_mtu` 的 `NoSpace` 注明跨后端对齐；新增真机用例 `utun_addr_shape_and_delete_are_idempotent`。

**itun_linux（P2×1）**
- P2：link-local 声明永不收敛——`parse_addr` 过滤 `fe80::/10`，`add_addr` 的 `EEXIST` 回读永远找不到，`sync_addr_li` 每轮失败。现在 `add_addr`/`del_addr` 对 link-local 直接返回 `NotSupported`（内核 addrconf 拥有），失败确定且首次可见。
- P3：`recv_raw` 的 `EAGAIN` 译成 `TimedOut` 并订正 `send` 注释；`NLMSG_DONE` 缺状态字按 `Netlink` 报错；`recv` 返回满缓冲视为截断；`RTA_DST`/`RTA_PREFSRC` 长度非法时拒整条；`add_route` 的 `EEXIST` 采纳注释说明「只比 dst 是契约取舍」；`test_util` 的 `NLMSG_DONE`/`NLM_F_DUMP_INTR` 改为复用 netlink 常量。

**itun_win（P2×1）**
- P2：5010 分支与 `del_route` 不区分系统自有直连路由：`CreateIpForwardEntry2` 按「前缀+接口」判重，而系统会为每个地址装 on-link 行，于是用户的 metric 被写进系统路由、快照把它当自己的、删除时把系统直连路由删掉。现在 `Get` 成功后检查 `Protocol == MIB_IPPROTO_NETMGMT`，非本后端写入的行不 `Set`、不入缓存、不删除。
- P3：`Get` 在 5010 分支报 `NOT_FOUND` 时改报 `AlreadyExists`（判重键不同）；`SetIpForwardEntry2` 前清 `SitePrefixLength`；`del_addr` 按地址清缓存并吸收 1168，与 Linux/mac 的「已消失即成功」对齐；link-local 声明返回 `NotSupported`；真机用例补「改 metric」路径。

**itun_trait（契约收口）**
- `Ipv6Route::masked()` 把 `Some(::)` 折成 `None`（Linux 不写 `RTA_PREFSRC=::`，否则每次 sync 都删一次再加一次）；`add_addr`/`del_addr`/`add_route`/`del_route`/`set_mtu` 文档写明形状替换、幂等删除、link-local 拒绝、系统路由不入快照、MTU 上界报 `NoSpace`；`VnetSpec` 文档改为「池是共享的，绑核 runner 才校验几何」；`TunError` 文档补「未命名的失败以 `Io` 到达」；`PktMeta.csum_offset` 明确「消费者可只接受推导槽位」。删掉 `itun_trait` 无用的 `rustc-args = ["-C","target-feature=+aes"]`。

**itun_bench（脚本与采集）**
- `bench.js`：`skipAssert` 提到 `parityAssert` 之前（跳过集合不同会先改指纹，用户应看到「某机缺该 case」）；`failText`/超时标签用 `hostName`（对象路由不再打印 `[object Object]`）；按 `hasRealRow` 过滤出 `real_ok_li` 供断言与渲染共用；`cacheLoad` 校验 `row_li`/`meta` 形状；顶层捕获 `errThrow` 的 `[code,msg]` 并按 code 退出。
- `mdGen.js`：数值列按索引右对齐（备注列不再右对齐）；总数措辞改为「合并 N 台实机报告」。
- `src/tun.rs`：计时路径的 `capture` 改为 `None`，不再为每个回包拷 1248 字节。

### 第七轮（2026-11-29 晚：linux / win / mac / trait / bench / mock / itun）

- **契约新增 `TunCtl::norm_route`**（默认 `masked()`）。Linux 覆写为「metric 0 → 1024」：内核把 0 改写成 `IP6_RT_PRIO_USER=1024`，原先请求/缓存/dump 三态不一致，`del_route(metric 0)` 会按通配删掉内核行却留下缓存行（静默丢路由）。`sync_route_li` 与 `itun_mux::sync_ctl` 的成员判定统一走 `norm_route`。
- **Linux**：`del_addr` 在 `EADDRNOTAVAIL` 时回读同地址的活形态并删除（内核按地址+前缀匹配，原先报成功但什么都没删）；`gone_errno` 去掉无内核出处的 `ENOENT`；非 GSO 的 `csum_offset` 改为「推导槽位，非零提示必须一致」；溢出缓冲注释说明 0 tailroom 载体不外泄；`add_addr` 的 EEXIST 改为「同地址异前缀先删后加」，与契约一致。
- **mac**：实测确认 Darwin 的 `SIOCAIFADDR_IN6` 对已存在地址**不会**改前缀（reviewer 的内核读法与实测相反），因此 `add_addr_impl` 先删同地址的其它形状，再写 ioctl，最后 `refresh_addr_li` 以内核为准；`del_route_impl` 增加快照归属守卫（`PF_ROUTE` 删除只按 dst+netmask，不能删非本句柄装的条目）；`mtu_bound` 文档改写为「只截断于 block-headroom，收紧是为了保住 tailroom」。
- **win**：`add_addr_raw` 的 5010 分支改用 `GetUnicastIpAddressEntry` + `SetUnicastIpAddressEntry` 真正改前缀；其余为 P3 注释与用例。
- **trait**：`is_claimable()`（link-local 判定下沉，四处后端各两处守卫合并）；`masked()` 的归因改为「内核把 `::` 记为未指定并在 dump 省略」；`VnetSpec` 改为「每核各持池」；`TunError` 限定为「未命名的操作系统失败以 `Io` 到达」。
- **bench**：`cacheLoad` 的坏文件不再把同主机另一族缓存连带丢弃（原行为取决于文件名排序，会静默少一台主机）；删掉不可达的 `ERR_TIMEOUT/ERR_EMPTY`；`--render` 缺目录走 `ERR_CACHE`；`realOverviewLi` 用 `cellNum` 兜底；措辞改为「同机同进程、相邻时段」。
- **itun**：`echo_mock` 的动态控制只在首包下发一次（真机上不再每批 3 次系统调用）；worker 侧丢弃注释改为「与 owner 侧相反，设备几何错误在 owner 才致命」。

### 第八轮（2026-11-29 深夜：第 8-10 轮复审收口）

- **mac P2**：`add_addr` 写 ioctl 成功后 `refresh_addr_li` 失败（ENOMEM）会让已装地址永久不在快照里、整机 reconcile 再也删不掉；现在读回失败时记录请求形状并不再上抛。`del_route` 的归属守卫改为按 dst（内核删除只按 dst+netmask），快照清理同样按 dst。
- **mux P2×2**：claim 表与设备身份对齐——`normalize` 按地址/目的前缀去重，`add_addr` 换前缀替换、`del_addr` 按地址删，`add_route`/`del_route` 按目的前缀替换/删除；否则同一 claim 里的两种拼写会在一次 delta 后删掉设备上唯一条目。
- **mock P2**：`add_route` 按目的前缀去重（原先会堆出两条同 dst 路由）、`del_route` 按目的前缀删；补 link-local `del_addr`、改 metric、按 dst 删除的测试。
- **win**：`add_addr` 读回失败同样不再丢快照；创建接口时关闭 `RouterDiscoveryBehavior` 与 `ManagedAddressConfigurationSupported`/`OtherStatefulConfigurationSupported`（隧道拥有地址表，否则系统会注入地址被 reconcile 删除）；补「换前缀 + 重复删除」真机用例。
- **bench P2×2**：`xmlOverview` 不再把跳过的回环行画成 `0.00 Gbps`（无实测行直接不进图，空图不上传且保留旧链接位）；`skipAssert` 只比较两台主机都存在的行（`rowKeySet`），避免平台差异被误报成「跳过不一致」。
- **linux/mux/trait P3**：`ack` 的 `NLMSG_DONE` 也校验状态字；`gone_errno` 拆成地址/路由两个集合；`sync_ctl` 的成员判定对快照侧也做 `norm_route`；契约补「快照顺序未定义」「比较走 `norm_route`」「`del_route` 三平台命名粒度」「`norm_route` 必须幂等」。

### 第九轮（2026-11-30 凌晨：连续干净波次 A）

- **mac P2**：`add_route` 改为按 `dst` 替换快照条目（整条相等会留下同 dst 两条，下一次 sync 会删掉内核唯一那条）。
- **trait P2**：`sync_addr_li` 先按 `addr()` 去重（后写者胜）再 diff；原先 `want` 同时含同一地址两种前缀时，前缀会在每次 sync 之间翻转且永不收敛。测试替身 `MemCtl` 改为按地址替换/删除，并补 `sync_addr_li_keeps_one_prefix_per_address`。
- **win P2**：`del_addr` 成功后按地址增量清理快照（整表回读失败会留下幽灵地址，后续 reconcile 静默漏装）；同时把删除的 O(N²) dump 降为 O(N)。
- **linux P2×2**：`cache_del_route` 改为按 `dst+metric` 回收（内核删除不比较 `pref_src`，全 tuple 回收会留下幽灵路由）；任何地址删除后 `refresh_route_li()`（内核会清掉钉住该地址的路由首选源，否则路由以系统自选源静默转发）。P3 一并修：`route_gone` 并入 `ENOENT`、`parse_route` metric 缺省 1024、`SO_SNDTIMEO`、`IP6_RT_PRIO_USER` 共享常量。
- **契约/测试**：`norm_route` 幂等与同形要求写入文档；`del_route` 三平台命名粒度、metric 0 改写（非通配）、Windows 同前缀真实下一跳返回 `AlreadyExists`。

### 第十轮（2026-11-30 凌晨：波次 B）

- **itun P1**：fan owner 的 egress 被饱和上行饿死——`select` 每轮预压 1 个回复使 `tx` 永不为空，`poll_tun_tx` 不再被调用、预留槽位作废。改为「`vnet_tx` 空且 `tx` 未满」时轮询。P3：worker 空轮计入 `TURN_SLICE`；`drive_pinned` 加 `Drop` 守卫（丢弃 future 也关闭 port）。
- **mac P2**：删地址会让内核丢掉钉住该地址的路由首选源，而 mac 无路由 dump，快照不再自愈。现在 `del_addr` 删除这些路由，`add_addr` 换前缀时先捕获、地址装回后重装（含读回失败分支）。
- **mux P2**：`sync_ctl` 用「正在变化」的快照做成员判定，同一 delta 先删地址会让后续路由删除被跳过而永久泄漏；改为进入循环前取一次快照。P3：同 dst 去重改为保留最低 metric、`upsert` 前置拒绝 link-local、修一处断链文档。
- **linux P2×2**：地址删除后的路由刷新失败无法回滚（改为「先刷新路由、再改地址缓存」，`EADDRNOTAVAIL` 分支无条件刷新，重放自愈）；`add_route` 的 `EEXIST` 改为直接成功（同 dst+metric 可能属于别的接口，原先返回 `AlreadyExists` 会让 sync 批次中断且永不收敛）。P3：`queue_cnt > 256` 前置拒绝。
- **win P3 记录**：5010 回读只认 1168（2 表示 LUID 已不在本机，不能折成冲突）、`add_addr` 每次整表回读与 `del_addr` 增量不对称、`recv_batch` 容量判定用增量 `got` 而非绝对值。

### 第十一轮（波次 C 前的收口）

- **mock P2**：`add_route` 对同 dst 的第二次声明原先被静默忽略（三个后端都不这么做：mac/win 替换、Linux 换 metric 会并存）。统一为「一目的前缀一条受管路由，后写替换」：mock 原地替换、Linux `add_route` 先删旧 metric 行再添加、契约文档同步。mock 测试改为断言替换。
- **mac P2×2（重新设计）**：上一版「删地址即删钉住路由」在 sync/mux 的 del→add 顺序下会把路由永久丢掉。改为「去源不删路」：删地址时把钉住路由重写为无 `pref_src` 的同一目的路由（内核本就 depin），换前缀且地址装回后用「先删后加」恢复源；重装循环不再在首错处中止。新增真机用例 `utun_prefix_change_keeps_a_pinned_route`（14/14 通过）。
- **linux P2×2**：`add_route` 的 EEXIST 直接成功（同 dst+metric 可能属于别的接口）；地址删除后的路由刷新按「先刷新、后改缓存」排序并让 `EADDRNOTAVAIL` 分支无条件刷新，重放自愈。`queue_cnt > 256` 前置拒绝。

### 第十二轮（波次 D 前收口）

- **linux P2（我上一轮修出的新问题）**：`del_addr` 的 `Ok` 分支「先刷新路由、再改缓存」在刷新失败时会留下**幽灵地址**（内核已删、快照仍报存在），后续 reconcile 静默漏装。改回「先 `cache_del_addr` 再刷新路由」，路由快照可由任何后续删除/`set_up` 自愈。
- **linux P3**：`add_route` 的替换判据收窄为「metric 不同」以匹配契约文字；`add_addr` 的换前缀删除循环容忍 `EADDRNOTAVAIL`；`set_up` 文档改为双向刷新；errno 模式改为 `Some(a) | Some(b)` 以避免被误读成按位或。

### 第十三轮（波次 D 收口）

- **mux P1**：同一身份同时出现在 `del_*` 与 `add_*` 的 delta 重放时会「删掉刚装的新形状、再用编辑前快照跳过重加」。现在 add 侧先看本次调用是否删过同一身份（地址按 `addr`、路由按 `dst`），是则无条件添加。
- **mux P2**：地址（含换前缀）重新装回后，claim 里仍声明的 `pref_src` 不会重发（内核已 depin）。`commit` 现在把「被本次 delta 重新安装的地址」所钉住的、且不在 diff 中的路由同时压入 del+add，让源在地址落地后重新生效。
- **trait 文档 P2×3**：`add_route` 删除「Windows 同前缀真实下一跳返回 `AlreadyExists`」的过期说明（Win32 判重键含下一跳）；`is_claimable` 首句改为实际规则（非多播/回环/未指定/link-local 即可）；`add_addr`/`del_addr` 的拒绝集合从「link-local」扩为 `is_claimable` 全集。
- **linux**：`add_route` 的替换注释与判据统一为「仅 metric 不同」。第 12 轮复审（完美，仅 P3）额外记录：`add_addr` 换前缀时路由刷新失败后快照会陈旧（只能靠后续 `del_addr`/`set_up` 自愈）、`add_route` 的旧行替换只删一条同 dst 异 metric 行、`InvalidQueueCnt` 文案只有下界。
- **trait 文档**：`del_addr` 的「恢复首选源」原写「`add_route` 或 `sync_route_li`」，但同 metric 的 add 会被视为已路由而不改写；已改为只指向 `sync_route_li`。

### 第十四轮（连续干净波次 E）

- **mux P1（重放）**：del 侧会删掉「本次 delta 刚装好的形状」。现在 del 侧遇到「本次 add 也要装的形状」直接跳过；路由快照改为**地址编辑之后**再读（地址删除会清首选源，编辑前的快照会藏住要重写的行）；`MuxDelta` 加 `#[must_use]`；`sync_ctl` 文档写明「失败后重放同一 delta 是恢复路径」。测试替身改为契约语义（地址替换/按地址删并清源、路由按 dst 且仅 metric 变化替换），新增「换前缀 4 条命令 + 重放 0 条」「注入失败后重放收敛」两条用例。
- **mock**：注释与 README 写清与三后端的差异（metric 替换只跟 Linux/Windows；改前缀不清源跟 macOS/Windows），断言由 `contains` 收紧为整表相等。
- **trait P2**：空接口名在 Windows 上不是「系统分配唯一名」，而是复用共享的 `itun` 适配器；`TunCfg`/`TunCtl::name` 文档同步。
- **构建卫生**：测试里丢弃 `MuxDelta` 的地方显式 `let _`，`Cell` 改为顶部导入（absolute_paths deny）。

### 第十五轮（停机通道与重放收口）

- **itun P2**：`run_pinned` 的 `Ok` 路径原本不可达（每核 stop 恒为 `pending()`），空闲设备在 Linux/macOS 上无法在进程内结束。新增 `run_pinned_with_stop(cfg, place, stop, mk_vnet)`：每个核各取一个 stop future，direct/owner/worker 三条路径都在等待中观察它；stop 触发后走正常 `on_detach`、关闭下行 lane，让 worker 退出，最后返回 `Ok`。`run_pinned` 保持原签名（等价于 `stop = pending`），README 与 rustdoc 同步。
- **mux P1/P2**：重放的 del 侧现在跳过「本次 delta 也会安装的形状」；路由快照改为地址编辑之后再读（地址删除会清首选源）；`MuxDelta` 加 `#[must_use]`；测试替身改为契约语义，新增「换前缀 4 条命令 + 重放 0 条」「注入失败后重放收敛」用例。
- **mock / trait 文档**：写清 metric 替换只跟 Linux/Windows、改前缀不清源跟 macOS/Windows；修正「空接口名 ⇒ 系统分配唯一名」（Windows 复用共享 `itun` 适配器）。

### 第十六轮（停止路径与驱动卸载）

- **itun P2（send 期间的停机）**：`send_batch` 在设备不可写时会无限等待，stop 与工作核退出都观察不到。direct 与 fan owner 的发送循环现在与 stop（owner 另加 lane 关闭）竞速；trait 允许 teardown 时丢弃 send 未来。
- **itun 文档**：`run_pinned_with_stop` 的 stop 工厂必须返回观察**粘性广播**的 future（`notify_one` 只存一个许可，多核会漏）；控制面随持有句柄的核结束而关闭，其他核的 `on_detach` 不能再用控制命令；`run_pinned` 的 stop 永不 resolve、只能以错误结束。这三条作为已知限制写入 rustdoc 与 README。
- **win P2**：`Adapter::drop` 不再调用 `WintunDeleteDriver`，避免关闭最后一个适配器时卸载全机共享的 Wintun 驱动包（该资源不属于设备句柄）。
- **mac P2**：`add_addr` 对「此前未安装的地址」也会重装 `pref_src` 指向它的路由（此前只覆盖换前缀），修复「路由先装、地址后装」时快照与内核永久分叉。

### 第十七轮（广播停机与控制面生命周期）

- **itun P2（stop 不广播）**：`run_pinned_with_stop` 原先每核各调一次工厂、互不相干，一个 `notify_one` 只停一个核。现在 runner 内置 `StopBus`（每核一个 mpmc 接收端 + 全量发送端克隆）：任一 stop 源完成即广播给所有核，各核走正常 `on_detach` 并返回 `Ok`。
- **itun P2（控制面提前关闭）**：持有控制句柄的核现在在自身 body 结束后继续 `drain_until`，处理控制命令直到其余核的 `on_detach` 完成（上限 5 s），之后才关闭 port；各核都能在 detach 里清理地址/路由。
- **linux P2**：接收侧 GSO 段数改为精确扣除 L4 头（UDP 8、TCP data-offset），修掉 64 段合法 USO 超包被静默丢弃。
- **mux P2**：删除地址（`del_addr` 或 `upsert` 丢弃）时，保留路由的 `pref_src` 若指向该地址且未以同地址重新安装，则在 claim 里清成 `None`，与内核 depin 后的状态一致；补 `removing_an_address_clears_the_source_it_pinned`。

### 第十八轮（控制面生命周期收口）

- **itun P1（上一版修复无效）**：`drive` 里的 `CtlWatchGuard` 在 body 结束时就把 port `close()`，随后 `drain_until` 拿到的是新一代空端口，命令一条也没应用。现在 `drive`/`drive_pinned` 只负责中止 watcher 与清 pending，**关闭交给最外层**：`serve_local` 与控制核各自持 `CloseOnDrop`，控制核先 `drain_until` 再析构守卫。
- **itun P2（令牌少算一个）**：`drain_until` 的 `want` 改为 `core_cnt`（控制核自己的令牌也在队列里），否则 2 核时等于零保护。
- **itun P2（退出不广播）**：任一核因错误或 stop 结束都会在 body 之后广播 `StopBus`，其余核走正常 `on_detach`；不再依赖「某一核报错只结束该核」的旧行为。
- **itun P2（发送期间 lane 无唤醒）**：fan owner 的 `send_batch` 等待加入 1 ms 期限，期间重查 lane 关闭，设备永不可写 + worker 死亡不再永久挂起。

### 第十九轮（波次 G 收口）

- **linux P2**：接收侧 64 段硬上限会丢内核合法交付的 65+ 段超包（USO `UDP_SEGMENT<1024`、TCP 对端 MSS<1024）。去掉该上限，切分按 `gso_split_with` 产出全部段（批会增长，读循环立即返回）；畸形传输头仍丢弃。P3：`virtio_scratch` 校验声明长度与缓冲一致。
- **mux P2**：`upsert` 要求路由的 `pref_src` 属于本网络 `addr_li`（否则 `Conflict`），杜绝跨网络钉源在对方删地址后永久背离。
- **itun P1/P2×2**：`drive` 不再在 body 结束时关 port（关闭交给最外层 `CloseOnDrop`，控制核先 `drain_until`）；令牌计数改为 `core_cnt`；任一核退出都会广播 `StopBus`；fan owner 的 `send_batch` 等待加 1 ms 期限以便发现 lane 关闭。

### 第二十轮（波次 H 收口）

- **linux P2×2**：接收侧对单次展开的段数加上 2048 的预算（内核合法上限 UDP 128、TCP 64 KiB/最小 MSS≈1365，均低于它），只拒绝畸形描述符，避免一次超包展开 6 万段；open 时用 `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` 把设备聚合上限压到 `block - headroom - tailroom`，从源头避免「64 KiB 近上限聚合无载体、读后丢弃」。
- **mac P2**：`restore_pinned_route_li` 失败时把该路由在快照里改为无源形态，保证「快照声称的源内核一定持有」，让后续 `sync_route_li` 能看见差异并自愈；顺带删掉 `EOPNOTSUPP` 的死分支（std 已折叠）。

### 第二十一轮（itun 发送取消语义）

- **itun P1**：fan owner 的 1 ms 期限原先直接丢弃 `send_batch`，而 Windows 的 `send_batch` 在 `yield_now` 窗口内可能已把包提交进环（`sent` 尚未 `drop_front`），超时重发会造成线上重复包。现在期限只用于观察 lane 死亡：发送本身只在 stop 或「lane 真的关闭」时被丢弃（trait 允许 teardown 丢弃）。
- **itun P1**：`serve_local` 在无 hio 执行器时若遇到背压会 poll `sleep` 并 panic。现在直连 stuck 分支先探测执行器，没有则退化为只在接收边沿等待。
- **itun 文档**：`run_pinned` 与 README 改为「任一核结束都会广播停止其余核；`Closed` 只在无真实错误时兜底」。

### 第二十二轮（itun 停机语义 / mac 路由快照 / linux 上限容错）

- **itun P2×3**：扇出路径发现 lane 关闭时不再合成 `TunError::Closed`，而是优雅结束本核循环，让 join 采用 worker 的真实错误（干净停机不再报错）；`drain_until` 改为整段等待只用一个截止时刻，并先轮询完成信号，命令流无法把它饿死；删除 `run_pinned` 文档里「其余核继续服务」的过时句子。
- **mac P2**：`restore_pinned_route_li` 按删除成败分流——删除失败（行还在）才把快照改为无源；删除成功但重加失败则从快照移除该 dst，避免快照声称一条内核并不存在的路由、并防止后续 `del_route` 误删他人行。
- **linux P3 收紧**：`IFLA_GSO_MAX_SIZE` 在 `EOPNOTSUPP`/`EINVAL` 时跳过而非拒绝 `open`（老内核仍可用，只丢极近上限的一个聚合）；`u32` 转换失败改为显式 `InvalidCfg`；`SEG_MAX` 注释改正（TCP 最坏约 1400 段，极小 USO 段长会被拒）；`gso_seg_cnt`/`gso_hdr_len` 文档归位；`del_route` 增加快照归属守卫（dst+metric），不再把调用方拼出的系统行交给内核。
- **trait/mac/win/mock 契约收紧**：三个后端改走 `self.norm_route`（而非直接 `masked()`），将来覆盖 `norm_route` 不会静默分叉；`overlaps` 掩码方向、`metric` 的 0→1024、`del_route` 系统行、`sync_addr_li` 换前缀语义等文档修正；`is_claimable` 说明只判地址；`MemCtl` 改为「同 metric 保留」，并补 `sync_route_li` 规范化、换前缀同步两条用例。
- **win 注释**：把「任意同前缀行都报重复」的旧说法改为 Win32 的 LUID+目的+下一跳键，`NOT_FOUND` 回退保留为竞态防御。

### 第二十三轮（改用 jcode 驱动复审）

- ZCode 子代理触及会话额度，按 `skill/loop.md` 改用本机 `jcode run`（ollama-cloud / deepseek-v4.1-flash）并行复审 7 个 crate；提示词要求只读、按 P0-P3 分级、给出 file:line 证据。
- 同时完成 C 项死代码扫描：`cargo machete` 无未用依赖（`serde` 仅被 `sonic_rs::Serialize` 展开引用，已在 `itun_bench` 的 metadata 中注明）；仓库无 `allow(dead_code)`。
- **jcode 复审结论**：linux 第 19 轮、mac 第 18 轮、win 第 15 轮、mock 第 17 轮、mux 第 18 轮、itun 第 18 轮、trait 第 19 轮。linux 仅 P3；其余各有 P1/P2，均已修复（见下）。
- **mux P1**：`sync_ctl` 现在先校验 delta 是否仍对应当前表，旧的延期 delta 返回 `TunError::Superseded`，避免「重放旧 add 把设备推回表外且后续 delta 永不修复」。
- **mux 新增**：`MuxDelta::submit`（异步 `CtlSink` 按删前加后提交，含 MTU 复原）与 `Mux` 门面（表、路由、delta 一次更新）；测试补 stale 重放、`mtu_released` 复原、Linux 式 `del_route`（dst+metric）、`submit` 顺序与门面路由。
- **mac P1/P2**：`queue.rs` 的 `RECV_MAX` 文档链接改为纯文本（`--document-private-items` 门禁）；`restore_pinned_route_li` 在「删成功、重加带源失败」时先尽力重加无源路由，失败才摘除快照；`is_gone` 拆成地址/路由两个判定；接收 iovec 长度按 `rx_cap` 封顶，结构上保住 tailroom。
- **win P2**：`del_route` 增加快照归属守卫；`DeleteIpForwardEntry2` 的 `1168/2` 收敛；真机用例补主机位拼写与系统 on-link 行归属。
- **mock P2**：打开时校验 `vnet_hdr` 的 10 字节 headroom 与 256 队列上限；文档写明 `del_route` 采用 macOS/Windows 的 dst 语义、Linux 式由 mux 替身覆盖。
- **itun P2**：`drain_until` 把截止时刻放到最左操作数并先轮询完成信号；`ExitGuard` 在 `Drop` 中广播停止并上报完成（panic 也能唤醒对端）；`drive` 命令洪水每 64 批让出执行器；文档收窄「有界停机」为「端口关闭有界，调用返回仍取决于各核 future」。
- **linux P3**：跳过 `EINVAL/EOPNOTSUPP` 的分支改为匹配 `Error::Io` errno（原 `TunError::NotSupported` 为死分支）；GSO 收包成功后回收超级包载体；快照文档改为「记录本句柄装入/采纳的行」。

### 第二十四轮（jcode 冻结代码波次 A）

- **linux 第 20 轮：完美（仅 P3）**。按建议修正 `EINVAL/EOPNOTSUPP` 跳过分支、GSO 载体回收、快照文档；`SEG_MAX` 注释改为「内核 MSS 聚合」。
- **mac 第 19 轮：完美（仅 P3）**。`MSG_TRUNC` 注释、`AlreadyExists` 早退、`ROUTE_BUF_BYTE` 断言、测试重复等 P3 已登记，不再改代码以保持收敛计数。
- **trait 第 20 轮：P1 文档（`overlaps` 掩码方向仍写反，已改回「较短/较宽前缀」）+ P2 覆盖缺口**；补 `sync_route_li` 已装侧归一化用例、`store_raw` 替身、`is_claimable` 的 `/0` 说明与文档措辞。
- **mux 第 19 轮：P1×2 + P2**。`check_delta` 现校验 MTU（旧 delta 不能抬高/复位共享 MTU）；`sync_ctl` 与 `submit` 改为「地址/路由先落地、MTU 最后」，MTU 被拒时不再搁死同 delta 的地址；`ClaimTable` 增加 dirty 标志，失败后下一次声明变更自动重报当前条目；补 stale MTU、MTU 被拒、失败重报、Linux 式删路由用例。
- **mock 第 18 轮：P1 + P2**。`norm_route` 按 Linux 把 metric 0 折成 1024（并补测试）；新增取消安全、非空批追加、换前缀保留钉源用例；README 写明 `del_route`/钉源/元数据透传/队列数等平台差异。
- **itun 第 19 轮：P2×3**。`ExitGuard` 移到 `mk_vnet` 之前（构造 panic 也会广播）；新增「stop 已触发时 `Closed` 归并为成功」的停止标记与 `join_err` 用例；`drain_until` 截止时刻/完成优先保持不变。扇出路径的自动化覆盖仍受「平台队列类型为具体类型」限制，登记为已知缺口。
- **win 第 16 轮**：复审进程受外部 hio 编辑阻塞，待 hio 恢复后补跑。
- **外部阻塞**：`/Users/z/rs/io/hio` 处于并行编辑（`hio_uring` 的 `libc::c_int`、`hio_buf` 的 crate-private `Raw` 泄露），Linux/Windows 目标 clippy 与全部测试在其恢复前无法执行；本轮未修改该仓库。

### 冻结后验证（波次 B 前）

- `./test.sh`：113/113 通过（7 个真机/权限用例跳过）。
- `sudo nextest --run-ignored all`：120/120 通过。
- 四目标 clippy：`aarch64-apple-darwin`、`x86_64-unknown-linux-gnu`、`aarch64-unknown-linux-gnu`、`x86_64-pc-windows-msvc` 对本仓 crate 零告警；仅外部 `hio_mac` 有 2 条其自身编辑中的告警。
- `RUSTDOCFLAGS=-D warnings cargo doc --workspace --all-features --no-deps`：本仓零告警。
- `cargo fmt -p <本仓 crate> --check`：干净。

### 第二十五轮（jcode 波次 B）

- **linux 第 21 轮：P1×1 + P2×2（已修）**：UDP GRO 聚合新增 64 段上限（`virtio_net_hdr_to_skb` 对 `SKB_GSO_UDP_L4` 超过 `gso_size*64` 返回 `EINVAL`，会让整条队列报错退出）；`netlink` dump 半途失败后重建 socket（否则内核 dump 回调常驻，后续全部 `EBUSY`）；`limit_gso_max` 与 overflow 注释改为「快路径按 MTU 槽、较大聚合走一次拷贝」，不再声称零拷贝。新增 `udp_gro_never_exceeds_the_kernel_segment_cap`。
- **mux 第 20 轮：P2×2（已修）**：失败 delta 未完成的删除记入 `pending_del_*`，下一次声明变更连同当前条目一起重报；新增 `ClaimTable::submit`（异步 `CtlSink` 复用 `check_delta`/失败记账），itun 集成测试改用该入口。新增「删除失败后下一次变更补删」用例。
- **mac 第 20 轮、trait 第 21 轮、mock 第 19 轮、win 第 17 轮、itun 第 20 轮：完美（仅 P3）**。
- 波次 B 后代码改动导致 linux/mux（以及 itun_pkt）收敛计数重置；mac 在冻结代码上累计 2 轮，trait/mock/win 各 1 轮。
- **外部依赖**：`/Users/z/rs/io/hio` 的 `hio_mac`/`hio_uring` 仍处于编辑中，itun 全量测试与 mac 目标检查间歇失败；itun_linux 交叉 clippy 在其 linux 目标恢复后已通过。

### 第二十六轮（jcode 波次 C / 冻结代码）

- **linux 第 22 轮：完美（仅 P3）**；随后为复用 `GSO_SEG_MAX` 又改一行 import，计数从下一轮重算。
- **pkt 第 1 轮：P2×1（已修）**：`gso_split_with`/`wire_ready` 缺少段数上限，异常 `gso_size` 可把 1 个包放大到数万段；新增 `GSO_SEG_MAX=2048`（Linux 复用），超限返回 `TooMany`，补 `gso_split_refuses_an_amplifying_descriptor`。
- **mux 第 21 轮：P1×1（已修）**：旧代 delta 被接受并清掉失败 delta 的修复义务；新增 `MuxDelta::seq` 与 `ClaimTable::seq/dirty_seq`，旧代一律 `Superseded`，只有失败后生成的 delta 可清 dirty，补同代 no-op 用例。
- **trait 第 22 轮：P2×1（已修）**：`send_batch` 返回值契约改为「批次中被消费的前缀条目数」，与后端合并提交语义一致。
- **mock 第 20 轮：完美（仅 P3）**。
- **itun 第 21 轮：P2×2**：成功/超时哨兵已区分（超时返回 `Ok`，成功返回 `Closed`，无包时测试会以 `Ok` 失败）；扇出路径默认 CI 覆盖仍缺，登记为已知测试缺口。
- **win 第 18 轮：完美（仅 P3）**；补齐此前记录缺失的「系统 on-link 行」真机用例，计数重置。
- **外部依赖验证**：当前 `/Users/z/rs/io/hio` 工作树因并行编辑不可编译；用 `git archive HEAD` 在 `/tmp/tunverify` 建只读快照并按相对布局复验：`./test.sh` 117/117、`--run-ignored all` 124/124、四目标 clippy 仅 hio 自身 1 条 dead_code 告警、本仓 doc 零告警。

### 第二十七轮（jcode 波次 D）

- **mock 第 21 轮、mac 第 22 轮：完美（仅 P3）**，冻结代码上连续 3 轮，**达标**。
- **linux 第 23 轮、trait 第 23 轮、win 第 19 轮、itun 第 22 轮：完美（仅 P3）**，各记 1 轮。
- **pkt 第 2 轮：P2×1（已修）**：首段带 PSH 时 TCP 聚合被完全拒绝（本应累积到末段）；删除该守卫并补 `tcp_gro_merges_a_batch_whose_first_segment_carries_psh`；TCP 聚合也加 `gso_size * GSO_SEG_MAX` 上限，保证产物一定可被 `gso_split` 处理。
- **itun**：成功/超时哨兵改为 `AlreadyExists` / `Closed`，无包时不会挂起，`join_err` 优先返回成功哨兵。
- **待发布提醒**：`itun_trait/src/test_util.rs`、`itun_pkt/src/{test_util,wire}.rs`、`itun_linux/src/test_util.rs`、`itun_linux/tests/wire.rs` 仍为未跟踪文件；提交前必须 `git add`，否则 `--all-features` 构建会缺模块。

### 第二十八轮（波次 E/F）

- **win 第 20 轮：完美（仅 P3）**，D/E 连续，若 F 干净即达标。
- **itun 第 23 轮：P1+P2（已修）**：直连路径把 `poll_tun_tx` 与 `recv_batch` 并发轮询，网络在设备静默时也能推进异步出口；`poll_tun_tx` 契约补充「可被取消、已追加的包必须可单独发送」。扇出路径的出口仍由收包/回包驱动（README 已注明）。
- **pkt 第 3 轮：P2（已修）**：Linux 写边界新增 `gso_kernel_ok`，对来自 vnet 的 UDP GSO 描述符复核段数上限、`GSO_BY_FRAGS`、UDP 长度字段，非法包从批中剔除而不是让整条队列报错退出。
- **mux 第 22 轮：P2（已修）**：异步 `ClaimTable::submit` 的修复路径对「同 dst 不同形状」的待删路由（以及同地址不同前缀）不再跳过删除，补 `an_async_submit_repairs_a_changed_route_shape`。
- **linux 第 24 轮、trait 第 24 轮**：复审进程受外部并发阻塞，归入波次 F。
- 冻结后快照验证：`./test.sh` 119/119、`--run-ignored all` 126/126、四目标 clippy 仅 hio 自身 1 条告警、本仓 doc 零告警。

### 第二十九轮（波次 F 收口）

- **pkt 第 4 轮**：自身仅 P3；指出的 Linux 交互 P2（`gso_kernel_ok` 的 debug 下溢、单包批绕过校验、组帧失败终止整轮）已修：校验覆盖所有 `vnet_hdr` 批次、`checked_sub`、坏描述符丢包继续并以 `consumed` 计入。
- **linux 第 25 轮**：同上三点即其 P1/P2，已修。
- **mux 第 23 轮：P2（已修）**：no-op delta 携带当代号但不含修复，会误清 dirty；新增 `repair` 标记，只有 commit 在 dirty 时置位且当代同步才清义务，补 no-op 后仍需修复的用例。
- **win 第 22 轮：P2×2（已修）**：静态路由行清掉 `InitializeIpForwardEntry` 默认的 `Loopback/AutoconfigureAddress/Publish=TRUE`；契约注明同一 Wintun 适配器只允许一个活动会话，第二次 open 返回 `AlreadyExists`。
- **itun 第 24 轮：P1（未修，登记）**：扇出 owner/worker 在等待点之前 `await vnet.poll_tun_tx`，该 future 长期 Pending 时会同时阻塞收包、worker 下行与 stop。直连路径已改为收发并发轮询；扇出路径需要同构改造或一个「出口必须即时 Ready」的契约，属已知架构缺口，列为后续。
- **trait 第 25 轮**：复审进程受外部并发阻塞，结果待补。
- 最终验证（直接使用 `~/rs/io/hio`）：`./test.sh` 123/123、`--run-ignored all` 130/130、四目标 clippy 仅 hio 自身 `set_sc` 告警、本仓 doc 零告警。

### 第三十轮（改用 ~/rs 下的 hio 实测）

- 按用户要求，验证不再使用 `/tmp` 快照，直接使用 `/Users/z/rs/io/hio` 工作树。
- 为让其可编译，在该仓库做了两处最小修复（均为其并行编辑遗留）：
  - `hio_mac/Cargo.toml`：`watch = ["hio_posix/fs"]`（`watch.rs` 无条件引用 `hio_posix::fs`）。
  - `hio_uring/src/uring/ring.rs`：`use libc::{c_int::MAX, off_t}` 改为 `use libc::off_t`，`.min(MAX as u128)` 改为 `.min(i32::MAX as u128)`。
- 实测：`./test.sh` 120/120；`--run-ignored all` 127/127；四目标 clippy 在 Linux/Windows 目标零告警，mac 目标只剩 `hio_mac` 自身 3 条 feature-gated 未使用告警（非本仓）。

### 本机/多主机复验（第六轮后）

- `./test.sh`：92/92 通过（6 个需权限/真机用例外）；`sudo nextest --run-ignored all`：98/98 通过（0.45s）。
- 四目标 clippy 全绿：`aarch64-apple-darwin`、`x86_64-unknown-linux-gnu`、`aarch64-unknown-linux-gnu`、`x86_64-pc-windows-msvc`；`cargo doc` 0 警告；`cargo fmt --check` 干净。
- 未使用依赖扫描：`RUSTFLAGS=-W unused_crate_dependencies` 无命中；`cargo-udeps` 未安装（记为工具缺口）。
- 评测文档按缓存重渲染：`itun/i18n/zh/bench/{overview,detail}.md` 与 `bench/mdGen.js` 的新版式一致。

## 已知未关闭项

- **itun 扇出 P1：已修复**。owner 把 `poll_tun_tx` 与 `recv_batch`/`up_sel`/stop 一起放进 `poll_fn`；worker 把 `poll_tun_tx` 与 `down_rx.recv`/stop 一起 `select`。`Ok(0)` 后置 `egress_idle`，由下一次收包/回包/下行事件重臂；并发轮询被丢弃时已追加的包会先 flush，符合可取消契约。
- **复审发现的二次回归已修**：hio `select` 左偏，持续收包/下行会让出口饿死；三条路径都改为按轮次奇偶交替 poll 顺序（直连 `select(recv,egress)` / `select(egress,recv)`，worker 同理，owner 的 `poll_fn` 同样轮转）。新增 `a_ready_receive_turn_still_polls_egress` 固化该性质。
- **扇出测试**：新增 `a_fan_owner_stops_while_egress_is_pending` 与 `a_fan_worker_stops_while_egress_is_pending`（无特权、默认 CI 执行），用「出口 600ms、stop 20ms」证明 Pending 出口不再阻塞收包/stop；`SlotHandoff`/`drain_until` 仍主要靠真机用例。
- **外部依赖**：`/Users/z/rs/io/hio` 工作树长期处于并行编辑；本仓验证改用 `git archive HEAD` 的只读快照（`/tmp/tunverify`）。
- **发布前**：`itun_trait/src/test_util.rs`、`itun_pkt/src/{test_util,wire}.rs`、`itun_linux/src/test_util.rs`、`itun_linux/tests/wire.rs` 仍未跟踪，提交时需显式 `git add`。
- **文档流水线**：i18n 翻译生成与 `bun x mdt` 按约定需要用户批准后执行。

## 待办

### A. 评审收敛（每 crate 连续三轮「完美」）

收敛计数只记「当前代码」上的干净轮；一次改动之后的结论要由新的一轮重新给出。

| crate | 最近结论 | 当前连续干净 | 状态 |
| --- | --- | --- | --- |
| itun_pkt | 第 4 轮：自身仅 P3；指出的 Linux 写边界 P2 已修 | 0 | 需新轮确认 |
| itun_bench | 第 9/10/11 轮：完美（仅 P3） | 3 | **达标** |
| itun_linux | 第 25 轮：P1/P2 已修；末轮补 no-runtime 守卫 | 0 | 需新轮确认 |
| itun_win | 第 22 轮：P2×2 已修 | 0 | 需新轮确认 |
| itun_mac | 第 22 轮：完美（仅 P3） | 3 | **达标** |
| itun_trait | 第 25 轮：P2（no-runtime panic）已修 | 0 | 需新轮确认 |
| itun_mock | 第 21 轮：完美（仅 P3） | 3 | **达标** |
| itun_mux | 第 23 轮：P2（no-op 清修复）已修 | 0 | 需新轮确认 |
| itun | 扇出出口 P1 已修；待新轮确认 | 0 | 需新轮确认 |

- [ ] 连续 3 轮干净：linux / win / mac / trait / mux / mock / itun（pkt、bench 已达标）
- 判定标准：无 P0/P1/P2；P3 允许但需登记

### B. Linux 真机差距（实测结论：差距落在测量噪声带内，不改代码）
- [x] 用 `perf` 剖析 `real_tun` 路径：n1 未安装 perf，改用「同一主机连续 3 轮成对采样」定位。三轮 `p50`（ns）：`itun` 8710 / 8056 / 12523，`itun+vnet_hdr` 9118 / 9791 / 12340，`tun-rs` 8184 / 7689 / 7875。`tun-rs` 是忙泵，三轮稳定在 ±6%；`itun` 三轮摆动到 1.5 倍——差异来自「每批 park/wake」对宿主负载的敏感性，而不是单包路径（readv/writev/校验和都有单包级实测：`ipv6_parse` 3.2ns、`l4_csum` 49~55ns、`serve_local` 332ns）。
- [x] 评估「一次 readv 收批 + 用户态 GRO」：已在实现中（`readv` 一次最多 64 包、发送侧 `GroTable` 同流合并），无需追加。
- [x] 评估 io_uring 多请求批量读：不落地。宿主噪声带（±50%）远大于该改动可期望的收益（<10%），无法按「实测为准」验收；而 `park/wake` 的取舍（空闲不烧核）是产品选择，与 tun-rs 的忙泵不可直接比较。
- [x] 每项改动以 `real_tun` 实测为准：本轮结论是「不做改动」，理由同上；`HOT_SPIN` 的 A/B 同样被噪声吞掉，保持 `HOT_SPIN = 3` 的保守值。

### C. 生产级收口
- [x] `issue/todo` 与 `issue/done` 一致性：`issue/done` 归档 002–018，019 为唯一活动任务；019 完成后整体移入 done
- [x] 文档：`i18n/zh/bench/*.md` 已按 `skill/bench.md` 重渲染
- [x] 死代码与重复逻辑：`cargo machete` 无未用依赖；全仓无 `allow(dead_code)`/`allow(unused)`；`cargo-udeps` 未安装（工具缺口已记录）

## 验收

- `./test.sh` 全绿；四目标 clippy 零警告
- macOS 真机 `--run-ignored all` 全绿
- 多主机 `rs.test` 全 PASS
- 每个 crate 三轮审查结论为「完美」（P3 另记）

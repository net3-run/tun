# 021: 架构收敛、接口收口、竞品评测与文档

## 目标

不再向下兼容。把已经演化多轮的实现收敛成一套：删除重复实现与死代码，收窄公开接口，尽可能复用 hio 基础设施，用真实竞品数据重画评测文档，并按 `skill/doc.md` 重写每个 crate 的中文文档。

开发由 `claude` 命令行在独立 worktree 完成，主代理只做设计、review、验收与合并。

## 分层与调用拓扑

```mermaid
graph TD
  subgraph 契约层
    T[itun_trait<br/>TunQueue / TunCtl / TunPkt / TunBatch / Vnet<br/>CtlCmd / CtlSink / Ipv6Cidr / Ipv6Route]
  end
  subgraph 包处理层
    P[itun_pkt<br/>PktBuf / PktPool / PktBatch<br/>IPv6 解析过滤 / 校验和 / GRO / GSO<br/>hio_buf 池]
  end
  subgraph 平台后端
    L[itun_linux<br/>multi-queue + vnet_hdr + netlink]
    M[itun_mac<br/>utun recvmsg_x/sendmsg_x + ioctl/PF_ROUTE]
    W[itun_win<br/>Wintun 环 + IOCP 等待包 + IP Helper]
    K[itun_mock<br/>无特权双端内存设备]
  end
  subgraph 共享网卡
    X[itun_mux<br/>ClaimTable 前缀互斥<br/>MuxRouter 流缓存分流]
  end
  subgraph 门面
    F[itun<br/>PlatCtl/PlatQueue 编译期别名<br/>CtlServer/CtlHandle<br/>runner: direct / fan / pinned<br/>stop: Ctrl+C]
  end
  subgraph 评测
    B[itun_bench<br/>pkt 套件 + serve_local + real_tun<br/>vs tun-rs]
  end
  T --> P
  P --> L
  P --> M
  P --> W
  P --> K
  P --> X
  L --> F
  M --> F
  W --> F
  K --> F
  X -.mux 特性.-> F
  F --> B
  X --> B
```

数据面：

```
内核 TUN
  -> backend recv_batch
  -> PktBatch(itun_pkt, hio_buf 块)
  -> runner turn
  -> Vnet::on_tun_rx
  -> Vnet::poll_tun_tx
  -> backend send_batch
  -> 内核 TUN
```

控制面：

```
Vnet 持有的 CtlHandle / 本核 TunCtl
  -> CtlCmd
  -> hio::chan mpmc
  -> 控制核 apply_cmd
  -> backend 增量缓存 + 系统调用（netlink / ioctl / PF_ROUTE / IP Helper）
```

单队列后端（mac / win）的扇出：

```
owner 核收包 -> PktMeta::flow_hash -> hio::chan spsc -> worker 核 Vnet
worker Vnet 回包 -> 上行环 -> owner 核 send_batch
```

运行期全部绑核，包路径没有 `dyn`、没有跨核锁、没有每包分配。

## 已确认的收敛点

### A. itun_trait / itun_pkt / itun_mux

1. `itun_pkt::gro` 内有私有 `FlowKey`，`itun_mux::router::flow` 又定义了一套公开的 `FlowKey` 和哈希。收成 `itun_pkt::FlowKey` 一处，mux 直接复用。
2. `gro/tcp.rs` 与 `gro/udp.rs` 的 IPv6 扩展头/端口/长度校验重复，抽到 `gro/mod.rs` 的共享解析函数。
3. `GroTable` 与 `FlowCache` 都是单核开放寻址表，但一个存包链、一个存 `NetId` + TTL。只在键与槽位数学确实同构时抽公共 helper，禁止为抽象而抽象。
4. 收窄 `itun_pkt` 的导出面：只保留后端运行时真正需要的校验和函数；测试专用构造放 `test-util`。删除无外部调用者的 `pub`。

### B. itun_linux / itun_mac / itun_win

1. 契约层新增后端共用的地址/路由快照缓存（`itun_trait::CtlCache`），集中处理「同地址换前缀」「按目的前缀去重」「删除后清快照」这些三后端各写一遍的逻辑，并在三个后端落地。
2. `set_mtu`、`block_byte`、`cfg_fits_block` 的几何校验统一走 `itun_pkt`，删除后端内重复的算术与常量。
3. 每个后端只保留本平台必然不同的部分：系统调用封装、报文编码、错误 errno 映射；其余下沉。
4. `test-util` 门控的导出只保留跨 crate 测试真正使用的项。
5. 能由 hio 提供的设施一律复用（`hio::watch`、`hio::chan`、`hio::sync`、`hio::time`、`hio_posix`），删除手写等价物。

### C. itun / itun_bench

1. `runner/direct.rs`、`runner/fan.rs` 里重复的「把 tx 批发空」「等待可写 / 等待收包」模式抽到 `runner/mod.rs`。
2. `pinned.rs` 的槽位与启停路径只保留一份；`run_pinned` 与 `run_pinned_with_stop` 不得各写一遍。
3. `itun_bench`：
   - 删除没有场景消费的参数与实现；
   - `cargo shear` 不得报未使用依赖（`serde` 用 `[package.metadata.cargo-shear]` 说明 `sonic_rs` 派生需要）；
   - 评测场景名与 `scene`/`imp` 字段保持不变，保证多主机缓存与指纹可比。
4. 门面公开接口只保留业务代码真正需要的：`serve_local`、`run_pinned`、`run_pinned_with_stop`、`CtlServer`、`CtlHandle`、`stop::ctrl_c`、`PlatCtl`、`PlatQueue`、`open_plat`、`Error`，以及按特性重导出的 `mux` / `mock` / `hot`。

### D. 评测与文档

1. 跑本机 `pkt + serve_local` 全量基准；`--real-tun` 无权限时保留缓存中的实机行。竞品为 `tun-rs`。
2. `bench/mdGen.js` 按 `skill/bench.md` 输出每个 crate 自己的片段：
   - `i18n/zh/bench.md`：概述（一句话总览 + 竞品/跨主机 SVG + 几何平均表）
   - `i18n/zh/bench/detail.md`：明细（按平台分组的场景表）
   - 被评测 crate：`itun`、`itun_pkt`、`itun_mux`、`itun_bench`；平台后端按本机 OS 过滤 `real_tun` 行。
3. 每个 crate 的 `i18n/zh/README.md` 按 `skill/doc.md` 重写：产品概述、评测概览、使用、接口、性能评测明细；评测片段用 `${ ./bench.md }` 与 `${ ./bench/detail.md }` 两个独立 include。
4. `Cargo.toml` 的 `readme = "README.md"` 保持不变；不生成 `README.md`，等用户翻译。
5. 不翻译英文，不写许可证/版本徽章以外的状态信息。

## 工作方式

- 每个任务在 `/tmp/worktree/tun-<id>` 的独立分支完成，提交后由主代理 review 并合并。
- 开发前读 `skill/rust.md`；文档任务另读 `skill/doc.md` 与 `skill/bench.md`。
- 完成后跑 `./sh/clippy.sh`、`./test.sh`；失败自行修复。
- 提交信息用英文 conventional commit。
- 开发小结写到 `/tmp/worktree/tun-<id>.md`，包含：改动文件、删除的重复/死代码、接口变化、测试与基准结果。

## 验收

- `cargo shear` 无未使用依赖。
- `./sh/clippy.sh` 零警告，`./test.sh` 全通过。
- 重复实现只剩平台不可共享的部分；公开接口无 `#[allow(dead_code)]` 兜底。
- 评测文档有竞品对比图与几何平均表，明细在文末。
- 每个 crate 的中文文档可直接交给翻译工具。

## 结果

### 已合入

- `786dd55 refactor(trait,pkt,mux)`：`FlowKey` 收为 `itun_pkt` 一处，GRO 的 TCP/UDP 准入与提交合并为 `can_merge`/`commit_merge`，`pkt[8..]` 与 `csum_off` 复用。GRO 两个文件减少 77 行，新增共享实现 85 行；mux 删除本地流键与独立哈希。
- `6ccf9bf refactor(backend)`：新增 `itun_trait::CtlCache`（地址/路由快照与身份规则），Linux、macOS、Windows、mock 四个后端共用；新增 `itun_pkt::block_cap` 统一队列几何；删除 `itun_mock` 未使用的 `log` 依赖与重复的 `ifreq`/排序/替换代码。
- `7c9272e refactor(itun,bench)`：`runner` 的发送排空、重试等待、偏置 select、egress 门控与空闲记账各收成一份；`pinned` 的控制核/普通核槽位与队列数校验收成一条路径；`itun_bench` 删除 `cmp` 专属的默认导入，`cargo shear` 清零。
- `5b5ae4d docs(bench)` + `a5caa74 docs(bench)`：每个被评测 crate 拆出 `i18n/zh/bench.md`（概述、跨主机/竞品 SVG、几何平均表）与 `i18n/zh/bench/detail.md`（按平台明细），README 用两个独立 include；SVG 已上传。
- `db99519 docs(zh)`：补 `CtlCache`、`FlowKey`、`block_cap`、`GSO_SEG_MAX`、协议常量与 `Result` 的接口说明，修正 `hot` 特性、mock 语义与平台后端过时描述。
- `19cfaef docs(bench)`：在负载较低的时段重跑本机基准并重渲染片段；`itun_mac` 指向私有常量的 intra-doc link 改为普通代码文本，`cargo doc --workspace --all-features` 不再有告警。
- `7d8fddb fix(trait,linux,mac)`：`CtlCache::addr` 只按地址取第一个形状，内核 dump 保留同地址的多前缀时会漏判精确形状；新增 `contains_addr` 走排序二分，Linux 的 `EEXIST` 与 macOS 的读回校验改用它，并补了重复前缀测试。
- `5d2243a fix(itun_win)`：`DeleteUnicastIpAddressEntry` 在当前 Windows 版本上对不存在的行返回 `ERROR_INVALID_PARAMETER` 而不是 not-found，重复删除无法收敛；删除前先用 `GetUnicastIpAddressEntry` 探测，缺失即忘掉缓存并成功返回，真实非法请求仍会报错。
- `65103e8 docs`：三个平台后端补齐「性能评测」与「性能评测明细」两章，`mdGen` 按 OS 生成竞品图与几何平均表；`itun_bench` 总览加入 tun-rs 对比图与表；变更 crate 的英文片段与根 `README.md` 已由 `i18n-site`、`mdt` 重生成。

### 验证

- `./test.sh`：126 通过，7 跳过。
- `./sh/clippy.sh`：零警告；`cargo shear`、`cargo machete`、`cargo unused` 均无问题。
- Linux 真机 `n1`：`rs.test -p itun_linux -H n1 -- --include-ignored` 通过（含 netlink/真实 TUN 用例）。
- Windows 编译：`cargo xwin check -p itun_win --target x86_64-pc-windows-msvc --all-features` 通过。
- Windows 真机 `winyx`：`rs.test -p itun_win -H winyx -- --include-ignored` 4/4 通过，含真实 Wintun 控制面与 UDP 回环。`winyx` 的 `~/.cargo/config.toml` 已停用 `tuna-sparse` 替换，改用官方 crates.io（备份 `config.toml.bak-20261201151832`），因此能取到 `hio_buf 0.1.5`。
- 文档：9 个 crate 的 `i18n/zh/README.md` 均按 `skill/doc.md` 校对；`itun`、`itun_pkt`、`itun_mux`、`itun_bench`、`itun_linux`、`itun_mac`、`itun_win` 都有独立的评测概述与文末明细 include，图表由 `bun itun_bench/bench/bench.js --render` 生成，`oxlint` 零告警。
- 本机基准（macOS/aarch64 M2 Max，指纹 `3c03a03f4120475c`）：`ipv6_parse` 1.2 ns、`l4_csum` 21.1/21.4 ns、`gro_tcp` 459 ns、`gso` 550 ns、`mux_cache_hit` 791 ns、`serve_local` 133.3 ns / 149.8 Gbps；渲染后的几何平均为包处理 80.82 Gbps、流缓存 22.39 Gbps、回环 47.79 Gbps。同一台机器在负载 7~9 时 `gro_tcp` 可漂到 1167 ns、`gso` 到 550 ns，单行微基准只作趋势参考，竞品结论仍用 5 台实机配对行。
- 竞品 `tun-rs`：5 台实机配对的几何平均加速比 1.00 倍；macOS `local` 1.52 倍、Linux `c2` 1.02 倍、`sea` 1.27 倍，Windows `winyx` 0.62 倍、Linux `n1` 0.81 倍，差距集中在 Windows Wintun 路径与部分 Linux 主机。

### 未完成与阻塞

- 非 `--all-features` 构建 `itun_mac` 仍会打印 12 条 `unreachable_pub`（test-util 导出在关闭特性时不可达），属于既有测试导出方式，正式评测与 `./test.sh` 均使用 `--all-features`，未在本轮改动。
- 未发现必须修改 `hio` 的缺口；`itun` 已复用 `hio::watch`、`hio::chan`、`hio::sync`、`hio::time`、`hio::signal`、`hio::run_each` 与 `hio_buf`。mock 的本地队列仍用 `VecDeque + Notify`，因为需要按队列长度做背压与批量唤醒，`hio::chan` 门面没有直接对应的本地多生产者队列封装。

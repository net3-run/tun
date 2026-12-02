# 006 实现 `itun_mock` 确定性内存虚拟网卡对（免特权测试与 Miri 支持）

目标包: `itun_mock`
目标文件: `itun_mock/src/{lib.rs, error.rs}`, `itun_mock/tests/main.rs`
前置依赖: `002`, `004`

## 一、背景与动机

真实 TUN 设备在各操作系统均依赖内核驱动与管理员权限。参考 `../../io/hio/mock`，本包提供免特权、确定性且兼容 Miri 的内存模拟虚拟网卡对 `MockTunPair`，支持多队列 RSS（按 IPv6 流哈希分队列）、`FilterCfg` 过滤、动态 IPv6 地址/路由表（含 `SyncAddrList`/`SyncRouteList`）、MTU 校验与背压通知。

## 二、核心设计与规范要求

1. `MockTunCtl`（实现 `itun_trait::TunCtl`）：
   - 维护 `name`、`if_idx`、`mtu`、`addr_li: Vec<Ipv6Cidr>`、`route_li: Vec<Ipv6Route>`，支持幂等增删与 `SyncAddrList`/`SyncRouteList`，并校验 `mtu >= 1280`。
2. `MockTunQueue` 与 `MockTunPair`：
   - 创建成对连接的 `side_a` 与 `side_b`，支持多队列（`queue_cnt >= 1`）。
   - 按 `FilterCfg::from_cfg(&cfg)` 在收发边界过滤非 IPv6 / `fe80::/10` / `ff00::/8`；按 IPv6 五元组或流标签哈希（`ihash`）分发到对端对应队列，通过 `hio::sync::Notify` 唤醒接收任务。
   - 单核内基于 `Rc<RefCell<...>>` 与 `itun_pkt::PktPool`，不引入 `Arc` / `Mutex` / `Atomic*`。

## 三、相对参考路径

- `./skill/rust.md`
- `../../io/hio/mock/src/lib.rs`
- `../../io/hio/sync/src/lib.rs`

## 四、验收标准与执行命令

1. `itun_mock/tests/main.rs` 验证多队列 RSS 分发、双向 IPv6 收发、噪声包过滤、MTU 边界与动态地址/路由同步。
2. `./sh/clippy.sh -p itun_mock` 零警告通过。
3. `cargo nextest run -p itun_mock --all-features` 全部通过。

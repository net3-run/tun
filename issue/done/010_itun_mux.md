# 010 实现 `itun_mux` 多虚拟网络共享网卡的 IPv6 前缀声明与零锁分流器

目标包: `itun_mux`
目标文件: `itun_mux/src/{lib.rs, error.rs, claim.rs, router.rs}`, `itun_mux/tests/main.rs`
前置依赖: `002`, `004`

## 一、背景与动机

参考 `../easytier/easytier/src/instance/shared_virtual_nic/`，当宿主机同时挂载多个独立虚拟网络并共享同一张虚拟网卡时，需要在网卡上层提供：
1. 多 `NetId` 间 CIDR 不重叠校验，以及向 `TunCtl` 下发的最小增量同步。
2. 零锁双向隔离路由分流器：下行（RX）按目的/源归属精确路由到目标 `NetId` 并打标 `PktMeta::net_id`；上行（TX）严格校验目的 IP 归属该 `NetId` 本地虚拟 IPv6，防止跨网串包，热路径零锁、零原子操作、零堆分配。

## 二、核心设计与规范要求

1. `claim.rs`（声明表与增量控制）：
   - `MuxClaim`：网络声明的 `addr_li: Vec<Ipv6Cidr>`、`route_li: Vec<Ipv6Route>`、`mtu: Option<u32>`。
   - `MuxDelta`：`add_addr_li`、`del_addr_li`、`add_route_li`、`del_route_li`、`effective_mtu: Option<u32>`。
   - `ClaimTable`：
     - `upsert(&mut self, net: NetId, claim: MuxClaim) -> Result<MuxDelta>`：校验与其余 `NetId` 地址/路由无 CIDR 重叠（冲突返回 `TunError::Conflict`），原子更新并算出最小 `MuxDelta`。
     - 增量辅助：`add_addr`、`del_addr`、`add_route`、`del_route`、`remove(net)`、`sync_ctl<C: TunCtl>`。
2. `router.rs`（零锁双向分流器与流亲和缓存）：
   - `MuxRouter`：
     - 维护按 `prefix_len` 降序排列的紧凑路由表 `(net_u128, mask_u128, prefix_len, net_id)` 与各 `NetId` 本地声明前缀表。
     - `FlowCache`：基于 `ihash::HashMap<FlowKey, (NetId, u64)>`（`coarsetime` 秒级时间戳）做有界缓存（上限 `4096`，超限按过期/时钟淘汰）。
     - `dispatch_rx(&mut self, rx: &mut PktBatch, out: &mut impl FnMut(NetId, PktBuf))`：单包查 `FlowCache` 或最长前缀匹配确定 `NetId` -> 校验源 IP 属于该 `NetId` 的本地声明地址 -> 设置 `pkt.meta.net_id = net_id` 并投递。
     - `collect_tx(&mut self, net: NetId, tx: &mut PktBatch, nic_out: &mut PktBatch)`：校验包的 `dst` 属于该 `NetId` 已声明的本地虚拟 IPv6 后并入 `nic_out`。

## 三、相对参考路径

- `./skill/rust.md`
- `../easytier/easytier/src/instance/shared_virtual_nic.rs`
- `../easytier/easytier/src/instance/shared_virtual_nic/ifcfg.rs`
- `../easytier/easytier/src/instance/shared_virtual_nic/dispatcher.rs`

## 四、验收标准与执行命令

1. `itun_mux/tests/main.rs` 验证多网重叠冲突（`Conflict`）、动态增删虚拟 IPv6 与路由产生精准 `MuxDelta` 并同步至 `MockTunCtl`、最长前缀匹配、流亲和缓存、RX 源 IP 校验与 TX 跨网隔离。
2. `./sh/clippy.sh -p itun_mux` 零警告通过（禁止 `Arc`/`Mutex`/`std::collections::HashMap`）。
3. `cargo nextest run -p itun_mux --all-features` 全部通过。

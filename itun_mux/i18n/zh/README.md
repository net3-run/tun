# itun_mux

让多个独立虚拟网络复用同一块 TUN 设备。

控制面先证明各网络的地址与路由前缀互不重叠，再把每次变更压成最小增量；数据面按目的地址最长前缀匹配分流，并用有界流缓存把已验证的流向固定在对应网络。

适用于在同一宿主上运行多个覆盖网络、又希望所有流量共享一条虚拟网卡和一套绑核收发循环的场景。

## 性能评测

${ ./bench.md }

## 核心能力

### 互斥声明

`MuxClaim` 描述一个网络要占用的本地地址、路由和 MTU。两侧列表都按集合处理：排序、去重后再比较，调用方给出的顺序不影响增量。

同一声明内同一地址只保留最宽前缀，同一目的前缀只保留最低 metric；这与内核最终保留的条目一致。

`ClaimTable::upsert` 先做全部校验，再一次性提交：

- 地址必须可声明；链路本地、组播、回环与未指定地址返回 `NotSupported`。
- 路由的首选源必须属于本网络的地址，否则返回 `Conflict`。内核会在地址消失时解开路由的首选源，别的网络移除该地址会让这份声明永久领先于设备，且没有后续增量能修复。
- 新声明与其余网络的地址、路由前缀都不得重叠，否则返回 `Conflict`；被拒绝的声明不会半落地。

地址换前缀会连同钉住它的路由一起重写，使首选源在地址装回后恢复；地址被永久移除时，该网络钉住它的路由会清掉首选源。

### 最小增量与失败修复

`MuxDelta` 只携带真正变化的条目：增删地址、增删路由、新的最小 MTU，或“最后一个声明 MTU 的网络已离开”的标记。

`ClaimTable::sync_ctl` 把增量回放到同步设备句柄，第三个参数是设备打开时的 MTU：最后一个声明 MTU 的网络离开时用它复原。

- 回放前先校验增量仍对应当前表，包括共享 MTU。期间又有新声明产生过增量时，旧增量返回 `Superseded`，不会把设备推回旧状态。
- 地址与路由先落地，MTU 最后下发；设备拒绝某个 MTU 时不会连带搁死同一增量的地址与路由。
- 删除先于添加，地址不会短暂出现两次；设备已匹配的条目跳过，因此重放同一增量是幂等的。
- 删除地址会清掉钉住路由的首选源，所以路由快照在地址阶段之后读取，随后的添加才能重写该行。

任意一步失败都会把表标记为待修复。下一次声明变更会重报当前全部条目，并补上失败增量未完成的删除；否则已摘除网络的地址或路由会永久留在设备上。

`ClaimTable::submit` 通过异步 `CtlSink` 提交，复用同一套新鲜度校验与失败记账。`MuxDelta::submit` 是没有表可用的裸提交入口：它无法比较设备快照或校验增量是否仍为当前，只适用于拿不到 `ClaimTable` 的地方。

### 零锁分流

`MuxRouter` 按前缀长度建立哈希桶，从最长前缀向最短查询；同一条流的源地址若不在目的前缀内，还必须属于匹配到的网络。

收发路径都不取锁、不碰原子变量、不做逐包堆分配，也不经过中间暂存批：

- `dispatch_rx` 按目的地址选择网络，校验源地址归属，写入 `PktMeta::net_id`，再按原顺序交给回调。
- `collect_tx` 只校验目的地址属于发送网络。虚拟网络是持有设备句柄的同进程代码，源地址欺骗不是这一层能守的边界；只查目的也允许网络合法地使用链路本地源地址。

`FlowCache` 以 `itun_pkt::FlowKey` 的地址对为键，用 `addr_hash` 选组，采用 4 路组相联，固定上限 `FLOW_CACHE_LIMIT`（4096 条），条目在 `FLOW_TTL_SEC`（180 秒）未使用后过期。类型由 `itun_pkt` 定义，`itun_mux` 不再导出同名类型。整表清空通过世代号在常数时间内完成，不触碰堆。

前缀列表未变的热更（例如只调整 MTU）保留流缓存；任何前缀变化都会清空缓存，因为缓存中的网络可能已不再拥有钉住它的目的地址。

### 门面

`Mux` 同时持有 `ClaimTable` 与 `MuxRouter`。一次声明变更会同时更新控制表、路由前缀与增量，避免只更新表而忘记路由，导致流量继续投给已摘除的网络。

两个对象也保持可独立使用：需要从不同核驱动控制面与数据面时，直接组合 `ClaimTable` 与 `MuxRouter` 即可。

## 使用

下面的流程与 `examples/claim_router.rs` 一致：声明两个不重叠的前缀，校验冲突声明被拒绝，再把包按目的前缀交给对应网络。

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// 构造一个 IPv6/UDP 包；分流只读取地址，不校验传输层校验和。
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} 地址 +{} 路由；net_b +{} 地址 +{} 路由；生效 MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // 一个地址或路由只能属于一个网络，重叠声明在落地前就被拒绝。
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("路由到 {net:?}，负载 {} 字节", pkt.payload().len());
  });
  Ok(())
}
```

把增量落到设备时，使用同步句柄：

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // 第三个参数是设备打开时的 MTU，最后一个 MTU 声明离开时用它复原。
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## 接口

### `ClaimTable::upsert`

替换一个网络的完整声明并返回最小增量。校验失败时表与设备都不变。

### `ClaimTable::add_addr` / `del_addr`

在现有声明上增删一个地址并返回增量。地址已在声明中或已不存在时返回空增量，不产生系统调用。

### `ClaimTable::add_route` / `del_route`

在现有声明上增删一条路由并返回增量。路由先按网络地址归一化，再参与比较。

### `ClaimTable::remove`

摘除一个网络，返回它释放的全部地址与路由。

### `ClaimTable::claim` / `effective_mtu`

读取某网络的当前声明，以及所有已挂载网络声明的最小 MTU。

### `ClaimTable::sync_ctl`

把增量回放到 `TunCtl`。先检查新鲜度，失败时记录待修复状态；MTU 最后下发。

### `ClaimTable::submit`

把增量通过 `CtlSink` 异步提交，校验与失败记账同 `sync_ctl`。

### `MuxDelta::is_empty`

判断增量是否不包含任何设备操作。

### `MuxDelta::submit`

在没有 `ClaimTable` 时直接提交增量：先删除、再添加、最后 MTU。无法校验新鲜度，重复提交只依赖设备操作的幂等性收敛。

### `MuxRouter::upsert`

安装或替换一个网络拥有的目的前缀。前缀列表归一化后比较；只有列表变化才重建桶并清空流缓存。

### `MuxRouter::remove`

摘除网络并清空钉住的流。

### `MuxRouter::dispatch_rx`

按目的地址最长前缀匹配，校验源地址归属，写入 `net_id` 后交给回调。不匹配或源不属于该网络的包被丢弃。

### `MuxRouter::collect_tx`

把目的地址属于 `net` 的包合并到网卡输出批，写入 `net_id`；其余包丢弃。

### `MuxRouter::flow_len`

返回当前钉住的流数量，用于观察缓存抖动。

### `FlowCache::get` / `insert`

公开的缓存查询与写入接口，键类型来自 `itun_pkt`：

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // 只含地址对的键；其余字段是 itun_pkt 的内部实现。
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` 不刷新时间戳，`insert` 在组满时覆盖过期项或最旧项。

### `Mux`

`new`、`upsert`、`remove`、`router_mut`。`upsert` 同时更新声明表与路由前缀；被拒绝时两半都不动。

## 依赖

- [itun_trait](https://crates.io/crates/itun_trait)：地址、路由、`TunCtl`、`CtlSink` 与 `NetId`。
- [itun_pkt](https://crates.io/crates/itun_pkt)：IPv6 解析、包批与流缓存键 `FlowKey`。
- [ihash](https://crates.io/crates/ihash)：前缀表与流缓存哈希。
- [coarsetime](https://crates.io/crates/coarsetime)：流缓存的粗粒度时钟。

## 性能评测明细

${ ./bench/detail.md }

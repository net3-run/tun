# itun_pkt

面向纯 IPv6 虚拟网卡的包池、头部解析、噪声过滤、校验和与 GRO/GSO 引擎。

平台后端用它承载收发包，虚拟网络用它实现封装与分段；两侧共享同一套缓冲几何，避免在热路径上搬移或清零负载。

基于 [hio_buf](https://crates.io/crates/hio_buf) 的单核内存池，按页对齐块分档分配。

## 性能评测

${ ./bench.md }

## 核心能力

### 缓冲区按需初始化

`PktPool::alloc_one` 将头部预留、负载容量和尾部预留相加，用 `hio_buf::SizeClass::for_size` 选择能容纳整包的最小块，起步为 2 KiB。总量为零、计算溢出或超出最大块时返回 `TunError::NoSpace`。

`PktBuf` 记录负载起点、长度和已初始化区间 `init_lo..init_hi`。新块不清零，只有 API 必须把未初始化字节暴露为 `&[u8]` 时才补齐对应边界，所以收包路径可以完全不产生清零流量。

头部与尾部预留都是指针偏移：`push_head` / `pull_head`、`push_tail` / `pull_tail` 的编辑不搬移负载，`spare_head_mut` 与 `spare_tail_mut` 在提交前直接写入预留区。

默认头部预留 128 字节、尾部预留 32 字节，一批预分配 64 个槽位。`block_byte` 返回给定几何落入的池块大小，`block_cap` 返回同一块在扣除头尾预留后的负载容量，`cfg_fits_block` 判断收包几何能否装进最大池块（含 IPv6 定长头），`max_block_byte` 给出池块上限。

### 解析与过滤

`Ipv6View::parse` 对定长 IPv6 头做一次边界检查，并按头中声明的负载长度截取视图；版本不是 6 或声明长度超出缓冲区时返回 `None`。

`flow_hash` 只哈希不随单个包变化的字段：流标签、源/目的地址、下一头部，以及紧接定长头的 TCP/UDP/SCTP 端口。负载长度、流量类别与跳数不参与，因此同一条流的不同大小数据包落在同一队列。

端口读取要求传输层头紧接定长头；带扩展头时 `src_port` 与 `dst_port` 返回 `None`，不做头部游走。

`should_keep` 只按目的地址过滤，因为目的地址决定包是否发给本机。`FilterCfg::strict` 同时丢弃 `fe80::/10` 与 `ff00::/8`；非 IPv6 包始终丢弃。

### 流身份

`FlowKey` 是 GRO 与 mux 共用的流身份。`FlowKey::new(src, dst)` 以两个 `u128` 地址构造只含地址对的键，`addr_hash` 返回地址对的哈希，mux 流缓存用它选组。字段属于内部实现，不进入公开接口。

### 校验和

校验和实现按 RFC 1071 以原生端序 32 位字在 8 条并行 `u64` 累加通道上求和，再折叠成 16 位，避免长依赖链并便于自动向量化。

- `inet_csum` 把一段字节累加进调用方给的初始和。
- `ipv6_pseudo_sum` 累加 IPv6 伪首部；`compute_partial_csum` 返回卸载设备可直接续算的部分和。
- `fill_l4_csum` 接受定长 IPv6 的 TCP/UDP 包，原地清零校验和字段并写入完整值；头部被截断、长度字段自相矛盾或协议不支持时返回 `false` 且不改动包。
- 计算结果为 0 时写 `0xffff`，避免对端把零字段解释为“未启用校验和”。

### 接收聚合

`GroTable::coalesce` 在一个批内按六元组（含 `NetId`）线性合并同流分段，保留存活包的原始顺序，返回被合并掉的数量。

只合并带数据的 TCP ACK 段；握手、拆链与带其他标志的段不参与。UDP 默认不合并，`coalesce_with(batch, true)` 才启用，供已协商 UDP 分段卸载的发送路径使用。

聚合遵守 IPv6 16 位负载长度上限与池块上限：超限时当前聚合结束，后续分段成为新的聚合头。每个被修改的聚合只在批次结束时重算一次传输层校验和，未修改的包保持原校验和。

`UDP_GSO_SEG_MAX` 是内核在单个 UDP GSO 超级包中接受的分段上限（旧内核为 64），发送侧聚合不应越过它。

### 发送分段

`gso_split` 把一个 TCP/UDP 超级包按 `PktMeta::gso_size` 切分并追加到输出批，最后一段取剩余字节；每段继承源包的 `net_id` 与 `flow_hash`，并清除 GSO 描述符。`gso_split_with` 允许指定每段的头尾预留，供队列兑现自己的几何承诺。

`GSO_SEG_MAX` 限制一次展开的分段数，避免极小 `gso_size` 把一个包放大成数万次分配。零负载超级包仍生成一个普通包。TCP 分段会递增序列号，并只在最后一段保留 `FIN`/`PSH`；首段保留 `CWR`。

分段失败时，已经追加到输出批的前导段仍然存在，调用方必须回滚或丢弃该批，不能把半成品上线。

`wire_ready` 把整批改写成无卸载设备可直接发送的形态：超级包按原顺序替换为分段，待补校验和就地完成。无法改写的包从批中移除，而不是让整轮失败，因为剩下每个包都必须能原样上线。批里没有卸载包时只做一次描述符检查，不触碰数据。

### 测试工具

`test-util` 特性提供校验和正确的 `udp6`、`udp6_flow`、`tcp6` 构包器，以及交换地址与端口并重算校验和的 `echo_swap`，供测试、示例和基准套件共享。

## 使用

下面的流程与 `examples/pkt_pool.rs` 一致：从池分配一个包，写入 IPv6/UDP 负载，解析头部，再补齐校验和。

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("不是 IPv6 包")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // 校验和字段原本为零，fill_l4_csum 会原地补全。
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("校验和计算失败".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## 接口

### `PktPool::alloc_one`

按 `headroom + tailroom + cap` 选最小可用尺寸档并分配一个空包。三者全为零、加法溢出或没有档位能容纳时返回 `NoSpace`。尺寸档可能大于请求，余量并入尾部预留。

### `PktBuf::rx_buf_mut`

返回从 `head - prefix` 到块尾的可写窗口，字节保持“可能未初始化”状态。后端把内核读指针直接放进这个窗口，不先清零。

### `PktBuf::commit_rx`

接收调用返回后，把实际写入的 `total` 字节提交为负载，并把起点前移 `prefix`。这是 `unsafe` 方法：返回 `true` 时，内核必须已经初始化该窗口的前 `total` 字节。

### `PktBuf::put_payload`

把一段字节追加载负载尾部，直接写目标区而不预先清零。空间不足返回 `false`，包保持不变。

### `PktBatch`

`new` 预分配一批槽位，`with_capacity` 自定义容量；`drain` 与 `drain_prefix` 保留底层向量并清空元素；`retain` 原地保留符合条件的包。批同时实现 `TunBatch`，因此 `alloc_one` 可直接从所属池分配。

### `Ipv6View::parse`

解析定长 IPv6 头并校验声明负载长度。返回的视图借用包的前缀，后续读写应尽早结束借用。

### `Ipv6View::should_keep`

按目的地址判断是否保留。与独立的 `should_keep(pkt, cfg)` 等价，后者只是解析加判断的组合。

### `Ipv6View::flow_hash`

返回流哈希，用于选队列和保持流亲和。扩展头不会报错，只是端口部分按不可读处理。

### `FlowKey`

GRO 与 mux 共用的流身份。`FlowKey::new(src, dst)` 以两个 `u128` 地址构造只含地址对的键，`addr_hash` 返回地址对的哈希，供 mux 流缓存分桶。字段是内部实现，不属于公开接口。

### `fill_l4_csum`

为定长 IPv6 的 TCP/UDP 包补全校验和。只接受本 crate 能完整解码的传输层头；其他协议或畸形包返回 `false`。

### `GroTable::coalesce`

原地聚合并返回合并数量。`coalesce_with(batch, udp)` 控制是否合并 UDP；未协商 UDP 分段卸载的发送路径应传 `false`。

### `gso_split` / `gso_split_with`

按描述符切分超级包并追加到输出批。默认使用 128/32 字节预留；队列承诺其他几何时用 `gso_split_with`。

### `GSO_SEG_MAX`

单次 `gso_split` 展开的分段上限，固定为 2048。

### `wire_ready`

把批中所有带 GSO 或待补校验和的包改写为可直接上线的普通包。没有卸载包时开销只有每包一次描述符检查。

### 校验和辅助函数

- `inet_csum(data, initial)`：把一段字节按 RFC 1071 累加进调用方的 64 位初始和。
- `csum_fold(acc)`：把 64 位累加器折叠成 16 位一的补码和。
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`：IPv6 伪首部的部分和。
- `compute_partial_csum(...)`：返回卸载设备可直接续算的校验和种子。

### 协议常量

`IPV6_HDR_LEN` 为 40；`PROTO_TCP`、`PROTO_UDP`、`PROTO_ICMPV6` 分别是 6、17、58，供构包与解析判断使用。

### 几何与过滤辅助函数

- `block_byte(headroom, tailroom, mtu)`：返回该几何落入的池块字节数，装不下时返回 `None`。
- `block_cap(headroom, tailroom, mtu)`：返回该池块扣除头尾预留后的负载容量，装不下时返回 `None`。
- `cfg_fits_block(headroom, tailroom, mtu)`：判断收包几何能否装进最大池块，已计入 IPv6 定长头。
- `max_block_byte()`：池块上限。
- `should_keep(pkt, cfg)`：解析并判断一个包是否应保留；`FilterCfg::strict()` 丢弃链路本地与组播目的地址。

### 测试构包器

`test-util` 特性导出 `udp6`、`udp6_flow`、`tcp6` 与 `echo_swap`。它们生成校验和正确的包，供测试、示例与基准套件复用，不进入发布构建。

## 依赖

- [itun_trait](https://crates.io/crates/itun_trait)：包与批的契约、`PktMeta` 与 `TunError`。
- [hio_buf](https://crates.io/crates/hio_buf)：页对齐块池与尺寸分档。
- [ihash](https://crates.io/crates/ihash)：流哈希。

## 性能评测明细

${ ./bench/detail.md }

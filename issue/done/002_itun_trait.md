# 002 定义 `itun_trait` 纯契约层（IPv6 网卡设备、零拷贝头尾缓冲与异步虚拟网特征）

目标包: `itun_trait`
目标文件: `itun_trait/src/{lib.rs, error.rs, addr.rs, cfg.rs, pkt.rs, ctl.rs, vnet.rs, queue.rs}`, `itun_trait/tests/main.rs`
前置依赖: 无

## 一、背景与动机

`itun` 专注做高性能跨平台 IPv6 虚拟网卡设备，不关心底层传输网络（Yggdrasil、Mycelium、QUIC 等）的寻址细节，只需提供极简、零拷贝、可动态控制多 IPv6 的接入契约：
- 全部异步接口采用 Rust 2024 原生 RPITIT（`-> impl Future<Output = ...> + use<...>`），不使用 `async-trait`、`dyn` 或 `+ Send` 约束，完美契合 `hio` 的 `!Send` 每核线程模型。
- 为下游提供对称的 `headroom` 与 `tailroom` 原位加解封装/AEAD 预留能力，以及异步控制句柄 `CtlSink`。

## 二、核心设计与规范要求

1. `error.rs`：定义 `TunError`（可同时导出 `Error` 别名）与 `Result<T>`，包含 `InvalidCidr`、`InvalidMtu`、`InvalidName`、`NoSpace`、`NotSupported`、`PermissionDenied`、`AlreadyExists`、`NotFound`、`Closed`、`Conflict` 及 `#[error(transparent)] Io(#[from] std::io::Error)`。
2. `addr.rs`（纯 IPv6 地址与路由类型）：
   - `NetId(pub u32)`：`Copy + Clone + Eq + PartialEq + Hash + Ord + PartialOrd + Debug + Default`，标识共享同一虚拟网卡的独立上层虚拟网络。
   - `Ipv6Cidr`：`Copy + Clone + Eq + PartialEq + Hash + Ord + PartialOrd + Debug + Display`，字段 `addr: Ipv6Addr`、`prefix: u8`（`<= 128`）。提供 `new(addr, prefix) -> Result<Self>`、`host(addr) -> Self`、`addr(&self) -> Ipv6Addr`、`prefix(&self) -> u8`、`mask_u128(&self) -> u128`、`net_u128(&self) -> u128`、`network(&self) -> Self`、`contains(&self, ip: Ipv6Addr) -> bool`、`overlaps(&self, other: &Self) -> bool`、`contains_cidr(&self, other: &Self) -> bool`、`FromStr`。
   - `Ipv6Route`：`Copy + Clone + Eq + PartialEq + Hash + Ord + PartialOrd + Debug`，字段 `dst: Ipv6Cidr`、`pref_src: Option<Ipv6Addr>`、`metric: u32`。
3. `cfg.rs`：
   - `TunCfg`：`name: String`（空字符串由系统自动分配）、`mtu: u32`（默认 `1500`，校验 `>= 1280`）、`queue_cnt: u16`（默认 `1`）、`vnet_hdr: bool`（默认 `true`）、`headroom: u16`（默认 `128`）、`tailroom: u16`（默认 `32`）、`drop_link_local: bool`（默认 `true`，拦截 `fe80::/10`）、`drop_multicast: bool`（默认 `true`，拦截 `ff00::/8`）；非 IPv6 包默认始终丢弃。提供链式 builder 与 `validate(&self) -> Result<()>`。
4. `pkt.rs`（16 字节包元信息与头尾零拷贝缓冲特征）：
   - `GsoKind`（`#[repr(u8)]`：`None = 0`, `TcpV6 = 1`, `UdpV6 = 2`）。
   - `PktMeta`（`#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]`），编译期断言大小不超过 16 字节（`const _: () = assert!(size_of::<PktMeta>() <= 16);`）：
     - `pub flow_hash: u32`
     - `pub net_id: NetId`
     - `pub gso_size: u16`
     - `pub csum_start: u16`
     - `pub csum_offset: u16`
     - `pub gso_kind: GsoKind`
     - `pub needs_csum: bool`
   - `TunPkt` trait（对称的 headroom + tailroom 零 `memmove` 操作）：
     - `payload(&self) -> &[u8]`、`payload_mut(&mut self) -> &mut [u8]`
     - `meta(&self) -> PktMeta`、`set_meta(&mut self, meta: PktMeta)`
     - `headroom(&self) -> usize`、`tailroom(&self) -> usize`
     - `push_head(&mut self, n: usize) -> bool`、`pull_head(&mut self, n: usize) -> bool`、`spare_head_mut(&mut self, n: usize) -> Option<&mut [u8]>`
     - `push_tail(&mut self, n: usize) -> bool`、`pull_tail(&mut self, n: usize) -> bool`、`spare_tail_mut(&mut self, n: usize) -> Option<&mut [u8]>`
     - `set_payload_len(&mut self, len: usize) -> bool`、`raw_buf_mut(&mut self) -> &mut [u8]`
   - `TunBatch` trait：`type Pkt: TunPkt;`、`len`、`is_empty`、`clear`、`push`、`pop`、`slice`、`slice_mut`、`drain_into`、`alloc_one(&mut self, headroom: usize, tailroom: usize, cap: usize) -> Result<Self::Pkt>`。
5. `ctl.rs`：
   - `CtlCmd` 枚举：`SetMtu(u32)`、`AddAddr(Ipv6Cidr)`、`DelAddr(Ipv6Cidr)`、`SyncAddrList(Vec<Ipv6Cidr>)`、`AddRoute(Ipv6Route)`、`DelRoute(Ipv6Route)`、`SyncRouteList(Vec<Ipv6Route>)`。
   - `TunCtl` trait：`name`、`if_idx`、`mtu`、`set_mtu`、`add_addr`、`del_addr`、`addr_li`、`add_route`、`del_route`、`apply_cmd`、`sync_addr_li`（默认增量差集同步）。
   - `CtlSink` trait：RPITIT `fn submit<'a>(&'a self, cmd: CtlCmd) -> impl Future<Output = Result<()>> + use<'a, Self>;` 及默认异步快捷方法 `set_mtu`、`add_addr`、`del_addr`、`sync_addr_li`、`add_route`、`del_route`、`sync_route_li`。同时提供零大小空实现 `NoopCtl`。
6. `queue.rs`：
   - `TunQueue` trait：`queue_idx(&self) -> u16`、RPITIT `recv_batch` 与 `send_batch`。
7. `vnet.rs`（下游虚拟网络接入特征）：
   - `VnetSpec`：`headroom: u16`、`tailroom: u16`、`mtu: u32`。
   - `Vnet<B: TunBatch, C: CtlSink>` trait：
     - `fn spec(&self) -> VnetSpec`（带默认实现）
     - `fn on_attach<'a>(&'a mut self, ctl: &'a C) -> impl Future<Output = Result<()>> + use<'a, Self, B, C>`（默认 `ready(Ok(()))`）
     - `fn on_tun_rx<'a>(&'a mut self, batch: &'a mut B, ctl: &'a C) -> impl Future<Output = Result<()>> + use<'a, Self, B, C>`
     - `fn poll_tun_tx<'a>(&'a mut self, batch: &'a mut B, ctl: &'a C) -> impl Future<Output = Result<usize>> + use<'a, Self, B, C>`
     - `fn on_detach<'a>(&'a mut self, ctl: &'a C) -> impl Future<Output = Result<()>> + use<'a, Self, B, C>`（默认 `ready(Ok(()))`）
8. 严格遵循 `./skill/rust.md`（无英文复数，多值用 `_li`，集合枚举变体用 `XxxList`，注释用英文，无 `dyn`）。

## 三、相对参考路径

- `./skill/rust.md`
- `../../io/hio/trait/src/lib.rs`
- `../../io/hio/trait/src/driver.rs`
- `../easytier/easytier/src/instance/shared_virtual_nic/ifcfg.rs`

## 四、验收标准与执行命令

1. `itun_trait/tests/main.rs` 覆盖 `Ipv6Cidr`（`0` / `64` / `128` / 非法 `129`、重叠与包含）、`PktMeta` 16 字节大小断言、`TunCfg` 校验及 `Vnet` + `CtlSink` RPITIT 验证。
2. `./sh/clippy.sh -p itun_trait` 零警告通过。
3. `cargo nextest run -p itun_trait --all-features` 全部通过。

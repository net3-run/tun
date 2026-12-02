# 004 实现 `itun_pkt` 零拷贝 IPv6 包缓冲池、快速过滤、校验和与 GRO/GSO 引擎

目标包: `itun_pkt`
目标文件: `itun_pkt/src/{lib.rs, error.rs, buf.rs, ipv6.rs, csum.rs, gso.rs, gro.rs}`, `itun_pkt/tests/main.rs`
前置依赖: `002`

## 一、背景与动机

虚拟网卡在用户态收发包时最大的性能杀手是每包堆分配、头部加减时的 `memmove` 以及高频小包系统调用。本包基于 `hio_buf::BufPool`（每核无锁、无原子指令、页对齐内存池）构建 `PktBuf` 与 `PktBatch`，同时预留 `headroom` 与 `tailroom` 实现三平台头部与下游封装/AEAD 标签零 `memmove` 增删，并提供纯 IPv6 的单次扫描解析、OS 噪声过滤、RFC 1071 校验和计算以及与 Linux `IFF_VNET_HDR` 兼容的 TCPv6/UDPv6 GSO/GRO 引擎。

## 二、核心设计与规范要求

1. `buf.rs`（零拷贝包缓冲与批容器）：
   - `PktBuf`：内部持有 `hio_buf::PooledBuf`，记录 `head: usize`、`len: usize` 与 `meta: PktMeta`（含 `net_id` 与 `flow_hash`）。
   - 同时预留 `headroom`（默认 128B）与 `tailroom`（默认 32B），完整实现 `itun_trait::TunPkt`（含 `push_head`/`pull_head`/`spare_head_mut` 以及 `push_tail`/`pull_tail`/`spare_tail_mut`，全部纯指针偏移零 `memmove`）。
   - `PktPool`：封装 `hio_buf::BufPool`（2KB/4KB/16KB/64KB 档位），支持 `alloc_one(headroom, tailroom, cap)` 与 `trim_idle_rss(now_ns)`。
   - `PktBatch`：内置 `Vec<PktBuf>`（默认容量 64），实现 `itun_trait::TunBatch`。
2. `ipv6.rs`（纯 IPv6 固定 40 字节高速解析与 OS 噪声过滤）：
   - 常量：`IPV6_HDR_LEN = 40`，`PROTO_TCP = 6`，`PROTO_UDP = 17`，`PROTO_ICMPV6 = 58`，`PROTO_FRAG = 44`。
   - `Ipv6View<'a>`：零拷贝借用 `[u8]`，单次边界检查（`len >= 40 && (buf[0] >> 4) == 6 && 40 + payload_len <= buf.len()`），读取 `src`、`dst`、`next_hdr`、`payload_len`、`flow_label`、`flow_hash`（使用 `ihash::hash32`），以及无扩展头时的 TCP/UDP 端口。
   - `FilterCfg { pub drop_link_local: bool, pub drop_multicast: bool }` 与 `should_keep(pkt: &[u8], cfg: FilterCfg) -> bool`：拦截非 IPv6、可选拦截 `fe80::/10` 链路本地与 `ff00::/8` 组播噪声包。
3. `csum.rs`（IPv6 伪首部 + L4 校验和）：
   - `inet_csum`（`u64` 步进累加折叠）、`ipv6_pseudo_sum`、`fill_l4_csum`、`compute_partial_csum`。
4. `gso.rs` & `gro.rs`（纯 IPv6 TCP/UDP 分片与聚合）：
   - `gso_split` 与 `GroTable`（使用 `ihash`、批内零堆分配、保留 `PktMeta` 中 `net_id` 与 `flow_hash`），参考 `../tun-rs/src/platform/linux/offload.rs` 与 `../wireguard-go/tun/offload_linux.go`。

## 三、相对参考路径

- `./skill/rust.md`
- `../../io/hio/buf/src/pool/mod.rs`
- `../tun-rs/src/platform/linux/offload.rs`
- `../tun-rs/src/platform/linux/checksum.rs`
- `../wireguard-go/tun/offload_linux.go`

## 四、验收标准与执行命令

1. `itun_pkt/tests/main.rs` 验证 `push_head`/`pull_head`/`push_tail`/`pull_tail` 指针不变性、IPv6 解析与过滤、校验和及 `GroTable` + `gso_split` 往返一致性。
2. `./sh/clippy.sh -p itun_pkt` 零警告通过。
3. `cargo nextest run -p itun_pkt --all-features` 全部通过。

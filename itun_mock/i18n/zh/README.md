# itun_mock

无特权的双向虚拟网卡模拟器。

在内存中对接两条虚拟链路，不需要管理员权限、内核驱动或真实设备，就能运行完整的收包、过滤、分流、背压与控制面流程。

适用于单元测试、示例和基准套件，也能在 Miri 下运行。

## 核心能力

### 成对端点

`MockTunPair::new` 按 `TunCfg` 建立两端。每一端都有独立的控制面与 `queue_cnt` 条队列；空名字时两端分别命名为 `mock0` 与 `mock1`，配置了名字时两端共享同一个名字，因为描述的是同一条虚拟链路。

队列基于 `Rc<RefCell<..>>`，整个对象 `!Send`，与它替代的单线程运行时一致，必须留在创建它的线程上。

### 数据面

向一端发送的包先经过该端自己的噪声与 MTU 过滤，再按 IPv6 五元组哈希投递到对端的某一条队列，模拟真实多队列网卡的 RSS 行为。

池块在对端之间直接移交，往返只移动一个指针，不复制负载字节；块的最后一个持有者释放时回到原池。

每条队列最多存放 `QUEUE_CAP`（64）个包：

- `send_batch` 只接受能放下且已按顺序路由的前缀；首个包就放不下时返回 0，其余留在批里。
- `recv_batch` 在空队列上挂起，直到对端写入并唤醒，可用于验证背压与取消安全。

收发两侧都做噪声与超 MTU 过滤；真实后端只在收包侧过滤，替身更严格。

收包直接复用发送方的 `PktMeta`，包括 `net_id` 与 GSO 描述符，不模拟真实设备重建描述符。依赖跨设备元数据的测试只对替身成立。

每侧队列数严格等于 `queue_cnt`，因此多队列分流用例只代表 Linux；macOS 与 Windows 的真实后端只打开一条队列。

### 控制面

`MockTunCtl` 在内存中维护 MTU、虚拟 IPv6 地址与路由表，可实时回读验证动态控制效果。语义与真实后端对齐：

- 一个地址一种前缀，一个目的前缀一条路由，删除按身份生效。
- 链路本地、组播、回环与未指定地址返回 `NotSupported`。
- 删除地址会清掉钉住路由的首选源。
- `add_route` 只在 metric 不同时替换行，与 Linux、Windows 一致；macOS 保留旧行，换 metric 需要 `sync_route_li` 的一次删除加一次添加。
- `del_route` 按目的前缀删除，与 macOS、Windows 一致；Linux 按目的加 metric 且只删快照行。
- 改前缀不清除首选源，与 macOS、Windows 一致；Linux 会清。
- `norm_route` 按 Linux 把 metric `0` 折成 `1024`。

替身取 Linux 的 metric 折叠规则，使同一份声明在三个后端上比较一致；`del_addr` 会清掉钉住路由的首选源，与 Linux、macOS 一致。需要严格 Linux 路由删除语义时，使用 mux 测试里的设备替身。

打开时校验 `vnet_hdr` 的 10 字节头部预留与队列数上限 256，与 Linux 保持一致。`set_mtu` 拒绝低于 IPv6 最小值或高于打开时 MTU 的值：收包窗口在打开时已经确定，和真实设备一样只能重开加宽。

## 使用

下面的流程与 `examples/pair_echo.rs` 一致：给一端添加地址，从另一端发送一个 IPv6/UDP 包，再在对端接收并回读控制面。

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// 构造一个 IPv6/UDP 包；模拟设备只按 IPv6 头过滤与分流。
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // 对端按 IPv6 五元组哈希投递，单队列时必然落在这一条队列上。
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "发送 {sent} 包，接收 {got} 包，首个负载 {} 字节",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}，地址={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## 接口

### `MockTunPair::new`

按配置建立两端。配置非法、收包几何装不进池块、`vnet_hdr` 的头部预留不足 10 字节、队列数为 0 或超过 256 时返回错误，不留下半建好的对象。

### `MockSide`

一端的两个公开字段：`ctl` 是控制面，`queue_li` 是按 `queue_idx` 排列的队列。

### `MockTunQueue::rx_len`

返回本队列当前等待的包数。测试可在 `recv_batch` 挂起前先确认队列非空。

### `QUEUE_CAP`

单条接收队列的容量，固定为 64。

### `MockTunCtl`

实现 `TunCtl`，提供 `name`、`if_idx`、`mtu`、`set_mtu`、地址与路由的增删和回读，以及 `norm_route`。增删都是幂等的，`sync_addr_li` 与 `sync_route_li` 无需特例即可收敛。

## 依赖

- [itun_trait](https://crates.io/crates/itun_trait)：设备、队列、控制面与虚拟网络契约。
- [itun_pkt](https://crates.io/crates/itun_pkt)：池块、IPv6 解析与噪声过滤。
- [hio](https://atomgit.com/net3/hio)：`sync` 特性提供的单线程唤醒原语。

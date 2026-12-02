# itun_mock

無特權的雙向虛擬網卡模擬器。

在記憶體中對接兩條虛擬鏈路，不需要管理員權限、核心驅動或真實設備，就能執行完整的收分組、過濾、分流、背壓與控制面流程。

適用於單元測試、範例與基準套件，也能在 Miri 下運行。

## 核心能力

### 成對端點

`MockTunPair::new` 依 `TunCfg` 建立兩端。每一端都有獨立的控制面與 `queue_cnt` 條佇列；空名稱時兩端分別命名為 `mock0` 與 `mock1`，配置了名稱時兩端共享同一個名稱，因為描述的是同一條虛擬鏈路。

佇列基於 `Rc<RefCell<..>>`，整個物件 `!Send`，與它取代的單執行緒運行時一致，必須留在建立它的執行緒上。

### 資料面

向一端發出的分組先經過該端自己的雜訊與 MTU 過濾，再依 IPv6 五元組雜湊投遞到對端的某一條佇列，模擬真實多佇列網卡的 RSS 行為。

池塊在兩端之間直接移交，往返只移動一個指標，不複製負載位元組；塊的最後一個持有者釋放時回到原池。

每條佇列最多存放 `QUEUE_CAP`（64）個分組：

- `send_batch` 只接受能放下且已依順序路由的前綴；首個分組就放不下時返回 0，其餘留在批次中。
- `recv_batch` 在空佇列上掛起，直到對端寫入並喚醒，可用於驗證背壓與取消安全。

收發兩側都做雜訊與超 MTU 過濾；真實後端只在收分組側過濾，替身更嚴格。

收分組直接複用發送方的 `PktMeta`，包括 `net_id` 與 GSO 描述符，不模擬真實設備重建描述符。依賴跨設備中繼資料的測試只對替身成立。

每側佇列數嚴格等於 `queue_cnt`，因此多佇列分流用例只代表 Linux；macOS 與 Windows 的真實後端只打開一條佇列。

### 控制面

`MockTunCtl` 在記憶體中維護 MTU、虛擬 IPv6 位址與路由表，可即時回讀驗證動態控制效果。語意與真實後端對齊：

- 一個位址一種前綴，一個目的前綴一條路由，刪除依身分生效。
- 鏈路本機、多播、環回與未指定位址返回 `NotSupported`。
- 刪除位址會清掉釘住路由的首選來源。
- `add_route` 只在 metric 不同時取代列，與 Linux、Windows 一致；macOS 保留舊列，換 metric 需要 `sync_route_li` 的一次刪除加一次新增。
- `del_route` 依目的前綴刪除，與 macOS、Windows 一致；Linux 依目的加 metric 且只刪快照列。
- 改前綴不清除首選來源，與 macOS、Windows 一致；Linux 會清。
- `norm_route` 依 Linux 把 metric `0` 折成 `1024`。

替身採 Linux 的 metric 摺疊規則，使同一份聲明在三個後端上比較一致；`del_addr` 會清掉釘住路由的首選來源，與 Linux、macOS 一致。需要嚴格 Linux 路由刪除語意時，使用 mux 測試中的設備替身。

開啟時校驗 `vnet_hdr` 的 10 位元組標頭預留與佇列數上限 256，與 Linux 保持一致。`set_mtu` 拒絕低於 IPv6 最小值或高於開啟時 MTU 的值：收分組視窗在開啟時已經確定，和真實設備一樣只能重開加寬。

## 使用

下面的流程與 `examples/pair_echo.rs` 一致：給一端新增位址，從另一端發出一個 IPv6/UDP 分組，再在對端接收並回讀控制面。

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// 建構一個 IPv6/UDP 分組；模擬設備只依 IPv6 標頭過濾與分流。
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

    // 對端依 IPv6 五元組雜湊投遞，單佇列時必然落在這一條佇列上。
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "發送 {sent} 分組，接收 {got} 分組，首個負載 {} 位元組",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}，位址={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## 介面

### `MockTunPair::new`

依配置建立兩端。配置不合法、收分組幾何裝不進池塊、`vnet_hdr` 的標頭預留不足 10 位元組、佇列數為 0 或超過 256 時返回錯誤，不留下半建好的物件。

### `MockSide`

一端的兩個公開欄位：`ctl` 是控制面，`queue_li` 是依 `queue_idx` 排列的佇列。

### `MockTunQueue::rx_len`

返回本佇列目前等待的分組數。測試可在 `recv_batch` 掛起前先確認佇列非空。

### `QUEUE_CAP`

單條接收佇列的容量，固定為 64。

### `MockTunCtl`

實作 `TunCtl`，提供 `name`、`if_idx`、`mtu`、`set_mtu`、位址與路由的增刪和回讀，以及 `norm_route`。增刪都是冪等的，`sync_addr_li` 與 `sync_route_li` 無需特例即可收斂。

## 相依

- [itun_trait](https://crates.io/crates/itun_trait)：設備、佇列、控制面與虛擬網路契約。
- [itun_pkt](https://crates.io/crates/itun_pkt)：池塊、IPv6 解析與雜訊過濾。
- [hio](https://atomgit.com/net3/hio)：`sync` 特性提供的單執行緒喚醒原語。

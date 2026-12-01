# itun

基於 [hio](https://atomgit.com/net3/hio) 的跨平台 IPv6 虛擬網卡外觀庫。

向業務程式碼遮蔽 Linux、macOS 與 Windows 的核心介面差異，提供綁定到核心的收發迴圈、單核心封包池、執行時位址與路由控制，以及一條虛擬網卡承載多個虛擬網路的能力。

涵蓋網路、隧道和傳輸協定實現只需依賴本 crate，不需要直接選擇平台後端。

## 效能評測

${ ./bench.md }

## 模組結構

- [itun_trait](https://crates.io/crates/itun_trait)：IPv6 裝置控制、動態位址/路由變更、`TunQueue` 與 `Vnet` 非同步合約。
- [itun_pkt](https://crates.io/crates/itun_pkt)：零清零單核心 `PktPool`（預設 128 位元組頭部預留與 32 位元組尾部預留）、IPv6 解析過濾、RFC 1071 校驗和與 GRO/GSO 引擎。
- [itun_linux](https://crates.io/crates/itun_linux)：`IFF_MULTI_QUEUE` 每核心獨立佇列、`IFF_VNET_HDR` TCP/UDP GSO/GRO 卸載、`AF_NETLINK` 控制與 `IFA_F_NODAD`。
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` 搭配 `recvmsg_x` / `sendmsg_x` 批次向量化收發與 BSD `ioctl` / `PF_ROUTE`。
- [itun_win](https://crates.io/crates/itun_win)：Wintun 共用記憶體環接入 IOCP 等待封包，IP Helper 設定 `DadTransmits = 0`。
- [itun_mock](https://crates.io/crates/itun_mock)：無特權確定性雙向模擬網卡。
- [itun_mux](https://crates.io/crates/itun_mux)：前綴重疊校驗表、最小控制增量與單核心流快取分流器（預設隨 `mux` 特性啟用）。
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：跨平台提權與系統服務、動態庫與可執行檔熱升級監督及舊版本非同步回收（隨 `hot` 特性啟用）。

平台後端由編譯期別名 `PlatCtl`、`PlatQueue`、`open_plat` 選擇，封包路徑和控制路徑都沒有 `dyn` 分發。

## 與 hio 的關係

執行時、通道與信號處理已統一到 [hio](https://atomgit.com/net3/hio)，封包區塊分配統一到 [hio_buf](https://crates.io/crates/hio_buf)。

本 crate 開啟 hio 的 `chan` 與 `signal` 特性：

- `CtlHandle` 使用 `hio::chan` 的無鎖 MPMC 通道與一次性應答單元，把控制指令從任意核心送到裝置核心。
- `stop::ctrl_c` 使用 `hio::signal` 的一次性停止觀察，與行程信號後端共用同一個閂鎖。

平台後端各自開啟 `watch` 特性，用 `hio::watch::wait_raw_fd` 等待 TUN 描述元、控制插座或 Wintun 事件就緒，不空轉輪詢。

業務程式碼只依賴 `itun`，無需直接選擇或設定 hio 的平台驅動。

## 執行方式

`run_pinned` 接收 `&TunCfg` 與一個「按下標建立虛擬網路」的閉包；`serve_local` 接收已開啟的佇列、控制面、封包池與一個虛擬網路。

### `serve_local`

目前執行緒獨佔一條佇列，收發在同一輪裡交錯，適合單核心轉發、測試或由呼叫端自行管理執行緒的場景。

控制通道在同一核心上並行驅動，因此本機或跨核心提交的控制指令都能喚醒控制核心，不依賴定時輪詢。

### `run_pinned`

依 `queue_cnt` 綁核執行。每個核心的虛擬網路由閉包按下標建立；閉包會被呼叫兩次：開啟裝置前只讀取 `Vnet::spec` 以拒絕裝不下的幾何，隨後在該核心上再建立真正執行的實例。建構函式不能佔用獨佔資源，因為探測實例會立即捨棄。

佇列數量與核心數的對應關係：

- 後端回傳的佇列數等於核心數時，每核心獨佔一條佇列，直接驅動裝置。
- 後端只暴露一條佇列時（`utun`、Wintun），0 號核心持有裝置，並按流的雜湊把封包扇出到其餘核心。
- 佇列數既不是核心數也不是 1（0，或多於一條又不等於核心數）視為後端不支援，直接回報錯誤，而不是把剩餘佇列硬拆給多個核心。

扇出的路由金鑰是單向五元組雜湊，同一條連線的兩個方向會落到不同核心，因此每流狀態要按方向分開。

扇出鏈路的通道滿時按網卡丟封包處理，不阻塞控制核心。上行回覆每批最多佔用約 `64 - 64/(核心數+1)`，給本核心自身的出口留出空間。

直連、扇出 owner 與工作核心的出口都與收封包/下行並行輪詢：`poll_tun_tx` 長期 `Pending` 時仍能收封包並回應停止；它必須可取消。回傳 `Ok(0)` 後，要等下一次收封包、回覆封包或下行事件才重新輪詢。

### 幾何校驗

收封包緩衝的幾何由 `TunCfg` 決定，`Vnet::spec` 只能要求更少。頭部預留、尾部預留或 MTU 超過設定值時，`run_pinned` 在開啟裝置前就拒絕該網路，不會把比承諾更窄的區塊交給它。

`serve_local` 取得不到 `TunCfg`，這項比較由呼叫端負責。

### 停止與錯誤

任一核心結束（回報錯誤或 stop）都會廣播停止其餘核心，直連與扇出行為一致。

全部結束後回傳下標最小的失敗核心的錯誤，而不是時間上最早的那個；`Closed` 只作保底，存在真實錯誤時回傳真實錯誤。

`run_pinned` 本身不帶停止參數，stop 來源永不完成，因此只能以錯誤結束。需要乾淨停止時用 `run_pinned_with_stop`，結束後各核心走正常 `on_detach` 並回傳 `Ok(())`。

## 優雅停止

`run_pinned_with_stop` 接收一個停止工廠。工廠每核心呼叫一次，但只要**任一個** future 完成，runner 就會把停止事件廣播給其餘核心；`Notify::notify_one` 的儲存許可足以覆蓋「尚未 poll」的視窗，而 `notify_waiters` 在無等待者時會遺失事件。

`itun::stop::ctrl_c` 在第一次 Ctrl+C 時完成，Unix 上同時回應 `SIGTERM`。它必須在 hio 執行時內首次 poll 才會武裝；無法武裝信號的後端會讓 future 永久掛起，從而保持裝置執行，而不是把缺失的信號機制變成靜默停止。

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // 工廠每核心呼叫一次；任一 future 完成就會停止全部核心。
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

控制面只存在於持有控制句柄的核心上。該核心會一直處理命令，直到其餘核心的 `on_detach` 結束；等待埠關閉有 5 秒上限，因此各核心都能在 detach 裡清理位址與路由。但呼叫回傳仍取決於各核心 future 是否結束，網路自身永不回傳時不會被強行取消。

`serve_local` 同樣接受 `stop` future。完整的本機模擬停止範例見 `examples/ctrl_c.rs`。

需要在渲染迴圈裡輪詢而不等待 future 時，使用 [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) 的 `CtrlC` 閂鎖：

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // 在 hio 執行時內武裝 Ctrl+C 與 Unix SIGTERM。
  if !sig.watch_shutdown() {
    // 目前執行緒不在 hio 執行時內，信號未武裝。
    return;
  }
  loop {
    // 渲染一幀；每幀只做一次原子讀取，不建立 future。
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` 與 `hio_ctrl_c` 共用同一個信號後端。只要不呼叫 `watch` / `watch_shutdown`，持有閂鎖本身不安裝行程處理器，也不會產生全域副作用。

## 動態控制

每個入口都會把可複製的 `CtlHandle` 交給虛擬網路。下游工作可以在裝置執行期間增刪虛擬 IPv6 位址與路由，或調整 MTU。

句柄提交一條指令並等待控制核心套用：全程無鎖，指令本身被移動而不是複製，佇列只在擴容時分配。

- 為已經結束的執行建立的句柄立即回傳 `Closed`。
- 在尚無 runner 持有控制服務時建立的句柄會等待下一次執行，因為那才是控制核心存在並處理指令的時刻。
- 控制服務在執行結束時關閉目前世代並開啟空的新世代，因此競態中遲到的提交也會得到 `Closed`，而不是永不應答。

## 使用示範

### 自訂虛擬網路與動態控制

實作 `Vnet` 處理來自核心的 IPv6 封包，並透過 `CtlSink` 在執行時增刪位址、路由或調整 MTU：

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // 掛載時寫入初始虛擬 IPv6 位址。
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // 在預留尾部就地追加封裝標記，無需搬移負載資料。
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // 首封包時一次性新增位址、路由並調整 MTU，後續批次不再重複系統呼叫。
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

完整可執行範例見 `examples/echo_mock.rs`。

### 本機執行

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` 位於 `itun::mock`，不在 crate 根重新匯出；`CtlServer`、`serve_local`、`run_pinned_with_stop` 則直接從 `itun` 根匯入。

### 多虛擬網路共用單網卡分流

預設開啟的 `mux` 模組使用 `ClaimTable` 校驗前綴重疊並下發最小控制增量，透過 `MuxRouter` 按流快取分發到對應虛擬網路：

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // 第三個參數是裝置自身的 MTU：最後一個宣告 MTU 的網路離開時用它復原。
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

完整範例見 `examples/mux_demo.rs`。

## 介面

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

在目前核心驅動一條佇列與一個虛擬網路。先校驗 `Vnet::spec` 能由池區塊承載，再掛載網路，交錯收發，停止或出錯後執行 `on_detach`。迴圈失敗優先回報，否則回報卸載失敗。

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

依 `queue_cnt` 綁核執行，每核心一個虛擬網路。`Placement` 選擇 CPU，預設優先實體效能核心。沒有停止來源時只能在裝置錯誤或扇出工作核心結束時回傳。

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

與 `run_pinned` 相同，但每核心獲得一個停止 future；任一完成即廣播停止，並以 `Ok(())` 結束。核心數、拓撲與幾何都會在開啟裝置前檢查。

### `CtlServer::new`

包裝一個已開啟的同步裝置控制句柄。每個裝置核心只應有一個服務實例。

### `CtlServer::handle`

建立指向目前控制世代的 `CtlHandle`。執行結束後該句柄提交指令回傳 `Closed`；執行開始前建立的句柄等待下一次執行。

### `CtlServer::ctl`

借用服務持有的同步裝置句柄，可用於執行前設定或執行後回讀。

### `CtlHandle`

實作 `CtlSink`，`'static + Send + Sync + Clone`。`submit` 把 `CtlCmd` 送入無鎖佇列並在控制核心套用後完成；位址、路由與 MTU 的簡捷方法由 `CtlSink` 提供。

### `stop::ctrl_c`

等待第一次 Ctrl+C，Unix 上同時等待 `SIGTERM`。作為 `run_pinned_with_stop` 的工廠或 `serve_local` 的 stop future 使用。沒有可用信號後端時永久掛起。

### `open_plat`

依目標平台開啟裝置並回傳 `(PlatCtl, Vec<PlatQueue>)`。Linux 會把介面拉起；macOS 先開佇列再由其名稱建立控制面；Windows 開啟或建立 Wintun 適配器与会話。

### `PlatCtl` / `PlatQueue`

編譯期選定的平台控制句柄與佇列類型：Linux 為 `LinuxTunCtl` / `LinuxTunQueue`，macOS 為 `MacTunCtl` / `MacTunQueue`，Windows 為 `WinTunCtl` / `WinTunQueue`。兩者分別實作 `TunCtl` 與 `TunQueue<Batch = PktBatch>`。

### `Error`

外觀層錯誤：`Tun(TunError)` 轉發合約失敗，`Io(std::io::Error)` 轉發執行時或裝置的作業系統失敗。

### `Result`

`Result<T>` 是 `std::result::Result<T, Error>` 的別名，`serve_local`、`run_pinned` 與 `run_pinned_with_stop` 使用它。

## 選用特性

- `mux`（預設）：重新匯出 `itun_mux` 為 `itun::mux`，用一條網卡承載多個虛擬網路。
- `mock`：重新匯出 `itun_mock` 為 `itun::mock`，提供無特權測試裝置。`MockTunPair` 只能從這裡匯入。
- `hot`：原樣重新匯出 `elev`；把 `hotup` 重新匯出為 `itun::hot`，把 `hotup::abi` 重新匯出為 `itun::abi`，用於提權、系統服務、動態庫與可執行檔熱升級。
- `full`：同時開啟 `mux`、`hot` 與 `mock`。

## 效能評測明細

${ ./bench/detail.md }

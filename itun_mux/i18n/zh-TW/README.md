# itun_mux

讓多個獨立虛擬網路重用同一塊 TUN 設備。

控制面先證明各網路的位址與路由前綴互不重疊，再把每次變更壓成最小增量；數據面按目的位址最長前綴匹配分流，並用有界流快取把已驗證的流向固定在對應網路。

適用於在同一主機上執行多個覆蓋網路、又希望所有流量共用一條虛擬網卡與一套綁核收發迴圈的場景。

## 效能評測

${ ./bench.md }

## 核心能力

### 互斥聲明

`MuxClaim` 描述一個網路要佔用的本機位址、路由與 MTU。兩側列表皆以集合處理：排序、去重後再比較，呼叫方給出的順序不影響增量。

同一聲明內同一位址僅保留最寬前綴，同一目的前綴僅保留最低 metric；這與核心最終保留的項目一致。

`ClaimTable::upsert` 先執行全部驗證，再一次性提交：

- 位址必須可聲明；鏈路本機、多播、回環與未指定位址返回 `NotSupported`。
- 路由的優先源必須屬於本網路的位址，否則返回 `Conflict`。核心會在位址消失時解開路由的優先源，其他網路移除該位址會讓這份聲明永久領先於設備，且沒有後續增量能修復。
- 新聲明與其餘網路的位址、路由前綴都不得重疊，否則返回 `Conflict`；被拒絕的聲明不會半落地。

位址換前綴會連同釘住它的路由一起重寫，使優先源在位址裝回後恢復；位址被永久移除時，該網路釘住它的路由會清掉優先源。

### 最小增量與失敗修復

`MuxDelta` 只攜帶真正變化的項目：增刪位址、增刪路由、新的最小 MTU，或「最後一個聲明 MTU 的網路已離開」的標記。

`ClaimTable::sync_ctl` 把增量回放到同步設備句柄，第三個參數是設備開啟時的 MTU：最後一個聲明 MTU 的網路離開時用它復原。

- 回放前先驗證增量仍對應目前表，包括共用 MTU。期間又有新聲明產生過增量時，舊增量返回 `Superseded`，不會把設備推回舊狀態。
- 位址與路由先落地，MTU 最後下發；設備拒絕某個 MTU 時不會連帶擱死同一增量的位址與路由。
- 刪除先於新增，位址不會短暫出現兩次；設備已匹配的項目跳過，因此重放同一增量是冪等的。
- 刪除位址會清掉釘住路由的優先源，所以路由快照在位址階段之後讀取，隨後的新增才能重寫該行。

任意一步失敗都會把表標記為待修復。下一次聲明變更會重報目前全部項目，並補上失敗增量未完成的刪除；否則已摘除網路的位址或路由會永久留在設備上。

`ClaimTable::submit` 透過非同步 `CtlSink` 提交，重用同一套新鮮度驗證與失敗記帳。`MuxDelta::submit` 是沒有表可用的裸提交入口：它無法比較設備快照或驗證增量是否仍為目前，只適用於拿不到 `ClaimTable` 的地方。

### 零鎖分流

`MuxRouter` 按前綴長度建立雜湊桶，從最長前綴向最短查詢；同一條流的源位址若不在目的前綴內，還必須屬於匹配到的網路。

收發路徑都不取鎖、不碰原子變數、不做逐封包堆分配，也不經過中間暫存批次：

- `dispatch_rx` 按目的位址選擇網路，驗證源位址歸屬，寫入 `PktMeta::net_id`，再按原順序交給回呼。
- `collect_tx` 只驗證目的位址屬於發送網路。虛擬網路是持有設備句柄的同程序程式碼，源位址欺騙不是這層能守的邊界；只查目的也允許網路合法地使用鏈路本機源位址。

`FlowCache` 以 `itun_pkt::FlowKey` 的位址對為鍵，用 `addr_hash` 選組，採用 4 路組相聯，固定上限 `FLOW_CACHE_LIMIT`（4096 筆），項目在 `FLOW_TTL_SEC`（180 秒）未使用後過期。型別由 `itun_pkt` 定義，`itun_mux` 不再匯出同名型別。整表清空透過世代號在常數時間內完成，不觸碰堆。

前綴列表未變的熱更新（例如只調整 MTU）保留流快取；任何前綴變化都會清空快取，因為快取中的網路可能已不再擁有釘住它的目的位址。

### 外殼

`Mux` 同時持有 `ClaimTable` 與 `MuxRouter`。一次聲明變更會同時更新控制表、路由前綴與增量，避免只更新表而遺忘路由，導致流量繼續投給已摘除的網路。

兩個物件也保持可獨立使用：需要從不同核心驅動控制面與數據面時，直接組合 `ClaimTable` 與 `MuxRouter` 即可。

## 使用

下面的流程與 `examples/claim_router.rs` 一致：聲明兩個不重疊的前綴，驗證衝突聲明被拒絕，再把封包按目的前綴交給對應網路。

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// 建構一個 IPv6/UDP 封包；分流只讀取位址，不驗證傳輸層驗證和。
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
    "net_a +{} 位址 +{} 路由；net_b +{} 位址 +{} 路由；生效 MTU={:?}"，
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // 一個位址或路由只能屬於一個網路，重疊聲明在落地前就被拒絕。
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
    println!("路由到 {net:?}，負載 {} 位元組", pkt.payload().len());
  });
  Ok(())
}
```

把增量落到設備時，使用同步句柄：

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // 第三個參數是設備開啟時的 MTU，最後一個 MTU 聲明離開時用它復原。
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## 介面

### `ClaimTable::upsert`

替換一個網路的完整聲明並返回最小增量。驗證失敗時表與設備都不變。

### `ClaimTable::add_addr` / `del_addr`

在現有聲明上增刪一個位址並返回增量。位址已在聲明中或已不存在時返回空增量，不產生系統呼叫。

### `ClaimTable::add_route` / `del_route`

在現有聲明上增刪一條路由並返回增量。路由先按網路位址正規化，再參與比較。

### `ClaimTable::remove`

摘除一個網路，返回它釋放的全部位址與路由。

### `ClaimTable::claim` / `effective_mtu`

讀取某網路的目前聲明，以及所有已掛載網路聲明的最小 MTU。

### `ClaimTable::sync_ctl`

把增量回放到 `TunCtl`。先檢查新鮮度，失敗時記錄待修復狀態；MTU 最後下發。

### `ClaimTable::submit`

把增量透過 `CtlSink` 非同步提交，驗證與失敗記帳同 `sync_ctl`。

### `MuxDelta::is_empty`

判斷增量是否不包含任何設備操作。

### `MuxDelta::submit`

在沒有 `ClaimTable` 時直接提交增量：先刪除、再新增、最後 MTU。無法驗證新鮮度，重複提交只依賴設備操作的冪等性收斂。

### `MuxRouter::upsert`

安裝或替換一個網路擁有的目的前綴。前綴列表正規化後比較；只有列表變化才重建桶並清空流快取。

### `MuxRouter::remove`

摘除網路並清空釘住的流。

### `MuxRouter::dispatch_rx`

按目的位址最長前綴匹配，驗證源位址歸屬，寫入 `net_id` 後交給回呼。不匹配或源不屬於該網路的封包被丟棄。

### `MuxRouter::collect_tx`

把目的位址屬於 `net` 的封包合併到網卡輸出批次，寫入 `net_id`；其餘封包丟棄。

### `MuxRouter::flow_len`

返回目前釘住的流數量，用於觀察快取抖動。

### `FlowCache::get` / `insert`

公開的快取查詢與寫入介面，鍵型別來自 `itun_pkt`：

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // 只含位址對的鍵；其餘欄位是 itun_pkt 的內部實作。
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` 不刷新時間戳，`insert` 在組滿時覆蓋過期項或最舊項。

### `Mux`

`new`、`upsert`、`remove`、`router_mut`。`upsert` 同時更新聲明表與路由前綴；被拒絕時兩半都不動。

## 相依性

- [itun_trait](https://crates.io/crates/itun_trait)：位址、路由、`TunCtl`、`CtlSink` 與 `NetId`。
- [itun_pkt](https://crates.io/crates/itun_pkt)：IPv6 解析、封包批次與流快取鍵 `FlowKey`。
- [ihash](https://crates.io/crates/ihash)：前綴表與流快取雜湊。
- [coarsetime](https://crates.io/crates/coarsetime)：流快取的粗粒度時鐘。

## 效能評測明細

${ ./bench/detail.md }

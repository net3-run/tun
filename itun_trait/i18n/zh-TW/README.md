# itun_trait

純 IPv6 虛擬網卡的資料面與控制面契約層。

平台後端、封包處理引擎與上層虛擬網路都只依賴這裡定義的型別與特徵，因此每一層只需實作一次，不必知道底層是 Linux TUN、macOS `utun`、Wintun 還是記憶體模擬裝置。

本 crate 不持有裝置、緩衝區或執行時，也不規定虛擬網路如何尋址對端。

所有非同步方法回傳裸 `impl Future`，帶顯式 `use<..>` 捕獲列表，沒有 `dyn`、裝箱 future 或 `Send` 約束：執行時按執行緒獨占核心，future 可以整段持有 `!Send` 借用。

## 核心能力

### 零拷貝封包與批次

`TunPkt` 在酬載前後各保留一段可寫空間：封裝頭、AEAD nonce 與認證標籤都在原地讀寫，酬載位元組不搬移。

`TunBatch` 按到達順序攜帶封包，並重複使用底層向量；傳送路徑直接呼叫 `alloc_one` 從批次所屬的池分配，不接觸池本身。

### 非同步佇列

`TunQueue` 提供批次收發。接收追加到呼叫方傳入的批次並回傳本次新增數量，`Ok(0)` 表示目前無封包；取消接收 future 必須讓批次保持原樣，因為執行時會把它與停機訊號競速。

傳送回傳裝置真正消費的前導條目數，剩餘條目留到下一輪。後端可以合併同流封包，因此該數量可能小於傳入封包數。傳送失敗可能已經部分消費，呼叫方只能丟棄整批，不能重試，避免重複上線。

### 控制面

`TunCtl` 是裝置核上的同步控制代碼，`CtlSink` 是任意核心可持有的非同步提交口，`CtlCmd` 是兩者共用的指令集：增刪位址、增刪路由、整表同步與調整 MTU。

- 一個位址只保留一種前綴；刪除按位址身分生效，條目已不存在視為成功。
- 一個受管目的前綴只保留一條路由；刪除按身分生效，已不存在同樣視為成功。
- 系統自行建立的行不會被快照衍生刪除帶走；一般增刪也不改寫系統行。
- `sync_addr_li` 與 `sync_route_li` 是整機對帳：按位址或目的前綴比較，只下發差異。同一位址重複出現時最後一個拼寫勝出；換前綴是一次刪除加一次新增。
- 路由比較兩側都經過 `norm_route`。預設實作把目的前綴遮罩到網路位址，並把未指定首選來源折成 `None`；Linux 另外把 metric `0` 折成核心預設優先級 `1024`，所以 Linux 上的 `metric: 0` 表示預設優先級，不是萬用字元。實作必須冪等，並讓 `add_route`、`del_route`、`route_li` 使用同一形態。

### 控制面快照

`CtlCache` 保存一台裝置已安裝的位址與路由，使 `TunCtl::addr_li` 與 `TunCtl::route_li` 不必每次讀取核心。

它只維護快照與身分規則，系統呼叫、errno 冪等和各平台的歸一化形態留在後端：

- 一個位址只保留一種前綴；刪除按位址身分生效，清掉該位址的所有前綴形態。
- 預設一個目的前綴只保留一條路由；Linux 的受管路由按目的前綴加 metric 區分，macOS、Windows 與模擬裝置按目的前綴去重。
- 用核心整表覆蓋時只去掉完全重複項，因此核心中同目的多條 metric 的路由仍可見，直到後端刪掉舊行。
- 位址刪除後，釘住它的路由只清空首選來源，行本身保留。

### 虛擬網路生命週期

`Vnet` 規定掛載、收封包、傳封包輪詢與卸載四個階段。控制代碼按呼叫傳入而非保存在網路裡，網路因此不能持有超過裝置壽命的控制代碼。

`VnetSpec` 宣告的頭部預留、尾部預留與 MTU 只能小於等於 `TunCfg` 的配置值。收封包緩衝的幾何由裝置決定；`run_pinned` 會在開啟裝置前拒絕更寬的宣告，`serve_local` 沒有 `TunCfg` 可比對，由呼叫方負責。

### 封包描述與位址型別

`PktMeta` 固定不超過 16 位元組，攜帶流雜湊、`NetId`、GSO 段大小、校驗和位置與狀態。GSO 封包分三種狀態：無卸載且校驗和完整、無卸載但校驗和待補、帶分段卸載；帶卸載時校驗和槽位由卸載類型推導，`needs_csum` 不再是權威。

`Ipv6Cidr` 保留建構時的主機位，因為位址宣告要原樣送到核心；只有 `network` 與 `Ipv6Route::masked` 把遮罩後的網路當作身分。`is_claimable` 只檢查位址，拒絕連結本地、群播、回送與未指定位址；前綴長度由呼叫方判斷，後端對這些宣告統一回傳 `NotSupported`。

`Ipv6Route` 的 `pref_src` 在 Linux、macOS 上生效，Windows 的前轉行沒有該欄位，只參與快取差異；`metric` 在 Linux、Windows 上生效，macOS 路由封包沒有該欄位，同樣只參與快取差異。

`TunCfg` 的預設值已可直接開啟一個單佇列 IPv6 網卡：MTU 1500、頭部預留 128 位元組、尾部預留 32 位元組、過濾連結本地與群播雜訊、啟用 `vnet_hdr`。名稱限制為 15 位元組以內的字母、數字、`_`、`-`、`.`，且不能以點或空格結尾。

## 最小實作

實作一個只清空收封包批次的網路，並在掛載時宣告一個位址：

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // 掛載時寫入虛擬 IPv6 位址；失敗會終止本次執行。
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // 批次會重複使用，網路若要保留封包必須自行複製出去。
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // 沒有待傳封包時回傳 0，傳送路徑等到下一次裝置事件再輪詢。
    Ok(0)
  }
}
```

## 介面

### `Vnet`

網路生命週期的唯一入口。`on_attach` 與 `on_detach` 預設成功；`on_tun_rx` 與 `poll_tun_tx` 必須實作。執行時會並發輪詢收封包與 `poll_tun_tx`，收封包先完成時丟棄傳封包 future，因此網路可以提前把封包放進批次，但已放進批次的每個封包都必須能單獨傳送。

### `VnetSpec`

宣告網路需要的頭部預留、尾部預留與最大封包長度。預設值與 `TunCfg` 一致。

### `TunQueue`

裝置佇列。`recv_batch` 只允許在封包等待階段被取消；`send_batch` 不保證取消安全，只在拆裝置時丟棄。

### `TunCtl`

同步控制代碼。`apply_cmd` 把 `CtlCmd` 分派到具體方法；`sync_addr_li` 與 `sync_route_li` 提供最小差異對帳；`norm_route` 定義裝置保存路由的形態。

### `CtlSink`

非同步控制提交口。`submit` 提交一條指令並在裝置套用後完成；其餘方法是對 `TunCtl` 同名操作的快捷封裝。整表同步同樣是對帳整台裝置，多網路共享一台裝置時應逐條增刪。

### `CtlCache`

後端共用的位址與路由快照。`addr_li` / `route_li` 回傳排序去重後的唯讀清單；`replace_addr_li` / `replace_route_li` 用核心整表覆蓋；`record_addr` / `forget_addr` 按位址身分維護一份前綴，`addr` 取該位址的第一個形狀，`contains_addr` 判斷精確形狀是否存在；`record_route` / `forget_route` 按目的前綴維護一條路由，`record_route_at` / `forget_route_at` 供 Linux 按目的前綴加 metric 維護；`route_other_metric` 查找同目的、其他 metric 的舊行；`clear_pref_src` 在位址刪除後清空釘住路由的首選來源。系統呼叫與 errno 處理不在本型別內。

### `CtlCmd`

控制指令列舉：`SetMtu`、`AddAddr`、`DelAddr`、`SyncAddrList`、`AddRoute`、`DelRoute`、`SyncRouteList`。

### `TunPkt`

單封包的頭尾原地編輯介面。每次操作要麼成功，要麼保持封包不變：預留不足時回傳 `false` 或 `None`，不會截斷酬載。

### `TunBatch`

有序批次容器：`push`、`pop`、`slice`、`slice_mut`、`drop_front`、`clear`、`alloc_one`。`drop_front` 用於移除裝置已接收的前導封包。

### `TunCfg`

裝置設定。`validate` 在開啟前檢查最小 MTU、佇列數非零與介面名稱合法性；平台仍可能拒絕本型別接受的值，由具體後端報告。

### `Ipv6Cidr`

位址加前綴長度。支援 `FromStr`：裸位址解析為 `/128`，`addr/prefix` 解析為對應前綴；前綴超過 128 回傳 `InvalidCidr`。`is_claimable` 判斷位址是否可宣告。

### `Ipv6Route`

目的前綴、首選來源與 metric。`masked` 把目的遮罩到網路位址，並把未指定首選來源折成 `None`。

### `NetId`

虛擬網路識別碼，隨封包進入 `PktMeta`，供分流器在不重複解析酬載的情況下區分網路。

### `TunError`

契約統一錯誤。後端把作業系統失敗映射為 `PermissionDenied`、`AlreadyExists`、`NotFound`、`NotSupported`、`Closed` 等語意變體；無法歸類的錯誤保留為 `Io`。

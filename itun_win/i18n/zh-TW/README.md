# itun_win

Windows Wintun 共享記憶體環與 IP Helper 控制後端。

動態載入 `wintun.dll`，把讀取事件接入 `hio` 的 IOCP 等待封包機制，並在共享環與池封包之間完成一次必要的複製。

控制面依介面 LUID 呼叫 IP Helper，設定 MTU、關閉重複位址偵測，並管理 IPv6 位址與路由。

## 效能評測

${ ./bench.md }

## 核心能力

### 動態繫結 Wintun

`Wintun` 在首次使用時載入程式庫並解析全部進入點，熱路徑只呼叫函式指標。

預設載入順序：

1. 環境變數 `ITUN_WINTUN_DLL` 指定的路徑。
2. 執行檔同目錄的 `wintun.dll`。
3. 系統預設搜尋順序。

前兩步先執行，是為了避免惡意 `PATH` 項目透過裸檔名劫持 DLL；需要完全避免預設搜尋時，部署應設定環境變數或把 DLL 放在執行檔旁。

同名介面卡已存在時直接開啟，否則建立；介面卡 GUID 由名稱衍生，重新啟動後身分保持穩定。

Wintun 每個介面卡只有一對共享環，因此無論 `queue_cnt` 設定多少都只開啟一條佇列，多核心由上一層依流雜湊扇出。一個介面卡只允許一個工作階段，同名介面卡被另一個處理程序開啟時傳回 `AlreadyExists`。

### 接收封包

`WinTunQueue` 從接收環取出封包，解析並過濾 IPv6 後複製到池封包，然後立即釋放環槽位。

環空時把工作階段的 read-wait 事件交給 `hio` 的 IOCP 等待封包橋接，不佔用輪詢執行緒。同步事件不會報告掛斷或錯誤，所以等待設有 1 秒上限；下一次接收封包會把消失的介面卡轉成 `ERROR_HANDLE_EOF`，不會永久懸置。

單次接收封包最多處理 64 輪，避免過濾風暴佔住整個核心；只有本輪還沒拿到封包時才等待，已拿到封包則立即傳回給呼叫端。

### 傳送封包

Wintun 沒有分段或校驗和卸載，傳送前先用 `wire_ready` 把 GSO 超級封包拆成一般分段並補全校驗和。

隨後為每個封包預留傳送環槽位、複製酬載並提交：

- 環滿時先讓出執行權幾次，給介面卡執行緒時間排空。
- 仍滿則保留剩餘封包到下一輪，傳回已傳送數量。
- 空酬載封包直接視為已消費。

失敗時已提交的前導封包保留在批次外，呼叫端丟棄這些項目，避免重試造成重複。

### 控制面

`WinTunCtl` 依介面 LUID 定址，介面卡改名不會把命令重新導向到另一個介面。

開啟時把介面列設為：

- `DadTransmits = 0`，新建位址無需等待重複位址偵測。
- 關閉路由通告與受管理/有狀態設定，避免系統注入通道位址後又將其刪除。
- `NlMtu` 使用設定值。

位址與路由快照在開啟時從核心預先填入，因此重新開啟裝置仍保持冪等：

- 新增位址時若已存在但前綴不同，讀取現有列使其更新為新前綴。
- 刪除不存在的位址視為成功。
- 路由依介面、目的前綴與下一躍點定址；只安裝並刪除 `MIB_IPPROTO_NETMGMT` 的 on-link 列。
- 刪除路由只送出快照記錄過的目的前綴，避免誤刪 `open` 之後由其他處理程序建立的列。
- 系統為介面位址自動建立的列不會被改寫或刪除。
- Windows 轉送列沒有偏好來源欄位，`pref_src` 只參與快取差異；metric 在衝突列上會寫回請求值。

## 使用

從預設搜尋順序開啟：

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

指定 DLL 路徑：

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // 路徑不存在或程式庫無法載入時傳回 LibLoad。
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

收發封包與其他後端一致：

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## 權限與部署

建立或開啟 Wintun 介面卡、設定介面與 IP Helper 位址/路由都需要系統管理員權限。

`wintun.dll` 必須隨程式部署；載入失敗傳回 `Error::LibLoad`，缺少進入點傳回 `Error::Symbol`。權限不足時 Win32 狀態對應為 `TunError::PermissionDenied`。

crate 不會自行提高權限，也不會卸載驅動程式套件：Wintun 驅動程式是機器層級共享資源，由部署方管理。

## 介面

### `itun_win::open`

從預設搜尋順序載入 Wintun，開啟或建立介面卡，啟動工作階段並傳回 `(WinTunCtl, Vec<WinTunQueue>)`。設定非法、幾何裝不進集區區塊、程式庫載入失敗或 Win32 呼叫失敗時傳回錯誤。

### `itun_win::open_with_dll`

與 `open` 相同，但從明確路徑載入 DLL；路徑不可用時傳回 `LibLoad`。

### `DLL_ENV`

覆寫 DLL 路徑的環境變數名稱，值為 `ITUN_WINTUN_DLL`。

### `WinTunQueue`

實作 `TunQueue<Batch = PktBatch>`，`queue_idx` 恆為 0。接收封包複製進池封包，傳送封包拆包後寫入共享環。

### `WinTunCtl`

實作 `TunCtl`，提供 `name`、`if_idx`、`mtu`、`set_mtu`、位址與路由增刪和回讀。MTU 不能高於開啟值；刪除已不存在的位址或路由視為成功。

## 相依性

- [itun_trait](https://crates.io/crates/itun_trait)：佇列、控制面與位址型別。
- [itun_pkt](https://crates.io/crates/itun_pkt)：集區、IPv6 解析與 `wire_ready` 分段。
- [hio](https://atomgit.com/net3/hio)：`watch` 功能提供的 IOCP 等待封包橋接。
- [windows-sys](https://crates.io/crates/windows-sys)：Wintun 載入與 IP Helper 呼叫。

## 效能評測明細

${ ./bench/detail.md }
